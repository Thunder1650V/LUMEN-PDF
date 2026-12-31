use crate::performance::{self, AUTO, ECO, FULL, LITE};
use crate::{pdf::*, platform, style::Theme, style::*, worker::*};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub performance: usize,
    setup_stamp: String,
    #[serde(skip)]
    pub launch_mode: Option<usize>,
    pub theme: usize,
    pub material: usize,
    pub tint: u8,
    pub nib: usize,
    pub live_desktop: bool,
    #[cfg(target_os = "linux")]
    pub kwin_glass: bool,
    #[cfg(target_os = "linux")]
    pub gnome_glass: bool,
    #[cfg(target_os = "linux")]
    pub hyprland_glass: bool,
    pub refraction: f32,
    pub finish: usize,
    pub accent: [u8; 3],
    pub smooth: bool,
    pub reduced: bool,
    pub backup: bool,
    pub restore: bool,
    pub gap: f32,
    pub mode: u8,
    pub sidebar: f32,
    pub top: bool,
    pub scale: f32,
    pub recent: Vec<PathBuf>,
    pub pinned: Vec<PathBuf>,
    pub session: Vec<PathBuf>,
    pub pos: HashMap<PathBuf, usize>,
    pub marks: HashMap<PathBuf, Vec<usize>>,
    pub colors: Vec<[u8; 3]>,
    pub keys: Vec<String>,
}
impl Prefs {
    pub fn load(args: &mut Vec<PathBuf>) -> Self {
        let mut pref: Self = fs::read(platform::root().join("settings.json"))
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        pref.nib = pref.nib.min(7);
        if let Some(marker) = std::env::current_exe()
            .ok()
            .and_then(|path| fs::read_to_string(path.with_file_name("Lumen.mode")).ok())
        {
            pref.apply_setup(&marker);
        }
        args.retain(|arg| {
            let mode = match arg.to_str() {
                Some("--full") => FULL,
                Some("--lite") => LITE,
                Some("--eco") => ECO,
                _ => return true,
            };
            pref.launch_mode = Some(mode);
            false
        });
        pref
    }
    // Apply the installer's selection once per install or upgrade. A later
    // Settings change must survive restarts, even if the marker is still present.
    fn apply_setup(&mut self, marker: &str) {
        let Some((name, stamp)) = marker.trim().split_once('|') else {
            return;
        };
        if stamp.is_empty() || self.setup_stamp == stamp {
            return;
        }
        if let Some(mode) = performance::MODES.iter().position(|&v| v == name) {
            self.performance = mode;
            self.setup_stamp = stamp.to_owned();
        }
    }
    pub fn effective_mode(&self) -> usize {
        match self.launch_mode.unwrap_or(self.performance) {
            mode @ (FULL | LITE | ECO) => mode,
            _ => performance::hardware().recommended(),
        }
    }
    pub fn eco(&self) -> bool {
        self.effective_mode() == ECO
    }
    pub fn reduced_graphics(&self) -> bool {
        self.effective_mode() != FULL
    }
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            performance: AUTO,
            setup_stamp: String::new(),
            launch_mode: None,
            theme: 0,
            material: 0,
            tint: 134,
            nib: 0,
            live_desktop: true,
            #[cfg(target_os = "linux")]
            kwin_glass: false,
            #[cfg(target_os = "linux")]
            gnome_glass: false,
            #[cfg(target_os = "linux")]
            hyprland_glass: false,
            refraction: 14.,
            finish: 0,
            accent: [5, 102, 211],
            smooth: true,
            reduced: false,
            backup: true,
            restore: true,
            gap: 22.,
            mode: 0,
            sidebar: 230.,
            top: false,
            scale: 1.,
            recent: vec![],
            pinned: vec![],
            session: vec![],
            pos: HashMap::new(),
            marks: HashMap::new(),
            colors: vec![],
            keys: ["V", "H", "P", "A", "E", "S"].map(String::from).to_vec(),
        }
    }
}
pub struct Tab {
    pub id: u64,
    pub path: PathBuf,
    pub meta: Meta,
    pub rev: u64,
    pub page: usize,
    pub zoom: f32,
    pub fit: u8,
    pub fit_ref: usize,
    pub layout_key: Option<(u64, usize, usize, f32, f32)>,
    pub layout_size: Vec2,
    pub rows: Vec<(usize, f32)>,
    pub mode: usize,
    pub offset: Vec2,
    pub target: Vec2,
    pub last_scale: f32,
    pub jump: Option<usize>,
    pub recovery: bool,
    pub notes: Vec<Mark>,
    pub results: Vec<(usize, String)>,
    pub search: String,
    pub selection: Option<(usize, String, Vec<Rect>)>,
}
pub enum Dialog {
    None,
    Settings,
    Commands,
    Print,
    Tools,
    Color,
    Organize,
    Web(bool),
    Password(u64, PathBuf),
    Recover(PathBuf),
    Close(u64),
    Note(usize, Pos2),
    Mark(Mark),
    Add(usize, Pos2),
    Replace(usize, i32),
    Signature,
    Go,
    Zoom,
    Error(String),
}
#[derive(Default)]
pub struct LinkCache {
    pub key: Option<(u64, u64, usize)>,
    pub pending: bool,
    pub click: Option<Pos2>,
    pub items: Vec<PageLink>,
}
pub struct Cached {
    pub tex: TextureHandle,
    pub last: u64,
}
pub const TOOLS: [&str; 17] = [
    "Select",
    "Hand",
    "Highlight",
    "Pen",
    "Add text",
    "Edit text",
    "Signature",
    "Underline",
    "Strikeout",
    "Free highlight",
    "Note",
    "Rectangle",
    "Circle",
    "Line",
    "Arrow",
    "Eraser",
    "Crop",
];
pub fn name(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
pub fn picker() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("PDF document", &["pdf"])
}
#[derive(Debug, PartialEq, Eq)]
enum PdfVerb {
    Edit,
    Print,
}

