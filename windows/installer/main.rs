#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// The options sheet never loads PDFium or the desktop capture service.
// Inno handles file replacement, shortcuts, registration and uninstallation.
#[path = "../src/performance.rs"]
mod performance;
use eframe::egui::*;
use performance::*;
use std::os::windows::fs::OpenOptionsExt;
use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
    process::Command,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
#[cfg(not(feature = "setup-test"))]
use windows_sys::Win32::System::Registry::*;

const PAYLOAD: &[u8] = include_bytes!(env!("LUMEN_PAYLOAD"));
const TITLE: &str = "Install LUMEN PDF";
const APP: &str = "LumenPDF.exe";
fn has_viewer(dir: &std::path::Path) -> bool {
    dir.join(APP).is_file() || dir.join("LumenPDF-Rust.exe").is_file()
}
const BG: Color32 = Color32::from_rgb(25, 26, 30);
const BLUE: Color32 = Color32::from_rgb(5, 102, 211);
const INK: Color32 = Color32::from_rgb(246, 247, 254);
const MUTED: Color32 = Color32::from_rgb(182, 187, 201);

#[cfg(not(feature = "setup-test"))]
fn location() -> PathBuf {
    // Reuse a previous per-user install location when upgrading.
    let key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{4AC42608-FA04-47E6-989F-6CBE09FFE625}_is1";
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let mut path = [0u16; 1024];
    let mut bytes = std::mem::size_of_val(&path) as u32;
    unsafe {
        if RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide("InstallLocation").as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            path.as_mut_ptr().cast(),
            &mut bytes,
        ) == 0
        {
            let dir = PathBuf::from(String::from_utf16_lossy(
                &path[..path.iter().position(|&v| v == 0).unwrap_or(path.len())],
            ));
            if dir.is_absolute() && has_viewer(&dir) {
                return dir;
            }
        }
    }
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Programs\LumenPDF")
}

#[derive(Clone)]
struct Plan {
    dir: PathBuf,
    mode: usize,
    desktop: bool,
    open_with: bool,
    default_pdf: bool,
}

impl Plan {
    fn new(dir: PathBuf, hw: Hardware) -> Self {
        // Seed once. Subsequent frames must respect the user's selection.
        Self {
            dir,
            mode: hw.recommended(),
            desktop: false,
            open_with: false,
            default_pdf: false,
        }
    }

    fn args(&self) -> Vec<String> {
        let yes = |flag| if flag { "" } else { "!" };
        vec![
            "/VERYSILENT".into(),
            "/NOCANCEL".into(),
            "/NORESTART".into(),
            "/NOCLOSEAPPLICATIONS".into(),
            "/NORESTARTAPPLICATIONS".into(),
            format!("/DIR={}", self.dir.display()),
            format!("/LUMENMODE={}", MODES[self.mode]),
            format!(
                "/MERGETASKS={}desktopicon,{}openwith,{}defaultpdf",
                yes(self.desktop),
                yes(self.open_with || self.default_pdf),
                yes(self.default_pdf)
            ),
        ]
    }
    fn check(&self) -> Result<(), String> {
        if !self.dir.is_absolute() || self.dir.parent().is_none() || self.dir.to_str().is_none() {
            return Err("Choose a local installation folder.".into());
        }
        if self.dir.exists()
            && !has_viewer(&self.dir)
            && !fs::read_dir(&self.dir).is_ok_and(|mut d| d.next().is_none())
        {
            return Err("Choose an empty folder or your LUMEN installation.".into());
        }
        Ok(())
    }
}

struct Scratch(PathBuf);
impl Scratch {
    fn extract() -> io::Result<Self> {
        use std::hash::{BuildHasher, RandomState};
        let id = RandomState::new().hash_one(std::process::id());
        let path = env::temp_dir().join(format!("LumenSetup-{id:016x}"));
        fs::create_dir(&path)?;
        let folder = Self(path);
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(folder.exe())?;
        file.write_all(PAYLOAD)?;
        file.sync_all()?;
        Ok(folder)
    }
    fn exe(&self) -> PathBuf {
        self.0.join("LumenInstaller.exe")
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.exe());
        let _ = fs::remove_dir(&self.0);
    }
}

