use crate::{app::*, icons::icon, pdf::Edit, platform, style::*, worker::Job};
use eframe::egui::*;
use std::time::Duration;

pub const COMMANDS: &[(&str, &str)] = &[
    ("Open PDF", "Ctrl+O"),
    ("Open PDF from URL", "Ctrl+L"),
    ("Save", "Ctrl+S"),
    ("Save as", "Ctrl+Shift+S"),
    ("New tab", "Ctrl+T"),
    ("Close tab", "Ctrl+W"),
    ("Reopen closed", "Ctrl+Shift+T"),
    ("Search", "Ctrl+F"),
    ("Organize pages", ""),
    ("Export notes", ""),
    ("Print", "Ctrl+P"),
    ("Fit page", "Ctrl+0"),
    ("Fit width", ""),
    ("Bookmark page", "Ctrl+D"),
    ("Highlights", ""),
    ("Reading ruler", ""),
    ("Focus mode", "F9"),
    ("Settings", "Ctrl+,"),
    ("Undo", "Ctrl+Z"),
    ("Redo", "Ctrl+Y"),
];
impl App {
    pub fn action(&mut self, a: &str) {
        match a {
            "Open PDF" => self.open(),
            "Open PDF from URL" => {
                self.web_error = None;
                self.show(Dialog::Web(false), "");
            }
            "New tab" => self.activate(None),
            "Close tab" => {
                if let Some(i) = self.active {
                    self.close(self.tabs[i].id, false)
                }
            }
            "Reopen closed" => {
                if let Some(p) = self.closed.pop() {
                    self.pending.push(p);
                    self.ctx.request_repaint()
                }
            }
            "Save" => self.save(false),
            "Save as" => self.save(true),
            "Settings" => self.show(Dialog::Settings, ""),
            "Commands" => self.show(Dialog::Commands, ""),
            "Search" => {
                if self.active.is_some() {
                    self.sidebar(3)
                } else {
                    self.search_focus = true
                }
            }
            "Organize pages" => {
                if let Some(i) = self.active {
                    let page = self.tabs[i].page + 1;
                    self.org_dest = page;
                    self.show(Dialog::Organize, page.to_string())
                }
            }
            "Print" => {
                if let Some(i) = self.active {
                    if !self.tabs[i].meta.print {
                        self.show(
                            Dialog::Error("This document does not allow printing.".into()),
                            "",
                        );
                    } else if !self.busy {
                        self.print =
                            crate::printing::Form::open(self.tabs[i].id, self.tabs[i].page);
                        self.show(Dialog::Print, "");
                    } else {
                        self.tell("Please wait for the current operation to finish.")
                    }
                }
            }
            "Export notes" => {
                if self.active.is_some() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Study notes", &["md", "txt"])
                        .set_file_name("Notes.md")
                        .save_file()
                    {
                        self.job(Job::Notes(Some(p), 0))
                    }
                }
            }
            "Bookmark page" => {
                if let Some(i) = self.active {
                    let t = &self.tabs[i];
                    let m = self.pref.marks.entry(t.path.clone()).or_default();
                    if m.contains(&t.page) {
                        m.retain(|&p| p != t.page);
                        self.tell("Bookmark removed")
                    } else {
                        m.push(t.page);
                        self.tell("Bookmark added")
                    }
                    self.persist()
                }
            }
            "Fit page" => self.zoom(1., 1),
            "Fit width" => self.zoom(1., 2),
            "Focus mode" => {
                self.focus = !self.focus;
                self.side = !self.focus
            }
            "Reading ruler" => self.ruler = !self.ruler,
            "Undo" => self.edit(Edit::Undo),
            "Redo" => self.edit(Edit::Redo),
            "Highlights" => self.sidebar(2),
            "Field guide" => {
                let p = std::env::current_exe()
                    .unwrap()
                    .parent()
                    .unwrap()
                    .join("Welcome.pdf");
                self.pending.push(p);
                self.ctx.request_repaint()
            }
            _ => {
                if let Some(n) = TOOLS.iter().position(|v| *v == a) {
                    self.select_tool(n)
                }
            }
        }
    }
    fn keys(&mut self, c: &Context) {
        if !matches!(self.dialog, Dialog::None) {
            return;
        }
        if !c.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, Event::Key { pressed: true, .. } | Event::Copy))
        }) {
            return;
        }
        let typing = c.wants_keyboard_input();
        let mut cmd = None;
        {
            let i = c.input(|i| i.clone());
            let k = |v| i.key_pressed(v);
            if i.modifiers.ctrl {
                cmd = if k(Key::O) {
                    Some("Open PDF")
                } else if k(Key::L) {
                    Some("Open PDF from URL")
                } else if k(Key::S) {
                    Some(if i.modifiers.shift { "Save as" } else { "Save" })
                } else if k(Key::F) {
                    Some("Search")
                } else if k(Key::T) {
                    Some(if i.modifiers.shift {
                        "Reopen closed"
                    } else {
                        "New tab"
                    })
                } else if k(Key::W) {
                    Some("Close tab")
                } else if k(Key::K) {
                    Some("Commands")
                } else if k(Key::Comma) {
                    Some("Settings")
                } else if k(Key::P) {
                    Some("Print")
                } else if k(Key::D) {
                    Some("Bookmark page")
                } else if !typing && k(Key::Z) {
                    Some("Undo")
                } else if !typing && k(Key::Y) {
                    Some("Redo")
                } else if k(Key::Num0) {
                    Some("Fit page")
                } else {
                    None
                };
                if k(Key::Tab) && !self.tabs.is_empty() {
                    let n = self.tabs.len();
                    self.activate(Some(
                        (self.active.unwrap_or(0) + if i.modifiers.shift { n - 1 } else { 1 }) % n,
                    ));
                }
                if k(Key::Plus) || k(Key::Equals) {
                    self.zoom(1.1, 0)
                }
                if k(Key::Minus) {
                    self.zoom(1. / 1.1, 0)
                }
            } else if k(Key::F9) {
                cmd = Some("Focus mode")
            } else if k(Key::F11) {
                c.send_viewport_cmd(ViewportCommand::Fullscreen(
                    !i.viewport().fullscreen.unwrap_or(false),
                ))
            } else if k(Key::Escape) && self.annotation.back() {
                self.stroke = None;
            } else if k(Key::Escape) {
                self.tool = 0;
                self.stroke = None;
                if self.focus {
                    cmd = Some("Focus mode")
                }
                if let Some(n) = self.active {
                    self.tabs[n].selection = None
                }
            } else if !typing {
                if let Some(n) = self.active {
                    let p = self.tabs[n].page;
                    if k(Key::PageDown) || k(Key::ArrowRight) {
                        self.jump(p + 1)
                    } else if k(Key::PageUp) || k(Key::ArrowLeft) {
                        self.jump(p.saturating_sub(1))
                    }
                    if let Some(n) = self
                        .pref
                        .keys
                        .iter()
                        .position(|s| Key::from_name(s).is_some_and(k))
                    {
                        if n < 6 {
                            self.select_tool([0, 2, 3, 4, 5, 6][n])
                        }
                    }
                }
            }
            if !typing && i.events.iter().any(|e| matches!(e, Event::Copy)) {
                if let Some(n) = self.active {
                    let t = &self.tabs[n];
                    if let Some((_, s, _)) = &t.selection {
                        if t.meta.copy {
                            c.copy_text(s.clone());
                        }
                    }
                }
            }
        }
        if let Some(a) = cmd {
            self.action(a)
        }
    }
    fn header(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.theme;
        let c = ui.ctx().clone();
        let p = ui.painter().clone();
        t.pane(&p, r, 27);
        let y = r.center().y;
        let drag = ui.interact(r, Id::new("title"), Sense::click_and_drag());
        if drag.drag_started() {
            c.send_viewport_cmd(ViewportCommand::StartDrag)
        }
        if drag.double_clicked() {
            maximize(&c)
        }
        let dots = box_at(if self.side { 22. } else { 13. }, y - 16., 69., 32.);
        let mut skip = vec![dots, box_at(r.left() + 7., y - 20., 40., 40.)];
        let over = ui.rect_contains_pointer(dots);
        for (j, (col, s, tip)) in [
            (0xff6058, "×", "Close"),
            (0xffbd2e, "−", "Minimize"),
            (0x28c941, "+", "Maximize or restore"),
        ]
        .into_iter()
        .enumerate()
        {
            let q = dots.min + vec2(11. + j as f32 * 23., 16.);
            let a = ui
                .interact(
                    Rect::from_center_size(q, vec2(22., 32.)),
                    Id::new(tip),
                    Sense::click(),
                )
                .on_hover_text(tip);
            p.circle_filled(q, 6.8, rgb(col));
            p.circle_stroke(q, 6.8, Stroke::new(0.6_f32, C::from_black_alpha(60)));
            if over || a.has_focus() {
                center(&p, q - vec2(0., 1.), s, 13., C::from_black_alpha(185))
            }
            if a.clicked() {
                match j {
                    0 => c.send_viewport_cmd(ViewportCommand::Close),
                    1 => c.send_viewport_cmd(ViewportCommand::Minimized(true)),
                    _ => maximize(&c),
                }
            }
        }
        if t.btn(
            ui,
            box_at(r.left() + 8., y - 19., 38., 38.),
            "Sidebar",
            "Toggle sidebar",
            false,
        ) {
            self.side = !self.side
        }
        let mut x = r.right() - 8.;
        let mut action = None;
        let mut button = |ui: &mut Ui, n: &str, tit: &'static str| {
            x -= 38.;
            if t.btn(ui, box_at(x, y - 19., 38., 38.), n, tit, false) {
                action = Some(tit)
            }
        };
        button(ui, "More", "Commands");
        if self.active.is_some() {
            if r.width() < 790. {
                button(ui, "Find", "Search")
            }
            if !self.focus {
                button(ui, "Focus", "Focus mode");
                if r.width() > 650. {
                    button(ui, "Export", "Export notes")
                }
                button(ui, "Print", "Print");
                button(ui, "Organize", "Organize pages");
                if r.width() > 650. {
                    button(ui, "SaveAs", "Save as")
                }
                button(ui, "Save", "Save");
                if r.width() > 700. {
                    button(ui, "Globe", "Open PDF from URL");
                }
                button(ui, "Open", "Open PDF")
            }
            if r.width() >= 790. {
                let b = box_at(r.right() - 183., y - 16., 132., 32.);
                x -= 137.;
                // Place the expanded search affordance before the action group.
                let b = b.translate(vec2(x - b.left(), 0.));
                p.rect_filled(b, 16, alpha(t.fg, 20));
                icon(&p, b.left_center() + vec2(17., 0.), "Find", 16., t.fg);
                label(&p, b.left_center() + vec2(34., 0.), "Search", 13., t.muted);
                if t.hit(ui, b, "Search", false).clicked() {
                    action = Some("Search")
                }
            }
        } else {
            x -= 112.;
            if t.pill(ui, box_at(x, y - 17., 107., 34.), "Open PDF…", true) {
                action = Some("Open PDF")
            }
            if r.width() > 630. {
                x -= 106.;
                if t.pill(ui, box_at(x, y - 17., 101., 34.), "Open URL…", false) {
                    action = Some("Open PDF from URL");
                }
            } else {
                x -= 38.;
                if t.btn(
                    ui,
                    box_at(x, y - 19., 38., 38.),
                    "Globe",
                    "Open PDF from URL",
                    false,
                ) {
                    action = Some("Open PDF from URL");
                }
            }
            let wid = if r.width() < 680. { 115. } else { 186. };
            x -= wid + 9.;
            let search = ui.put(
                box_at(x, y - 16., wid, 32.),
                TextEdit::singleline(&mut self.filter)
                    .hint_text("   Search")
                    .margin(vec2(9., 5.)),
            );
            if self.search_focus {
                search.request_focus();
                self.search_focus = false;
            }
        }
        if !self.tabs.is_empty() {
            if ui.is_enabled()
                && self.tabs.len() > 1
                && c.input(|i| {
                    i.pointer.hover_pos().is_some_and(|p| r.contains(p))
                        && i.raw_scroll_delta.y != 0.
                })
            {
                let delta = c.input(|i| i.raw_scroll_delta.y);
                let count = self.tabs.len();
                let i = self.active.unwrap_or(0);
                self.activate(Some(if delta < 0. {
                    (i + 1) % count
                } else {
                    (i + count - 1) % count
                }));
            }
            x -= 36.;
            if t.btn(ui, box_at(x, y - 18., 36., 36.), "Plus", "New tab", false) {
                action = Some("New tab")
            }
            skip.push(box_at(x, y - 21., r.right() - x, 42.));
            let start = r.left() + 50.;
            let available = x - start;
            let mut chosen = None;
            let mut close = None;
            let mut swap = None;
            let max = (available / 114.).floor().max(1.) as usize;
            let first = self.active.unwrap_or(0).saturating_sub(max - 1);
            let count = (self.tabs.len() - first).min(max);
            let tw = (available / count as f32).min(280.);
            if let Some(j) = self.active.filter(|_| self.tabs.len() > 1) {
                let b = box_at(start + (j - first) as f32 * tw, y - 20., tw - 3., 40.);
                let lens = crate::glass::lens(&c, "active-tab", b, self.pref.reduced || !t.glass);
                if t.glass {
                    crate::glass::paint(&p, lens, 19., t.dark, crate::glass::Source::Pill);
                }
                p.rect_filled(lens, 19, alpha(t.fg, 21));
            }
            for (j, tab) in self.tabs.iter().enumerate().skip(first).take(count) {
                let b = box_at(start + (j - first) as f32 * tw, y - 20., tw - 3., 40.);
                let selected = self.active == Some(j);
                if self.tabs.len() > 1 && !selected {
                    skip.push(b)
                } else {
                    skip.push(Rect::from_center_size(
                        b.right_center() - vec2(15., 0.),
                        vec2(25., 25.),
                    ))
                }
                let a = ui
                    .interact(b, Id::new(("tab", tab.id)), Sense::click_and_drag())
                    .on_hover_text(tab.path.to_string_lossy());
                let title = format!(
                    "{}{}",
                    if tab.meta.dirty { "• " } else { "" },
                    name(&tab.path)
                );
                fit_label(
                    &p,
                    b.left_center() + vec2(11., if self.tabs.len() == 1 { -8. } else { 0. }),
                    &title,
                    14.5,
                    t.fg,
                    b.width() - 42.,
                );
                if self.tabs.len() == 1 {
                    label(
                        &p,
                        b.left_center() + vec2(11., 9.),
                        &format!(
                            "{} pages{}",
                            tab.meta.sizes.len(),
                            if tab.meta.locked {
                                "  ·  Read only"
                            } else {
                                ""
                            }
                        ),
                        11.5,
                        t.muted,
                    )
                }
                if a.clicked() {
                    chosen = Some(j)
                }
                if a.drag_started() {
                    self.drag_tab = Some(j)
                }
                if ui.rect_contains_pointer(b) && c.input(|i| i.pointer.any_released()) {
                    if let Some(old) = self.drag_tab.take() {
                        swap = Some((old, j))
                    }
                }
                if t.btn(
                    ui,
                    Rect::from_center_size(b.right_center() - vec2(15., 0.), vec2(23., 23.)),
                    "Close",
                    "Close tab",
                    false,
                ) {
                    close = Some(tab.id)
                }
            }
            if let Some((a, b)) = swap {
                if a < self.tabs.len() {
                    self.tabs.swap(a, b);
                    chosen = Some(b)
                }
            }
            if c.input(|i| i.pointer.any_released()) {
                self.drag_tab = None
            }
            if let Some(i) = chosen {
                self.activate(Some(i))
            }
            if let Some(id) = close {
                self.close(id, false)
            }
        } else {
            skip.push(box_at(x, y - 21., r.right() - x, 42.));
            label(
                &p,
                pos2(r.left() + 59., y - 8.),
                if self.pinned { "Pinned" } else { "Recents" },
                16.,
                t.fg,
            );
            label(
                &p,
                pos2(r.left() + 59., y + 10.),
                &format!(
                    "{} documents",
                    if self.pinned {
                        self.pref.pinned.len()
                    } else {
                        self.pref.recent.len()
                    }
                ),
                12.,
                t.muted,
            )
        }
        #[cfg(windows)]
        crate::caption::layout(
            c.pixels_per_point(),
            skip,
            !matches!(self.dialog, Dialog::None),
        );
        if let Some(a) = action {
            self.action(a)
        }
    }
    fn library(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.theme;
        let p = ui.painter().clone();
        p.rect_filled(r, 18, t.bg);
        let banner = box_at(
            r.left(),
            r.top(),
            r.width(),
            (r.height() * 0.27).clamp(115., 215.),
        );
        landscape(&p, banner, t.dark);
        let x = r.left() + 38.;
        let y = banner.bottom() + 39.;
        label(&p, pos2(x, y), "LUMEN PDF", 30., t.fg);
        label(
            &p,
            pos2(x, y + 31.),
            "Drop a PDF here or paste a link with Ctrl+L.",
            15.,
            t.muted,
        );
        label(
            &p,
            pos2(x, y + 78.),
            if self.pinned { "Pinned" } else { "Recents" },
            19.,
            t.fg,
        );
        let list = box_at(x, y + 101., r.width() - 76., r.bottom() - y - 113.);
        let files = if self.pinned {
            &self.pref.pinned
        } else {
            &self.pref.recent
        };
        let query = self.filter.to_lowercase();
        let v: Vec<_> = files
            .iter()
            .filter(|path| name(path).to_lowercase().contains(&query))
            .cloned()
            .collect();
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            ScrollArea::vertical().id_salt("library").show(ui, |ui| {
                let w = ui.available_width();
                if v.is_empty() {
                    let (b, _) = ui.allocate_exact_size(vec2(w, 67.), Sense::hover());
                    ui.painter().rect_filled(b, 16, t.card);
                    label(
                        ui.painter(),
                        b.left_center() + vec2(17., 0.),
                        if !query.is_empty() {
                            "No matching documents"
                        } else if self.pinned {
                            "Select the star beside a document to pin it."
                        } else {
                            "PDFs you open will appear here."
                        },
                        14.,
                        t.muted,
                    );
                }
                for path in v {
                    let (b, _) = ui.allocate_exact_size(vec2(w, 70.), Sense::hover());
                    let p = ui.painter().clone();
                    p.rect_filled(b, 16, t.card);
                    let a = t.hit(ui, b, &name(&path), false);
                    let q = b.left_center() + vec2(33., 0.);
                    p.rect_filled(Rect::from_center_size(q, vec2(37., 43.)), 9, t.accent);
                    icon(&p, q, "Pages", 24., C::WHITE);
                    fit_label(
                        &p,
                        b.left_center() + vec2(68., -10.),
                        &name(&path),
                        16.,
                        t.fg,
                        w - 132.,
                    );
                    label(
                        &p,
                        b.left_center() + vec2(68., 10.),
                        &self.pref.pos.get(&path).map_or("PDF document".into(), |v| {
                            format!("Continue on page {}", v + 1)
                        }),
                        13.,
                        t.muted,
                    );
                    let pinned = self.pref.pinned.contains(&path);
                    if t.btn(
                        ui,
                        Rect::from_center_size(b.right_center() - vec2(28., 0.), Vec2::splat(35.)),
                        "Star",
                        "Pin or unpin",
                        pinned,
                    ) {
                        if pinned {
                            self.pref.pinned.retain(|x| *x != path)
                        } else {
                            self.pref.pinned.push(path.clone())
                        }
                        self.persist()
                    }
                    if a.on_hover_text(path.to_string_lossy()).clicked() {
                        self.pending.push(path);
                        self.ctx.request_repaint()
                    }
                }
                let (b, _) = ui.allocate_exact_size(vec2(w, 44.), Sense::hover());
                ui.painter().rect_filled(b, 18, t.card);
                if t.row(ui, b, "Book", "Explore the Lumen field guide", false) {
                    self.action("Field guide")
                }
            });
        });
    }
    fn left(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.theme;
        let p = ui.painter().clone();
        t.pane(&p, r, 22);
        let row = |y| box_at(r.left() + 10., r.top() + y, r.width() - 20., 36.);
        label(
            &p,
            row(45.).left_center() + vec2(10., 0.),
            if self.active.is_none() {
                "Library"
            } else {
                "Document"
            },
            12.,
            t.muted,
        );
        if self.active.is_none() {
            if t.row(ui, row(78.), "Clock", "Recents", !self.pinned) {
                self.pinned = false;
                self.filter.clear()
            }
            if t.row(ui, row(117.), "Star", "Pinned", self.pinned) {
                self.pinned = true;
                self.filter.clear()
            }
            label(
                &p,
                row(170.).left_center() + vec2(10., 0.),
                "Resources",
                12.,
                t.muted,
            );
            if t.row(ui, row(204.), "Book", "Field guide", false) {
                self.action("Field guide")
            }
            if t.row(ui, row(243.), "Open", "Open PDF…", false) {
                self.open()
            }
        } else {
            for (j, (n, title)) in [
                ("Pages", "Thumbnails"),
                ("Outline", "Outline"),
                ("Highlight", "Highlights"),
                ("Find", "Search"),
            ]
            .into_iter()
            .enumerate()
            {
                if t.row(ui, row(78. + j as f32 * 39.), n, title, self.panel == j) {
                    self.sidebar(j)
                }
            }
            p.hline(
                r.left() + 17. ..=r.right() - 17.,
                r.top() + 240.,
                Stroke::new(1_f32, alpha(t.fg, 28)),
            );
            let a = box_at(
                r.left() + 12.,
                r.top() + 250.,
                r.width() - 24.,
                r.height() - 310.,
            );
            self.side_content(ui, a);
        }
        let b = row(r.height() - 49.);
        if t.row(
            ui,
            box_at(b.left(), b.top(), b.width() - 44., 36.),
            "Settings",
            "Settings",
            false,
        ) {
            self.show(Dialog::Settings, "")
        }
        if t.btn(
            ui,
            box_at(b.right() - 36., b.top(), 36., 36.),
            "Theme",
            "Switch appearance",
            false,
        ) {
            self.pref.theme = if self.theme.dark { 1 } else { 2 };
            self.persist()
        }
        let s = ui
            .interact(
                box_at(r.right() - 2., r.top() + 30., 9., r.height() - 60.),
                Id::new("splitter"),
                Sense::drag(),
            )
            .on_hover_cursor(CursorIcon::ResizeHorizontal);
        if s.dragged() {
            self.pref.sidebar = (self.pref.sidebar + s.drag_delta().x).clamp(202., 350.)
        }
        if s.drag_stopped() {
            self.persist()
        }
    }
    pub fn resize(&self, ui: &mut Ui, r: Rect) {
        use ResizeDirection::*;
        if ui.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        for (j, (b, dir, cursor)) in [
            (
                box_at(0., 0., r.width(), 5.),
                North,
                CursorIcon::ResizeVertical,
            ),
            (
                box_at(0., r.height() - 5., r.width(), 5.),
                South,
                CursorIcon::ResizeVertical,
            ),
            (
                box_at(0., 0., 5., r.height()),
                West,
                CursorIcon::ResizeHorizontal,
            ),
            (
                box_at(r.width() - 5., 0., 5., r.height()),
                East,
                CursorIcon::ResizeHorizontal,
            ),
            (box_at(0., 0., 13., 13.), NorthWest, CursorIcon::ResizeNwSe),
            (
                box_at(r.width() - 13., r.height() - 13., 13., 13.),
                SouthEast,
                CursorIcon::ResizeNwSe,
            ),
            (
                box_at(0., r.height() - 13., 13., 13.),
                SouthWest,
                CursorIcon::ResizeNeSw,
            ),
            (
                box_at(r.width() - 13., 0., 13., 13.),
                NorthEast,
                CursorIcon::ResizeNeSw,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let a = ui
                .interact(b, Id::new(("edge", j)), Sense::drag())
                .on_hover_cursor(cursor);
            if a.drag_started() {
                ui.ctx()
                    .send_viewport_cmd(ViewportCommand::BeginResize(dir))
            }
        }
    }
}
fn maximize(c: &Context) {
    c.send_viewport_cmd(ViewportCommand::Maximized(
        !c.input(|i| i.viewport().maximized.unwrap_or(false)),
    ))
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _: &Context, raw: &mut RawInput) {
        if self.check_ui && !self.optical_active() {
            self.test_input(raw);
            return;
        }
        if self.profile.is_some() {
            raw.events.retain(|e| matches!(e, Event::Screenshot { .. }));
            if self.snapped == 4 && (!self.optical_active() || self.bench) {
                raw.events.push(Event::PointerMoved(pos2(710., 380.)));
                raw.events.push(Event::MouseWheel {
                    unit: MouseWheelUnit::Line,
                    delta: vec2(0., -3.),
                    modifiers: Modifiers::NONE,
                });
                self.snapped = 5
            }
        }
    }
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, c: &Context, frame: &mut eframe::Frame) {
        #[cfg(windows)]
        crate::caption::pace_gl();
        self.frame += 1;
        self.desired.clear();
        self.poll();
        self.style();
        if c.input(|i| i.viewport().close_requested()) && !self.allow_exit {
            c.send_viewport_cmd(ViewportCommand::CancelClose);
            if matches!(self.dialog, Dialog::Web(_)) {
                self.transfer = None;
                self.dialog = Dialog::None;
                self.field.clear();
            } else if matches!(self.dialog, Dialog::Print) {
                if let Some(p) = &self.print.progress {
                    p.cancel()
                } else {
                    self.dialog = Dialog::None;
                }
            } else {
                self.quit = true
            }
            self.ctx.request_repaint()
        }
        if self.allow_exit {
            return;
        }
        if c.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, Event::WindowFocused(true)))
        }) {
            #[cfg(windows)]
            { self.os_dark = platform::dark(); }
            #[cfg(target_os = "linux")]
            { self.os_dark = c.system_theme().map_or_else(platform::dark, |t| t == eframe::egui::Theme::Dark); }
        }
        for p in c.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|d| d.path.clone())
                .collect::<Vec<_>>()
        }) {
            self.pending.push(p);
            c.request_repaint()
        }
        self.keys(c);
        #[cfg(target_os = "linux")]
        {
            self.theme.opaque = !crate::desktop_glass::begin(c, &self.pref);
        }
        crate::glass::begin(
            c,
            self.hwnd,
            &self.pref,
            self.side,
            self.active.is_some(),
            (self.profile.is_none() || self.optical_active()) && !self.theme.opaque,
            frame.gl().map(|x| x.as_ref()),
        );
        let t = self.theme;
        CentralPanel::default().frame(Frame::NONE).show(c, |ui| {
            if !matches!(self.dialog, Dialog::None) {
                ui.disable();
            }
            let r = ui.max_rect();
            let w = r.width();
            let h = r.height();
            ui.painter().rect_filled(
                r,
                0,
                if t.opaque {
                    t.bg
                } else {
                    alpha(t.bg, if t.dark { 66 } else { 48 })
                },
            );
            let side = if self.side {
                self.pref.sidebar.min((w - 495.).max(180.))
            } else {
                0.
            };
            if self.side {
                self.left(ui, box_at(10., 10., side, h - 20.));
            }
            let left = if self.side { side + 22. } else { 10. };
            let head = if self.side { left } else { 90. };
            self.header(ui, box_at(head, 10., w - head - 11., 54.));
            if self.active.is_some() {
                self.reader(
                    ui,
                    box_at(
                        left,
                        73.,
                        w - left - 11.,
                        h - if self.focus { 84. } else { 135. },
                    ),
                );
            } else {
                self.library(ui, box_at(left, 73., w - left - 11., h - 84.));
            }
            self.resize(ui, r);
            if let Some((s, time)) = &self.message {
                if time.elapsed() < Duration::from_secs(3) {
                    let boxx = box_at(r.center().x - 180., 85., 360., 38.);
                    ui.painter().rect_filled(boxx, 19, t.card);
                    center(ui.painter(), boxx.center(), s, 14., t.fg)
                } else {
                    self.message = None
                }
            }
        });
        #[cfg(target_os = "linux")]
        crate::desktop_glass::end(c, &self.pref);
        self.sheets(c);
        self.cache();
        if self.check_ui && !self.optical_active() {
            self.test_ui(c)
        } else if self.optical_active() {
            #[cfg(windows)]
            self.check_glass(c)
        } else if self.profile.is_some() {
            self.probe(c);
        }
    }
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        crate::glass::shutdown(gl);
        self.persist();
    }
}
impl App {
    pub fn probe(&mut self, c: &Context) {
        let dir = self.profile.as_ref().unwrap().clone();
        if self.snapped == 0
            && self.pending.is_empty()
            && !self.busy
            && self.requested.is_none()
            && self.desired.iter().all(|k| self.tiles.contains_key(k))
            && self.frame > 2
        {
            self.snapped = 1;
            c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        if self.snapped == 0 && self.frame <= 2 {
            c.request_repaint()
        }
        if self.snapped == 1 {
            let captured = c.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(img) = captured {
                let pixels: Vec<u8> = img
                    .pixels
                    .iter()
                    .flat_map(|p| p.to_srgba_unmultiplied())
                    .collect();
                let _ = image::save_buffer(
                    dir.join("window.png"),
                    &pixels,
                    img.width() as _,
                    img.height() as _,
                    image::ColorType::Rgba8,
                );
                self.snapped = 2;
            }
        }
        if self.snapped == 2 {
            self.counters = [
                self.frame,
                self.total_renders,
                self.start.elapsed().as_millis() as _,
            ];
            let _ = std::fs::write(dir.join("ready"), format!("{:?}", self.counters));
            self.snapped = 3;
        }
        if self.snapped == 3 && self.start.elapsed().as_secs() >= 12 {
            let _ = std::fs::write(
                dir.join("idle.txt"),
                format!(
                    "start {:?}, end {} {} {:?}",
                    self.counters,
                    self.frame,
                    self.total_renders,
                    self.start.elapsed()
                ),
            );
            self.snapped = 4;
            c.request_repaint();
        }
        // A delayed idle wake can put the very first wheel frame past the
        // nominal deadline. Wait for the glide to finish before sampling.
        let settled = self
            .active
            .is_none_or(|i| self.tabs[i].offset == self.tabs[i].target);
        if self.snapped >= 5 && settled && self.start.elapsed().as_secs_f32() >= 13.5
            || self.start.elapsed().as_secs() >= 19
        {
            let _ = std::fs::write(
                dir.join("scroll.json"),
                serde_json::to_vec(&self.samples).unwrap(),
            );
            let _ = std::fs::write(
                dir.join("performance.txt"),
                format!(
                    "before {:?} after {} {} at {:?} cached {} bytes",
                    self.counters,
                    self.frame,
                    self.total_renders,
                    self.start.elapsed(),
                    self.tiles.keys().map(|k| k.w * k.h * 4).sum::<usize>()
                ),
            );
            self.allow_exit = true;
            c.send_viewport_cmd(ViewportCommand::Close);
        } else {
            c.request_repaint_after(
                Duration::from_secs(if self.snapped == 3 {
                    12
                } else if self.snapped >= 4 && settled {
                    14
                } else {
                    19
                })
                .saturating_sub(self.start.elapsed()),
            );
        }
    }
}