fn shell_request(args: &mut Vec<PathBuf>) -> Option<(PathBuf, PdfVerb)> {
    let [verb, path] = args.as_slice() else {
        return None;
    };
    let action = match verb.to_str()? {
        "--edit" => PdfVerb::Edit,
        "--print" => PdfVerb::Print,
        _ => return None,
    };
    let target = path.canonicalize().unwrap_or_else(|_| path.clone());
    args.remove(0);
    Some((target, action))
}

pub struct App {
    shell_request: Option<(PathBuf, PdfVerb)>,
    pub ctx: Context,
    pub hwnd: isize,
    pub pref: Prefs,
    pub theme: Theme,
    pub style_key: Option<(usize, bool, u8, [u8; 3], bool, usize, usize)>,
    pub os_dark: bool,
    pub worker: Worker,
    pub tabs: Vec<Tab>,
    pub active: Option<usize>,
    pub next: u64,
    pub closed: Vec<PathBuf>,
    pub pending: Vec<PathBuf>,
    pub busy: bool,
    pub quit: bool,
    pub after_save: Option<u64>,
    pub allow_exit: bool,
    pub side: bool,
    pub focus: bool,
    pub panel: usize,
    pub pinned: bool,
    pub filter: String,
    pub search_focus: bool,
    pub seq: u64,
    pub links: LinkCache,
    pub transfer: Option<crate::web::Transfer>,
    pub web_error: Option<String>,
    pub dialog: Dialog,
    pub field: String,
    pub print: crate::printing::Form,
    pub initial: bool,
    pub tool: usize,
    pub annotation: crate::annotation::Menus,
    pub color: [u8; 3],
    pub width: f32,
    pub font_size: f32,
    pub stroke: Option<(usize, Vec<Pos2>)>,
    pub ruler: bool,
    pub sig_image: Option<image::RgbaImage>,
    pub ink: Vec<Vec<Pos2>>,
    pub sig_width: f32,
    pub tiles: HashMap<Tile, Cached>,
    pub failed: Vec<Tile>,
    pub last_size: Vec2,
    pub resized: Instant,
    pub requested: Option<Tile>,
    pub desired: Vec<Tile>,
    pub frame: u64,
    pub message: Option<(String, Instant)>,
    pub drag_tab: Option<usize>,
    pub thumb_jump: bool,
    pub dragged: Option<usize>,
    pub org_dest: usize,
    pub profile: Option<PathBuf>,
    pub start: Instant,
    pub snapped: u8,
    pub bench: bool,
    #[cfg(windows)]
    pub optical: Option<crate::optical_test::Test>,
    pub check_ui: bool,
    pub test_port: Option<u16>,
    pub counters: [u64; 3],
    pub samples: Vec<(f64, f32)>,
    pub total_renders: u64,
}
impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        mut args: Vec<PathBuf>,
        mut pref: Prefs,
        profile: Option<PathBuf>,
    ) -> Self {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let hwnd = match cc.window_handle().unwrap().as_raw() {
            RawWindowHandle::Win32(w) => w.hwnd.get(),
            _ => 0,
        };
        let graphics = performance::gpu::init(cc.gl.as_deref());
        let ctx = cc.egui_ctx.clone();
        if let (Some(dir), Some(gl)) = (&profile, cc.gl.as_ref()) {
            let _ = fs::write(dir.join("graphics.txt"), &graphics.details);
            use eframe::glow::{HasContext, RENDERER, VERSION};
            let details = unsafe {
                format!(
                    "{} / {}",
                    gl.get_parameter_string(RENDERER),
                    gl.get_parameter_string(VERSION)
                )
            };
            let _ = fs::write(
                dir.join("hardware.txt"),
                format!(
                    "{} · {} · {:?}",
                    performance::MODES[pref.effective_mode()],
                    details,
                    std::thread::available_parallelism()
                ),
            );
        }
        if platform::reduce_motion() {
            pref.reduced = true;
        }
        let shell_request = shell_request(&mut args);
        let mut pending = if args.is_empty() && pref.restore {
            pref.session.clone()
        } else {
            args
        };
        pending.reverse();
        #[cfg(windows)]
        let mut fonts = FontDefinitions::default();
        #[cfg(windows)]
        if let Ok(data) = fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts
                .font_data
                .insert("windows".into(), FontData::from_owned(data).into());
            fonts
                .families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(0, "windows".into());
            ctx.set_fonts(fonts);
        }
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        ctx.set_zoom_factor(pref.scale.clamp(0.85, 1.25));
        let mut app = Self {
            ctx: ctx.clone(),
            hwnd,
            pref,
            theme: Theme::new(false, [0, 102, 211], 140, 0, false),
            style_key: None,
            #[cfg(windows)]
            os_dark: platform::dark(),
            #[cfg(target_os = "linux")]
            os_dark: cc.egui_ctx.system_theme().map_or_else(platform::dark, |t|t==eframe::egui::Theme::Dark),
            worker: Worker::new(ctx),
            tabs: vec![],
            active: None,
            next: 1,
            closed: vec![],
            pending,
            shell_request,
            busy: false,
            quit: false,
            after_save: None,
            allow_exit: false,
            side: true,
            focus: false,
            panel: 0,
            pinned: false,
            filter: String::new(),
            search_focus: false,
            seq: 0,
            links: LinkCache::default(),
            transfer: None,
            web_error: None,
            dialog: Dialog::None,
            print: Default::default(),
            field: String::new(),
            initial: false,
            tool: 0,
            annotation: Default::default(),
            color: [255, 217, 65],
            width: 2.,
            font_size: 16.,
            stroke: None,
            ruler: false,
            sig_image: None,
            ink: vec![],
            sig_width: 160.,
            tiles: HashMap::new(),
            failed: vec![],
            last_size: Vec2::ZERO,
            resized: Instant::now(),
            requested: None,
            desired: vec![],
            frame: 0,
            message: None,
            drag_tab: None,
            thumb_jump: true,
            dragged: None,
            org_dest: 1,
            bench: profile.as_ref().is_some_and(|p| p.join("bench").exists()),
            #[cfg(windows)]
            optical: profile
                .as_ref()
                .filter(|p| {
                    p.join("live").exists() || p.join("bench").exists() || p.join("motion").exists()
                })
                .map(|p| crate::optical_test::Test::new(p.join("motion").exists())),
            test_port: profile
                .as_ref()
                .and_then(|p| fs::read_to_string(p.join("web-test-port")).ok())
                .and_then(|v| v.trim().parse().ok()),
            check_ui: profile.as_ref().is_some_and(|p| p.join("ui").exists()),
            profile,
            start: Instant::now(),
            snapped: 0,
            counters: [0; 3],
            samples: vec![],
            total_renders: 0,
        };
        #[cfg(windows)]
        crate::caption::attach(hwnd);
        app.style();
        app
    }
    pub fn optical_active(&self) -> bool {
        #[cfg(windows)]
        { self.optical.is_some() }
        #[cfg(target_os="linux")]
        { false }
    }
    pub fn style(&mut self) {
        let p = &self.pref;
        let dark = match p.theme {
            0 => self.os_dark,
            1 => false,
            _ => true,
        };
        let lite = p.reduced_graphics();
        let material = if lite { 3 } else { p.material };
        let key = (
            material,
            dark,
            p.tint,
            p.accent,
            p.reduced,
            p.effective_mode(),
            p.theme,
        );
        if self.style_key == Some(key) {
            return;
        }
        if lite && self.style_key.is_some_and(|old| old.5 != key.5) {
            // Drop whole, deeply zoomed pages as soon as we switch budgets.
            let active_id = self.active.map(|i| self.tabs[i].id);
            self.tiles
                .retain(|k, _| Some(k.id) == active_id && !k.needs_regions(p.eco()));
        }
        self.style_key = Some(key);
        let live = platform::appearance(self.hwnd, material, dark);
        self.theme = Theme::new(dark, p.accent, p.tint, material, live);
        if p.theme == 3 {
            self.theme.bg = C::BLACK;
            self.theme.page = C::BLACK
        }
        let mut v = if dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        v.override_text_color = Some(self.theme.fg);
        v.window_fill = self.theme.bg;
        v.window_corner_radius = 20.into();
        v.menu_corner_radius = 13.into();
        v.selection.bg_fill = self.theme.accent;
        v.hyperlink_color = self.theme.accent;
        self.ctx.set_visuals(v);
        self.ctx.style_mut(|s| {
            s.animation_time = if p.reduced || lite { 0. } else { 0.13 };
            s.spacing.button_padding = vec2(12., 7.);
            s.spacing.item_spacing = vec2(7., 7.);
            s.spacing.window_margin = 18.into();
            s.spacing.interact_size.y = 30.;
            for w in [
                &mut s.visuals.widgets.hovered,
                &mut s.visuals.widgets.active,
                &mut s.visuals.widgets.inactive,
            ] {
                w.corner_radius = 12.into();
                w.bg_stroke = Stroke::NONE;
            }
        });
        self.ctx.request_repaint();
    }
    pub fn persist(&mut self) {
        self.pref.session = self.tabs.iter().map(|t| t.path.clone()).collect();
        for t in &self.tabs {
            self.pref.pos.insert(t.path.clone(), t.page);
        }
        if let Ok(data) = serde_json::to_vec_pretty(&self.pref) {
            let _ = atomic(&platform::root().join("settings.json"), &data, false);
        }
    }
    pub fn activate(&mut self, i: Option<usize>) {
        self.annotation.close();
        self.dragged = None;
        self.drag_tab = None;
        self.active = i;
        self.links = LinkCache::default();
        if self.pref.reduced_graphics() {
            let id = i.map(|i| self.tabs[i].id);
            self.tiles.retain(|k, _| Some(k.id) == id);
        }
        self.panel = 0;
        self.thumb_jump = true;
        self.stroke = None;
        self.seq = self.worker.generation();
        let title = i.map_or("LUMEN PDF".into(), |i| {
            format!("{} — LUMEN PDF", name(&self.tabs[i].path))
        });
        self.ctx.send_viewport_cmd(ViewportCommand::Title(title));
        self.ctx.request_repaint();
    }
    pub fn show(&mut self, d: Dialog, text: impl Into<String>) {
        self.annotation.close();
        self.dialog = d;
        self.field = text.into();
        self.initial = true;
        self.ctx.request_repaint();
    }
    pub fn follow_link(&mut self, pos: Pos2) {
        if self.links.pending {
            self.links.click = Some(pos);
            return;
        }
        let target = self
            .links
            .items
            .iter()
            .find(|l| l.rect.contains(pos))
            .map(|l| l.target.clone());
        match target {
            Some(Target::Page(page)) => self.jump(page),
            Some(Target::Web(url)) => {
                self.web_error = None;
                self.show(Dialog::Web(true), url.as_ref());
            }
            None => {}
        }
    }
    pub fn tell(&mut self, s: impl Into<String>) {
        self.message = Some((s.into(), Instant::now()));
        self.ctx.request_repaint_after(Duration::from_secs(3));
    }
    pub fn load(&mut self, path: PathBuf, recover: bool) {
        let id = self.next;
        self.next += 1;
        self.busy = true;
        self.worker
            .send(id, Job::Open(path, String::new(), recover));
    }
    pub fn open(&mut self) {
        if let Some(files) = picker().pick_files() {
            self.pending.extend(files.into_iter().rev());
            self.ctx.request_repaint()
        }
    }
    pub fn job(&mut self, j: Job) {
        if !self.busy {
            self.seq = self.worker.generation();
            if let Some(i) = self.active {
                self.busy = true;
                self.worker.send(self.tabs[i].id, j);
                self.ctx.request_repaint()
            }
        }
    }
    pub fn edit(&mut self, e: Edit) {
        self.job(Job::Change(e, self.pref.eco()))
    }
    pub fn save(&mut self, as_new: bool) {
        if self.busy {
            return;
        }
        let Some(i) = self.active else { return };
        let t = &self.tabs[i];
        let path = if as_new
            || t.recovery
            || t.path.ends_with("Welcome.pdf")
                && t.path.parent()
                    == std::env::current_exe()
                        .unwrap()
                        .parent()
                        .and_then(|d| d.canonicalize().ok())
                        .as_deref()
        {
            let Some(p) = picker().set_file_name(name(&t.path)).save_file() else {
                self.after_save = None;
                self.quit = false;
                return;
            };
            p
        } else {
            t.path.clone()
        };
        self.job(Job::Save(path, self.pref.backup))
    }
    pub fn close(&mut self, id: u64, discard: bool) {
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        if self.busy {
            return;
        }
        if self.tabs[i].meta.dirty && !discard {
            self.activate(Some(i));
            self.show(Dialog::Close(id), "");
            return;
        }
        if self.quit {
            self.tabs[i].meta.dirty = false;
            if discard {
                platform::clear(&self.tabs[i].path)
            }
            self.ctx.request_repaint();
            return;
        }
        let t = self.tabs.remove(i);
        self.pref.pos.insert(t.path.clone(), t.page);
        self.closed.push(t.path);
        self.worker.send(id, Job::Close);
        self.tiles.retain(|k, _| k.id != id);
        let next = self.active.and_then(|n| {
            if self.tabs.is_empty() {
                None
            } else {
                Some(if n > i {
                    n - 1
                } else {
                    n.min(self.tabs.len() - 1)
                })
            }
        });
        self.activate(next);
        self.persist()
    }
    pub fn jump(&mut self, page: usize) {
        if let Some(i) = self.active {
            let t = &mut self.tabs[i];
            t.page = page.min(t.meta.sizes.len() - 1);
            t.jump = Some(t.page);
            self.thumb_jump = true;
            self.ctx.request_repaint()
        }
    }
    pub fn zoom(&mut self, mul: f32, fit: u8) {
        if let Some(i) = self.active {
            let t = &mut self.tabs[i];
            t.fit = fit;
            t.fit_ref = t.page;
            t.zoom = (t.zoom * mul).clamp(0.2, 6.);
            if fit != 0 {
                t.jump = Some(t.page);
            }
            self.ctx.request_repaint()
        }
    }
    pub fn sidebar(&mut self, n: usize) {
        self.side = true;
        self.panel = n;
        self.thumb_jump = true;
        self.search_focus = n == 3;
        self.seq = self.worker.generation();
        if let Some(i) = self.active {
            if n == 2 {
                self.worker
                    .send(self.tabs[i].id, Job::Notes(None, self.seq));
            }
        }
        self.ctx.request_repaint()
    }
    pub fn select_tool(&mut self, i: usize) {
        self.annotation.close();
        self.tool = i;
        self.stroke = None;
        if i == 6 {
            self.show(Dialog::Signature, "")
        } else if i == 2 || i == 9 {
            self.color = [255, 217, 65]
        } else if matches!(i,3..=5|10..=14) {
            self.color = if i == 4 { [24, 28, 40] } else { [25, 103, 224] }
        }
    }
    pub fn cancel_shell_request(&mut self) {
        self.shell_request = None;
    }
    pub fn poll(&mut self) {
        while let Ok((id, res)) = self.worker.rx.try_recv() {
            let i = self.tabs.iter().position(|t| t.id == id);
            match res {
                Err(e) => {
                    self.cancel_shell_request();
                    self.busy = false;
                    self.after_save = None;
                    self.quit = false;
                    self.show(Dialog::Error(e), "");
                }
                Ok(Done::Password(p)) => {
                    self.busy = false;
                    self.show(Dialog::Password(id, p), "")
                }
                Ok(Done::Open(path, meta, recovery)) => {
                    self.busy = false;
                    let page = self
                        .pref
                        .pos
                        .get(&path)
                        .copied()
                        .unwrap_or(0)
                        .min(meta.sizes.len() - 1);
                    self.pref.recent.retain(|p| *p != path);
                    self.pref.recent.insert(0, path.clone());
                    self.pref.recent.truncate(30);
                    self.tabs.push(Tab {
                        id,
                        path,
                        meta,
                        rev: 0,
                        page,
                        zoom: 1.,
                        fit: 1,
                        fit_ref: page,
                        layout_key: None,
                        layout_size: Vec2::ZERO,
                        rows: vec![],
                        mode: 0,
                        offset: Vec2::ZERO,
                        target: Vec2::ZERO,
                        last_scale: 0.,
                        jump: Some(page),
                        recovery,
                        notes: vec![],
                        results: vec![],
                        search: String::new(),
                        selection: None,
                    });
                    let index = self.tabs.len() - 1;
                    self.activate(Some(index));
                    self.persist();
                    if let Some((_, verb)) = self
                        .shell_request
                        .take_if(|(p, _)| p == &self.tabs[index].path)
                    {
                        match verb {
                            PdfVerb::Print => self.action("Print"),
                            PdfVerb::Edit if self.tabs[index].meta.locked => {
                                self.tell("This PDF is read-only.")
                            }
                            PdfVerb::Edit => {
                                self.select_tool(5);
                                self.tell("Edit text selected. Click text or choose another tool.");
                            }
                        }
                    }
                }
                Ok(Done::Bad(k, msg)) => {
                    self.requested = None;
                    self.failed.push(k);
                    self.tell(msg)
                }
                Ok(Done::Page(k, img)) => {
                    self.requested = None;
                    self.total_renders += 1;
                    if i.is_some_and(|i| self.tabs[i].rev == k.revision)
                        && (!self.pref.reduced_graphics()
                            || (self.active == i && !k.needs_regions(self.pref.eco())))
                    {
                        self.tiles.insert(
                            k,
                            Cached {
                                tex: self.ctx.load_texture("pdf", img, TextureOptions::LINEAR),
                                last: self.frame,
                            },
                        );
                    }
                }
                Ok(Done::Changed(meta)) => {
                    #[cfg(target_os = "linux")]
                    if meta.dirty && platform::take_recovery_warning() {
                        self.tell("Recovery unavailable. Save your changes with Ctrl+S.");
                    }
                    self.busy = false;
                    if let Some(i) = i {
                        let t = &mut self.tabs[i];
                        t.meta = meta;
                        t.page = t.page.min(t.meta.sizes.len() - 1);
                        t.rev += 1;
                        t.selection = None;
                        t.results.clear();
                        self.tiles.retain(|k, _| k.id != id);
                        if self.panel == 2 {
                            self.sidebar(2)
                        }
                    }
                }
                Ok(Done::Saved(path)) => {
                    self.busy = false;
                    if let Some(i) = i {
                        let t = &mut self.tabs[i];
                        t.path = path.clone();
                        t.meta.dirty = false;
                        t.recovery = false;
                        self.pref.recent.retain(|p| *p != path);
                        self.pref.recent.insert(0, path);
                        if self.active == Some(i) {
                            self.ctx.send_viewport_cmd(ViewportCommand::Title(format!(
                                "{} — LUMEN PDF",
                                name(&t.path)
                            )))
                        }
                        self.tell("Saved");
                        self.persist();
                        if self.after_save.take() == Some(id) {
                            self.close(id, false)
                        }
                    }
                }
                Ok(Done::Links(rev, page, items)) => {
                    if self.links.key == Some((id, rev, page))
                        && self.active == i
                        && i.is_some_and(|i| self.tabs[i].rev == rev)
                    {
                        self.links.items = items;
                        self.links.pending = false;
                        if let Some(pos) = self.links.click.take() {
                            if matches!(self.dialog, Dialog::None) && self.tool == 0 {
                                self.follow_link(pos);
                            }
                        }
                    }
                }
                Ok(Done::Selection(page, s, rects)) => {
                    self.busy = false;
                    if let Some(i) = i {
                        if rects.is_empty() {
                            self.tell("Drag across selectable text, or use Free highlight.")
                        } else if self.active == Some(i) && matches!(self.tool, 2 | 7 | 8) {
                            let kind = match self.tool {
                                7 => 10,
                                8 => 12,
                                _ => 9,
                            };
                            self.edit(Edit::Mark {
                                page,
                                kind,
                                rects,
                                points: vec![],
                                rgb: self.color,
                                opacity: if kind == 9 { 105 } else { 255 },
                                width: self.width,
                                text: s,
                                note: String::new(),
                            });
                        } else {
                            self.tabs[i].selection = Some((page, s, rects))
                        }
                    }
                }
                Ok(Done::Run(page, index, s)) => {
                    self.busy = false;
                    if i == self.active {
                        self.show(Dialog::Replace(page, index), s)
                    }
                }
                Ok(Done::Found(seq, v)) => {
                    if seq == self.seq {
                        if let Some(i) = i {
                            self.tabs[i].results = v;
                        }
                    }
                }
                Ok(Done::Notes(seq, v)) => {
                    if seq == self.seq {
                        if let Some(i) = i {
                            self.tabs[i].notes = v;
                        }
                    }
                }
                Ok(Done::Printed(result)) => {
                    self.busy = false;
                    self.print.progress = None;
                    match result {
                        Ok(true) => {
                            self.dialog = Dialog::None;
                            self.tell("Sent to printer");
                        }
                        Ok(false) => {
                            self.print.error = None;
                        }
                        Err(reason) => {
                            self.print.error = Some(reason);
                            self.quit = false;
                        }
                    }
                    if self.quit {
                        self.dialog = Dialog::None;
                    }
                    self.ctx.request_repaint();
                }
                Ok(Done::Message(m)) => {
                    self.busy = false;
                    self.tell(m)
                }
                Ok(Done::Nothing) => {}
            }
        }
        if !self.busy && matches!(self.dialog, Dialog::None) {
            if self.quit {
                if let Some(t) = self.tabs.iter().find(|t| t.meta.dirty) {
                    self.close(t.id, false)
                } else {
                    self.persist();
                    self.allow_exit = true;
                    self.ctx.send_viewport_cmd(ViewportCommand::Close)
                }
            } else if let Some(path) = self.pending.pop() {
                let p = path.canonicalize().unwrap_or(path);
                if let Some(i) = self.tabs.iter().position(|t| t.path == p) {
                    self.activate(Some(i))
                } else if platform::has_recovery(&p) {
                    self.show(Dialog::Recover(p), "")
                } else {
                    self.load(p, false)
                }
            }
        }
    }
}