fn install(plan: Option<Plan>) -> Result<(), String> {
    if let Some(p) = &plan {
        p.check()?;
    }
    let temp = Scratch::extract().map_err(|e| format!("Could not unpack setup. {e}"))?;
    let mut command = Command::new(temp.exe());
    command.current_dir(&temp.0);
    if let Some(p) = &plan {
        command.args(p.args());
    }
    let status = command
        .status()
        .map_err(|e| format!("Windows could not start setup. {e}"))?;
    if !status.success() {
        return Err(format!(
            "Setup stopped ({}). Close LUMEN and try again.",
            status.code().unwrap_or(-1)
        ));
    }
    if let Some(p) = &plan {
        if !p.dir.join(APP).is_file()
            || !p.dir.join("pdfium.dll").is_file()
            || !fs::read_to_string(p.dir.join("Lumen.mode")).is_ok_and(|v| {
                v.split_once('|')
                    .is_some_and(|(name, stamp)| name == MODES[p.mode] && !stamp.is_empty())
            })
        {
            return Err("Setup could not verify the installed files.".into());
        }
    }
    Ok(())
}

struct Setup {
    plan: Plan,
    pending: Option<Receiver<Result<(), String>>>,
    error: Option<String>,
    done: bool,
    license: bool,
    logo: TextureHandle,
    start: Instant,
    preview: Option<PathBuf>,
    captured: bool,
    #[cfg(feature = "setup-test")]
    step: u8,
    graphics: &'static gpu::Inventory,
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn text(p: &Painter, x: f32, y: f32, size: f32, color: Color32, value: &str) {
    p.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        value,
        FontId::proportional(size),
        color,
    );
}
fn center(p: &Painter, x: f32, y: f32, size: f32, color: Color32, value: &str) {
    p.text(
        pos2(x, y),
        Align2::CENTER_CENTER,
        value,
        FontId::proportional(size),
        color,
    );
}
fn button(ui: &mut Ui, r: Rect, name: &str, primary: bool) -> bool {
    let b = Button::new(RichText::new(name).color(INK).size(14.))
        .corner_radius(14.)
        .fill(if primary {
            BLUE
        } else {
            Color32::from_gray(58)
        });
    let a = ui.put(r, b);
    if a.has_focus() || a.hovered() {
        ui.painter().rect_stroke(
            a.rect.expand(1.),
            15.,
            Stroke::new(
                if a.has_focus() { 2_f32 } else { 1_f32 },
                Color32::from_rgb(123, 183, 252),
            ),
            StrokeKind::Outside,
        );
    }
    a.clicked()
}