#[test]
fn launch_override_does_not_change_saved_profile() {
    let mut p: Prefs = serde_json::from_str(r#"{"material":2}"#).unwrap();
    assert_eq!(p.performance, 0);
    p.performance = 1;
    assert!(!p.reduced_graphics());
    p.launch_mode = Some(LITE);
    assert!(p.reduced_graphics());
    let saved: Prefs = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert!(!saved.reduced_graphics());
    assert_eq!(saved.material, 2);
    p.launch_mode = Some(ECO);
    assert!(p.eco());
    assert!(p.reduced_graphics());
    p.launch_mode = None;
    p.performance = LITE;
    assert!(p.reduced_graphics());
    assert!(!p.eco());
}

#[test]
fn setup_applies_once_across_upgrades() {
    for (index, name) in performance::MODES.iter().enumerate() {
        let mut p: Prefs =
            serde_json::from_str(r#"{"performance":1,"material":2,"theme":3,"smooth":false}"#)
                .unwrap();
        p.apply_setup(&format!("{name}|first"));
        assert_eq!(p.performance, index);
        assert_eq!((p.theme, p.material, p.smooth), (3, 2, false));
        let changed = (index + 1) % 4;
        p.performance = changed;
        let mut saved: Prefs = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        saved.apply_setup(&format!("{name}|first"));
        assert_eq!(saved.performance, changed);
        saved.apply_setup(&format!("{name}|second"));
        assert_eq!(saved.performance, index);
    }
}

#[test]
fn pdf_verbs_are_explicit_and_single_document_only() {
    for (flag, expected) in [("--edit", PdfVerb::Edit), ("--print", PdfVerb::Print)] {
        let p = PathBuf::from("Résumé sample.pdf");
        let mut args = vec![PathBuf::from(flag), p.clone()];
        assert_eq!(shell_request(&mut args), Some((p.clone(), expected)));
        assert_eq!(args, vec![p]);
    }
    let mut args = vec![PathBuf::from("a.pdf"), PathBuf::from("b.pdf")];
    assert_eq!(shell_request(&mut args), None);
    assert_eq!(args.len(), 2);
}