impl Setup {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(window) = cc.window_handle() {
            if let RawWindowHandle::Win32(handle) = window.as_raw() {
                unsafe {
                    windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                        handle.hwnd.get() as _,
                        33,
                        (&2_i32 as *const i32).cast(),
                        4,
                    );
                }
            }
        }
        let ctx = &cc.egui_ctx;
        let mut fonts = FontDefinitions::default();
        if let Ok(data) = fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts
                .font_data
                .insert("ui".into(), FontData::from_owned(data).into());
            fonts
                .families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(0, "ui".into());
            ctx.set_fonts(fonts);
        }
        ctx.style_mut(|s| {
            s.visuals = Visuals::dark();
            s.visuals.selection.bg_fill = BLUE;
            s.visuals.override_text_color = Some(INK);
            s.spacing.button_padding = vec2(10., 6.);
            s.spacing.icon_spacing = 8.;
            s.spacing.icon_width = 16.;
            s.visuals.widgets.inactive.corner_radius = 8.into();
            s.visuals.widgets.hovered.corner_radius = 8.into();
            s.visuals.widgets.active.corner_radius = 8.into();
        });
        let img = image::load_from_memory(include_bytes!("../assets/lumen.png"))
            .unwrap()
            .into_rgba8();
        let logo = ctx.load_texture(
            "LUMEN",
            ColorImage::from_rgba_unmultiplied([img.width() as _, img.height() as _], img.as_raw()),
            TextureOptions::LINEAR,
        );
        let graphics = gpu::init(cc.gl.as_deref());
        let preview = env::var_os("LUMEN_SETUP_PREVIEW")
            .map(PathBuf::from)
            .filter(|d| d.is_dir());
        #[cfg(not(feature = "setup-test"))]
        let dir = location();
        #[cfg(feature = "setup-test")]
        let dir = {
            assert!(env!("LUMEN_PAYLOAD").ends_with("Smoke.exe"));
            preview.as_ref().expect("test folder").join("LUMEN Smoke")
        };
        let plan = Plan::new(dir, hardware());
        Self {
            plan,
            pending: None,
            error: None,
            done: false,
            license: false,
            logo,
            start: Instant::now(),
            preview,
            captured: false,
            #[cfg(feature = "setup-test")]
            step: 0,
            graphics,
        }
    }

    fn begin(&mut self, ctx: &Context) {
        if self.pending.is_some() || self.done {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.error = None;
        let p = self.plan.clone();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(install(Some(p)));
            c.request_repaint();
        });
    }
    fn artwork(&self, p: &Painter) {
        // Stack of paper, the same blue controls and launcher mark as the reader.
        let card = rect(22., 78., 259., 315.);
        p.rect_filled(card, 18, Color32::from_rgb(40, 47, 66));
        let q = p.with_clip_rect(card.shrink(2.));
        for i in (0..48).rev() {
            let f = i as f32 / 48.;
            q.circle_filled(
                pos2(151., 229.),
                126. * f,
                Color32::from_rgb(
                    (61. - 21. * f) as _,
                    (99. - 52. * f) as _,
                    (163. - 97. * f) as _,
                ),
            );
        }
        for i in (1..=2).rev() {
            let offset = i as f32;
            q.rect_filled(
                rect(66. + offset * 7., 129. - offset * 7., 155., 207.),
                8,
                if i == 1 {
                    Color32::from_rgb(188, 206, 245)
                } else {
                    Color32::from_rgb(118, 154, 218)
                },
            );
        }
        q.rect_filled(rect(66., 129., 155., 207.), 8, Color32::WHITE);
        q.rect_filled(rect(85., 151., 49., 6.), 3, BLUE);
        for (row, w) in [106., 94., 111., 79., 107., 90., 104., 68.]
            .iter()
            .enumerate()
        {
            q.rect_filled(
                rect(85., 171. + row as f32 * 10., *w, 3.),
                2,
                Color32::from_rgb(208, 216, 232),
            );
        }
        q.rect_filled(
            rect(85., 266., 110., 43.),
            6,
            Color32::from_rgb(222, 234, 255),
        );
        q.rect_filled(
            rect(147., 237., 101., 101.),
            24,
            Color32::from_black_alpha(40),
        );
        q.image(
            self.logo.id(),
            rect(147., 232., 101., 101.),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        center(p, 151., 364., 14., INK, "LUMEN PDF");
    }

    fn options(&mut self, ui: &mut Ui) {
        let p = ui.painter().clone();
        let hw = hardware();
        let detected = hw.recommended();
        let cores = hw
            .cores
            .map(|v| format!("{v} cores"))
            .unwrap_or_else(|| "Windows x64".into());
        let ram = hw
            .ram
            .map(|v| format!("{:.1} GB RAM", v as f64 / (1u64 << 30) as f64))
            .unwrap_or_default();
        let devices = format!("{cores}   ·   {ram}");
        center(&p, 151., 405., 13., INK, &devices);
        let graphics = self.graphics;
        for (n, label) in std::iter::once(&graphics.summary)
            .chain(graphics.other.iter())
            .enumerate()
        {
            let y = 424. + n as f32 * 17.;
            let size = if p
                .layout_no_wrap(label.clone(), FontId::proportional(12.), INK)
                .size()
                .x
                > 258.
            {
                10.5
            } else {
                12.
            };
            center(
                &p.with_clip_rect(rect(20., 395., 264., 62.)),
                151.,
                y,
                size,
                if n == 0 {
                    Color32::from_rgb(148, 198, 255)
                } else {
                    MUTED
                },
                label,
            );
        }
        ui.interact(rect(20., 395., 264., 62.), Id::new("gpu"), Sense::hover())
            .on_hover_text(&graphics.details);
        text(&p, 304., 88., 15., INK, "Default mode");
        p.text(
            pos2(658., 88.),
            Align2::RIGHT_CENTER,
            format!("Recommended  ·  {}", MODES[detected]),
            FontId::proportional(12.5),
            Color32::from_rgb(130, 192, 255),
        );
        for (j, name) in MODES.iter().enumerate() {
            let r = rect(304. + j as f32 * 90., 107., 83., 34.);
            if button(ui, r, name, self.plan.mode == j) {
                self.plan.mode = j;
            }
        }
        let details = match self.plan.mode {
            FULL => [
                "has liquid glass support",
                "Live desktop refraction and animations.",
            ],
            LITE => [
                "Solid controls and a 12 MiB page cache.",
                "Keeps smooth scrolling and smaller previews.",
            ],
            ECO => [
                "For 4 GB RAM, dual-core CPUs and integrated GPUs.",
                "6 MiB page cache and up to five undo steps.",
            ],
            AUTO => [
                "Chooses a mode each time LUMEN starts.",
                "Switches between Eco, Lite and Full automatically.",
            ],
            _ => unreachable!(),
        };
        text(&p, 304., 158., 13.5, INK, details[0]);
        text(&p, 304., 176., 13., MUTED, details[1]);
        text(
            &p,
            304.,
            198.,
            13.,
            Color32::from_rgb(151, 198, 253),
            "you can always change this later in settings",
        );
        p.hline(
            304.0..=657.,
            215.,
            Stroke::new(1_f32, Color32::from_gray(61)),
        );
        text(&p, 304., 232., 15., INK, "Install location");
        let path = self.plan.dir.to_string_lossy();
        let field = rect(304., 246., 257., 35.);
        p.rect_filled(field, 12, Color32::from_gray(13));
        let font = FontId::proportional(13.);
        let mut shown = path.to_string();
        if p.layout_no_wrap(shown.clone(), font.clone(), INK).size().x > field.width() - 24. {
            let mut chars = shown.chars();
            let mut suffix = String::new();
            for ch in chars.by_ref().rev().take(52) {
                let candidate = format!("{ch}{suffix}");
                if p.layout_no_wrap(candidate.clone(), font.clone(), INK)
                    .size()
                    .x
                    > field.width() - 40.
                {
                    break;
                }
                suffix = candidate;
            }
            shown = format!("…{suffix}");
        }
        text(&p, 316., 263., 13., INK, &shown);
        ui.interact(field, Id::new("path"), Sense::hover())
            .on_hover_text(path.to_string());
        if button(ui, rect(569., 246., 88., 35.), "Change…", false) {
            if let Some(base) = rfd::FileDialog::new()
                .set_title("Choose a folder for LUMEN PDF")
                .set_directory(self.plan.dir.parent().unwrap_or(&self.plan.dir))
                .pick_folder()
            {
                self.plan.dir = if has_viewer(&base) || base.ends_with("LumenPDF") {
                    base
                } else {
                    base.join("LumenPDF")
                };
                self.error = None;
            }
        }
        text(&p, 304., 300., 15., INK, "Windows integration");
        // Preserve the independent Open with choice if the user changes their mind.
        let required = self.plan.default_pdf;
        let mut open_with = self.plan.open_with || required;
        for (y, checked, label, enabled) in [
            (
                313.,
                &mut self.plan.desktop,
                "Create a desktop shortcut",
                true,
            ),
            (
                342.,
                &mut open_with,
                "Add LUMEN to Open with for PDFs",
                !required,
            ),
            (
                371.,
                &mut self.plan.default_pdf,
                "Set as default PDF viewer and editor",
                true,
            ),
        ] {
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(rect(304., y, 349., 26.))
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.add_enabled(
                        enabled,
                        Checkbox::new(checked, RichText::new(label).size(14.)),
                    );
                },
            );
        }
        if !required {
            self.plan.open_with = open_with;
        }
        text(
            &p,
            304.,
            414.,
            13.,
            MUTED,
            if self.plan.default_pdf {
                "Confirm LUMEN for .pdf in Windows Settings."
            } else {
                "Your current PDF default stays unchanged."
            },
        );
        text(
            &p,
            304.,
            435.,
            13.,
            MUTED,
            "Open, edit, annotate and print PDFs with LUMEN.",
        );
    }
    fn open_defaults(&mut self) {
        const DEFAULT_URI: &str = "ms-settings:defaultapps?registeredAppUser=LUMEN%20PDF";
        #[cfg(feature = "setup-test")]
        if let Some(dir) = &self.preview {
            let _ = fs::write(dir.join("settings-uri.txt"), DEFAULT_URI);
        }
        #[cfg(not(feature = "setup-test"))]
        {
            use std::ptr::{null, null_mut};
            use windows_sys::Win32::UI::Shell::ShellExecuteW;
            let launch = |uri: &str| {
                let wide: Vec<u16> = uri.encode_utf16().chain([0]).collect();
                unsafe {
                    ShellExecuteW(null_mut(), null(), wide.as_ptr(), null(), null(), 1) as isize
                        > 32
                }
            };
            self.error = if launch(DEFAULT_URI) || launch("ms-settings:defaultapps") {
                None
            } else {
                Some("Open Settings > Apps > Default apps and choose LUMEN for .pdf.".into())
            };
        }
    }
    fn sheet(&mut self, ui: &mut Ui) {
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let busy = self.pending.is_some();
        let b = ui.interact(rect(50., 0., 630., 60.), Id::new("drag"), Sense::drag());
        if b.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let close = ui.interact(
            rect(13., 14., 34., 34.),
            Id::new("close"),
            if busy { Sense::hover() } else { Sense::click() },
        );
        p.circle_filled(
            close.rect.center(),
            7.8,
            if busy {
                Color32::GRAY
            } else {
                Color32::from_rgb(255, 96, 90)
            },
        );
        if !busy && (close.hovered() || close.has_focus()) {
            center(&p, 30., 30., 14., Color32::BLACK, "×");
        }
        if !busy && (close.clicked() || ctx.input(|i| i.key_pressed(Key::Escape))) {
            if self.license {
                self.license = false;
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        text(
            &p,
            54.,
            30.,
            20.,
            INK,
            if self.license {
                "License"
            } else if self.done {
                "Installation complete"
            } else if busy {
                "Installing LUMEN PDF"
            } else {
                TITLE
            },
        );
        p.text(
            pos2(657., 31.),
            Align2::RIGHT_CENTER,
            concat!("Version ", env!("CARGO_PKG_VERSION"), "   ·   Windows x64"),
            FontId::proportional(13.),
            MUTED,
        );
        for y in [60., 458.] {
            p.hline(22.0..=657., y, Stroke::new(1_f32, Color32::from_gray(59)));
        }
        if self.license {
            ui.scope_builder(UiBuilder::new().max_rect(rect(22.,75.,635.,367.)),|ui|{
                ScrollArea::vertical().show(ui,|ui|{
                    ui.label(RichText::new(include_str!("../LICENSE")).size(14.));
                    ui.label("The installation includes PDFium and third-party license notices in the licenses folder.");
                });
            });
            if button(ui, rect(521., 473., 136., 36.), "Back", true) {
                self.license = false;
            }
            return;
        }
        self.artwork(&p);
        if busy || self.done {
            if busy {
                ui.put(
                    rect(305., 185., 40., 40.),
                    Spinner::new().size(26.).color(BLUE),
                );
                text(&p, 305., 257., 19., INK, "Installing the reader…");
                text(
                    &p,
                    305.,
                    288.,
                    14.,
                    MUTED,
                    "Copying files and applying your choices.",
                );
            } else {
                p.circle_filled(pos2(330., 187.), 24., BLUE);
                p.line_segment(
                    [pos2(318., 187.), pos2(327., 196.)],
                    Stroke::new(3_f32, INK),
                );
                p.line_segment(
                    [pos2(326., 196.), pos2(342., 178.)],
                    Stroke::new(3_f32, INK),
                );
                text(&p, 305., 249., 20., INK, "LUMEN PDF is ready");
                if self.plan.default_pdf {
                    text(
                        &p,
                        305.,
                        281.,
                        14.,
                        MUTED,
                        "In Default apps, select .pdf and choose",
                    );
                    text(&p, 305., 303., 14., MUTED, "LUMEN PDF, then confirm.");
                    if button(ui, rect(305., 330., 190., 36.), "Open Default apps", false) {
                        self.open_defaults();
                    }
                } else {
                    text(
                        &p,
                        305.,
                        281.,
                        14.,
                        MUTED,
                        "Change modes in Settings > Performance.",
                    );
                }
                if button(ui, rect(423., 473., 80., 36.), "Close", false) {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                if button(ui, rect(511., 473., 146., 36.), "Open LUMEN", true) {
                    match Command::new(self.plan.dir.join(APP))
                        .current_dir(&self.plan.dir)
                        .spawn()
                    {
                        Ok(_) => ctx.send_viewport_cmd(ViewportCommand::Close),
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
            }
        } else {
            self.options(ui);
            if button(ui, rect(423., 473., 80., 36.), "Cancel", false) {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            if button(ui, rect(511., 473., 146., 36.), "Install", true)
                && (self.preview.is_none() || cfg!(feature = "setup-test"))
            {
                self.begin(&ctx);
            }
        }
        if let Some(error) = &self.error {
            ui.put(
                rect(22., 462., 390., 53.),
                Label::new(
                    RichText::new(error)
                        .size(13.)
                        .color(Color32::from_rgb(255, 154, 148)),
                )
                .wrap(),
            );
        } else if !busy && !self.done {
            if ui
                .put(
                    rect(18., 474., 65., 33.),
                    Link::new(
                        RichText::new("License")
                            .size(14.)
                            .color(Color32::from_rgb(129, 190, 255)),
                    ),
                )
                .clicked()
            {
                self.license = true;
            }
            text(&p, 96., 490., 13., MUTED, "Installs for your account only");
        }
    }
}
impl eframe::App for Setup {
    #[cfg(feature = "setup-test")]
    fn raw_input_hook(&mut self, _: &Context, raw: &mut RawInput) {
        // This binary embeds the unregistered test package, never the shipping setup.
        raw.events.retain(|e| matches!(e, Event::Screenshot { .. }));
        let pos = match self.step {
            2 | 3
                if self
                    .preview
                    .as_ref()
                    .is_some_and(|p| p.join("choose-pdf").exists()) =>
            {
                pos2(312., 384.)
            }
            4 | 5
                if self
                    .preview
                    .as_ref()
                    .is_some_and(|p| p.join("accept-default").exists()) =>
            {
                return
            }
            4 | 5 => pos2(615., 124.),
            7 | 8 => pos2(569., 490.),
            _ => return,
        };
        raw.events.push(Event::PointerMoved(pos));
        raw.events.push(Event::PointerButton {
            pos,
            pressed: matches!(self.step, 2 | 4 | 7),
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        });
    }

    fn update(&mut self, c: &Context, _: &mut eframe::Frame) {
        if let Some(rx) = &self.pending {
            if c.input(|i| i.viewport().close_requested()) {
                c.send_viewport_cmd(ViewportCommand::CancelClose);
            }
            let result = match rx.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err("Setup stopped unexpectedly.".into()))
                }
                _ => None,
            };
            if let Some(r) = result {
                self.pending = None;
                self.done = r.is_ok();
                self.error = r.err();
                if self.done && self.plan.default_pdf {
                    self.open_defaults();
                }
            }
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(c, |ui| self.sheet(ui));
        if let Some(dir) = self.preview.clone() {
            #[cfg(feature = "setup-test")]
            if self.step != 6 {
                self.step = self.step.saturating_add(1);
            }
            if self.start.elapsed() > Duration::from_secs(18) {
                c.send_viewport_cmd(ViewportCommand::Close);
            }
            #[cfg(feature = "setup-test")]
            let ready = self.step == 6;
            #[cfg(not(feature = "setup-test"))]
            let ready = true;
            if ready && !self.captured && self.start.elapsed() > Duration::from_millis(400) {
                self.captured = true;
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            let image = c.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(img) = image {
                let pixels: Vec<u8> = img
                    .pixels
                    .iter()
                    .flat_map(|c| c.to_srgba_unmultiplied())
                    .collect();
                let _ = image::save_buffer(
                    dir.join("setup.png"),
                    &pixels,
                    img.width() as _,
                    img.height() as _,
                    image::ColorType::Rgba8,
                );
                #[cfg(feature = "setup-test")]
                {
                    self.step = 7;
                }
                #[cfg(not(feature = "setup-test"))]
                c.send_viewport_cmd(ViewportCommand::Close);
            }
            if self.done || self.error.is_some() {
                let _ = fs::write(
                    dir.join("status.txt"),
                    self.error.as_deref().unwrap_or("OK"),
                );
                c.send_viewport_cmd(ViewportCommand::Close);
            }
            c.request_repaint_after(Duration::from_millis(60));
        }
    }
}
fn main() {
    let mut viewport = ViewportBuilder::default()
        .with_inner_size([680., 524.])
        .with_decorations(false)
        .with_resizable(false)
        .with_maximize_button(false);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/lumen.png")) {
        viewport = viewport.with_icon(icon);
    }
    let opts = eframe::NativeOptions {
        viewport,
        centered: true,
        persist_window: false,
        ..Default::default()
    };
    if eframe::run_native(TITLE, opts, Box::new(|cc| Ok(Box::new(Setup::new(cc))))).is_err()
        && env::var_os("LUMEN_SETUP_PREVIEW").is_none()
        && !cfg!(feature = "setup-test")
    {
        if rfd::MessageDialog::new().set_title(TITLE)
            .set_description("The graphics driver could not display LUMEN Setup. The reader also requires OpenGL. Open the standard Windows installer?")
            .set_buttons(rfd::MessageButtons::YesNo).show()==rfd::MessageDialogResult::Yes{
            if let Err(e)=install(None){rfd::MessageDialog::new().set_title(TITLE).set_description(e).show();}
        }
    }
}

#[test]
fn recommendation_seeds_the_plan_but_all_choices_are_available() {
    for (gb, cores, expected) in [(4u64, 4, ECO), (16, 2, ECO), (8, 4, LITE), (16, 6, FULL)] {
        let hw = Hardware {
            graphics: gpu::Graphics::Dedicated(Some(4 << 30)),
            ram: Some(gb << 30),
            cores: Some(cores),
            threads: Some(cores * 2),
        };
        let mut plan = Plan::new(PathBuf::from("example"), hw);
        assert_eq!(plan.mode, expected);
        assert!(plan
            .args()
            .contains(&format!("/LUMENMODE={}", MODES[expected])));
        for (i, name) in MODES.iter().enumerate() {
            plan.mode = i;
            assert!(plan.args().contains(&format!("/LUMENMODE={name}")));
            assert_eq!(hw.recommended(), expected);
        }
    }
}

#[test]
fn pdf_default_requires_opt_in_and_includes_open_with() {
    let mut plan = Plan::new(PathBuf::from("example"), Hardware::default());
    let tasks = |plan: &Plan| {
        plan.args()
            .into_iter()
            .find(|s| s.starts_with("/MERGETASKS="))
            .unwrap()
    };
    assert!(tasks(&plan).ends_with(",!openwith,!defaultpdf"));
    plan.default_pdf = true;
    assert!(tasks(&plan).ends_with(",openwith,defaultpdf"));
    plan.default_pdf = false;
    plan.open_with = true;
    assert!(tasks(&plan).ends_with(",openwith,!defaultpdf"));
}
