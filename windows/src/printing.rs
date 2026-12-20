//! Shared range parser, preview model and print choices.
use crate::{
    app::{name, App},
    style::{alpha, center, C},
    worker::Job,
};
use eframe::egui::*;
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    Arc,
};

// Distinct from reading modes 0..=3, including in the texture cache.
pub const PRINT: u8 = 4;
pub fn render_flags(mode: u8) -> i32 {
    const ANNOT: i32 = 1;
    const GRAY: i32 = 8;
    const RGB: i32 = 16;
    const PRINTING: i32 = 0x800;
    if mode < PRINT {
        return RGB | ANNOT | if mode == 3 { GRAY } else { 0 };
    }
    RGB | PRINTING | if mode & 1 != 0 { GRAY } else { 0 } | if mode & 2 == 0 { ANNOT } else { 0 }
}

#[derive(Default)]
pub struct Progress {
    pub page: AtomicUsize,
    stopped: AtomicBool,
    total: usize,
}
impl Progress {
    pub fn cancel(&self) {
        self.stopped.store(true, Relaxed)
    }
    pub fn stopped(&self) -> bool {
        self.stopped.load(Relaxed)
    }
}
pub struct Request {
    pub pages: Vec<usize>,
    pub device: Option<crate::printer::Device>,
    pub copies: usize,
    pub mode: u8,
    pub progress: Arc<Progress>,
}
impl Request {
    pub fn new(pages: Vec<usize>, mode: u8) -> Self {
        Self::collated(pages, mode, 1)
    }
    pub fn collated(pages: Vec<usize>, mode: u8, copies: usize) -> Self {
        let copies = copies.clamp(1, 99);
        Self {
            progress: Arc::new(Progress {
                total: pages.len() * copies,
                ..Default::default()
            }),
            pages,
            device: None,
            copies,
            mode,
        }
    }
}
#[derive(Default)]
pub struct Form {
    doc: u64,
    pub setup: crate::printer::Setup,
    current: usize,
    pub mode: usize,
    pub text: String,
    pub index: usize,
    pub parity: usize,
    pub reverse: bool,
    pub gray: bool,
    pub hide_marks: bool,
    pub progress: Option<Arc<Progress>>,
    pub error: Option<String>,
}
impl Form {
    pub fn open(doc: u64, current: usize) -> Self {
        Self {
            doc,
            current,
            ..Default::default()
        }
    }
    pub fn pages(&self, n: usize) -> Result<Vec<usize>, String> {
        let mut pages = selection(self.mode, &self.text, self.current, n).ok_or_else(|| {
            if self.text.trim().is_empty() {
                format!("Enter pages from 1 to {n}.")
            } else {
                format!("Use numbers from 1 to {n} and ascending ranges.")
            }
        })?;
        // Filter by original PDF page number, not position in the selection.
        pages.retain(|p| self.parity == 0 || 1 + p % 2 == self.parity);
        if pages.is_empty() {
            return Err("No matching pages. Try All.".into());
        }
        if self.reverse {
            pages.reverse()
        }
        Ok(pages)
    }
    pub fn render_mode(&self) -> u8 {
        PRINT | self.gray as u8 | ((self.hide_marks as u8) << 1)
    }
}

// Merge before expanding. Overlaps and duplicates cannot reject an otherwise
// valid selection or make the page list larger than the document.
pub fn range(text: &str, n: usize) -> Option<Vec<usize>> {
    let number = |s: &str| {
        let s = s.trim();
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse::<usize>().ok().filter(|&p| p > 0 && p <= n)
    };
    let mut spans = Vec::new();
    for token in text.split(',') {
        let mut parts = token.split(['-', '–', '—', '‑']);
        let start = number(parts.next()?)?;
        let end = match parts.next() {
            Some(raw) => number(raw)?,
            None => start,
        };
        if end < start || parts.next().is_some() {
            return None;
        }
        spans.push((start - 1, end));
    }
    spans.sort_unstable();
    let mut pages = vec![];
    let mut emitted = 0;
    for (a, b) in spans {
        pages.extend(a.max(emitted)..b);
        emitted = emitted.max(b);
    }
    Some(pages)
}
pub fn selection(mode: usize, text: &str, current: usize, n: usize) -> Option<Vec<usize>> {
    match mode {
        0 if n > 0 => Some((0..n).collect()),
        1 if current < n => Some(vec![current]),
        2 => range(text, n),
        _ => None,
    }
}

fn contrast(accent: C) -> C {
    let v = Rgba::from(accent);
    if 0.2126 * v.r() + 0.7152 * v.g() + 0.0722 * v.b() > 0.179 {
        C::BLACK
    } else {
        C::WHITE
    }
}
fn choice<T: PartialEq>(ui: &mut Ui, value: &mut T, option: T, label: impl Into<String>) {
    let mut title = RichText::new(label.into());
    if *value == option {
        title = title.color(contrast(ui.visuals().selection.bg_fill));
    }
    ui.selectable_value(value, option, title);
}
impl App {
    pub fn print_sheet(&mut self, ui: &mut Ui, cancel: &mut bool) {
        let Some(i) = self.active else {
            *cancel = true;
            return;
        };
        let t = self.theme;
        let tab = &self.tabs[i];
        if tab.id != self.print.doc || !tab.meta.print {
            *cancel = true;
            return;
        }
        let n = tab.meta.sizes.len();
        let f = &mut self.print;
        let running = f.progress.is_some();
        let compact = ui.ctx().screen_rect().height() < 630.;
        ui.spacing_mut().item_spacing = vec2(7., if compact { 4. } else { 7. });
        ui.spacing_mut().interact_size.y = if compact { 24. } else { 28. };
        ui.add(Label::new(RichText::new(name(&tab.path)).color(t.muted)).truncate());
        f.setup.ui(ui, self.hwnd, running);
        ui.add_space(4.);
        let mut selected = Err(String::new());

        let mut preview = Rect::NOTHING;
        let mut nav = Rect::NOTHING;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(249.);
                let height = if compact { 242. } else { 284. };
                preview = ui.allocate_exact_size(vec2(249., height), Sense::hover()).0;
                nav = ui.allocate_exact_size(vec2(249., 30.), Sense::hover()).0;
            });
            ui.add_space(10.);
            ui.vertical(|ui| {
                ui.set_width(291.);
                if running {
                    ui.disable();
                }
                let prior = (f.mode, f.parity, f.reverse, f.gray, f.hide_marks);
                ui.strong("Pages");
                ui.horizontal(|ui| {
                    choice(ui, &mut f.mode, 0, "All");
                    choice(ui, &mut f.mode, 1, format!("Current ({})", f.current + 1));
                    choice(ui, &mut f.mode, 2, "Custom");
                });
                let txt = ui.add(
                    TextEdit::singleline(&mut f.text)
                        .hint_text("Pages, e.g. 1, 3–5")
                        .desired_width(261.)
                        .char_limit(16384)
                        .margin(vec2(10., 7.)),
                );
                if f.mode == 2 && prior.0 != 2 {
                    txt.request_focus()
                }
                if txt.gained_focus() || txt.changed() {
                    f.mode = 2
                }

                ui.add_space(3.);
                ui.strong("Filter by page number");
                ui.horizontal(|ui| {
                    choice(ui, &mut f.parity, 0, "All");
                    choice(ui, &mut f.parity, 1, "Odd");
                    choice(ui, &mut f.parity, 2, "Even");
                });
                ui.checkbox(&mut f.reverse, "Reverse order");
                ui.separator();
                ui.strong("Output");
                ui.horizontal(|ui| {
                    choice(ui, &mut f.gray, false, "Colour");
                    choice(ui, &mut f.gray, true, "Grayscale");
                });
                let mut annotations = !f.hide_marks;
                ui.checkbox(&mut annotations, "Include annotations");
                f.hide_marks = !annotations;
                if txt.changed() || prior.0 != f.mode || prior.1 != f.parity || prior.2 != f.reverse
                {
                    f.index = 0
                }
                if txt.changed() || prior != (f.mode, f.parity, f.reverse, f.gray, f.hide_marks) {
                    f.error = None;
                }
                selected = f.pages(n);
            });
        });
        let painter = ui.painter().clone();
        painter.rect_filled(preview, 16, alpha(t.fg, 18));
        let mut ok = false;
        let mut status = String::new();
        let mut preview_key = None;
        if let Ok(pages) = &selected {
            let len = pages.len();
            f.index = f.index.min(len - 1);
            let buttons =
                |offset| Rect::from_center_size(nav.center() + vec2(offset, 0.), vec2(34., 28.));
            let arrows = ui.input(|i| {
                (
                    i.key_pressed(Key::ArrowLeft),
                    i.key_pressed(Key::ArrowRight),
                )
            });
            let can_nav = !ui.ctx().wants_keyboard_input() && !running;
            if !running {
                if f.index > 0
                    && (t.btn(ui, buttons(-97.), "Previous", "Previous preview", false)
                        || can_nav && arrows.0)
                {
                    f.index -= 1
                }
                if f.index + 1 < len
                    && (t.btn(ui, buttons(97.), "Next", "Next preview", false)
                        || can_nav && arrows.1)
                {
                    f.index += 1
                }
            }
            let page = pages[f.index];
            center(
                &painter,
                nav.center(),
                &format!("Page {} of {n}", page + 1),
                13.5,
                t.fg,
            );
            let size = tab.meta.sizes[page];
            let avail = preview.size() - vec2(24., 24.);
            let sheet = f.setup.device.as_ref().map_or(size, |d| d.sheet);
            let paper = sheet * (avail.x / sheet.x).min(avail.y / sheet.y);
            let rect = Rect::from_center_size(preview.center(), paper);
            painter.rect_filled(
                rect.translate(vec2(0., 2.)).expand(1.),
                2,
                C::from_black_alpha(36),
            );
            painter.rect_filled(rect, 1, C::WHITE);
            let rect = f
                .setup
                .device
                .as_ref()
                .map_or(rect, |d| d.preview(size, rect));
            let k = crate::reader::key(
                tab,
                page,
                rect.size(),
                ui.ctx().pixels_per_point() * if self.pref.eco() { 1. } else { 1.6 },
                f.render_mode(),
                false,
            );
            if self.failed.contains(&k) {
                status = "Preview unavailable for this page.".into();
            } else {
                preview_key = Some((k, rect));
                status = if let Some(device) = &f.setup.device {
                    let total = len * f.setup.copies;
                    let mm = device.sheet * (25.4 / 72.);
                    let caption = if f.setup.copies > 1 {
                        format!("{len} × {} = {total} pages", f.setup.copies)
                    } else {
                        format!("{len} {}", if len == 1 { "page" } else { "pages" })
                    };
                    format!("{caption} · {:.0} × {:.0} mm · Fit", mm.x, mm.y)
                } else {
                    format!(
                        "{len} {} · Fit to printable area",
                        if len == 1 { "page" } else { "pages" }
                    )
                };
                ok = true;
            }
        } else if let Err(msg) = &selected {
            center(
                &painter,
                preview.center(),
                "No pages selected",
                14.,
                t.muted,
            );
            status = msg.clone();
        }
        if let Some((k, r)) = preview_key {
            if let Some(tex) = self.texture(k) {
                painter.image(
                    tex,
                    r,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    C::WHITE,
                );
            } else {
                ok = false;
                center(&painter, r.center(), "Loading…", 13., C::GRAY);
            }
        }
        let f = &mut self.print;
        ui.separator();
        if let Some(progress) = &f.progress {
            let count = progress.page.load(Relaxed);
            ui.horizontal(|ui| {
                let text = if progress.stopped() {
                    "Cancelling…".to_owned()
                } else if count == 0 {
                    "Preparing print job…".to_owned()
                } else if count > progress.total {
                    "Finishing…".to_owned()
                } else {
                    format!("Printing page {count} of {}", progress.total)
                };
                ui.add(
                    ProgressBar::new(count.saturating_sub(1) as f32 / progress.total as f32)
                        .desired_width(415.)
                        .text(text),
                );
                if ui
                    .add_enabled(
                        !progress.stopped() && count <= progress.total,
                        Button::new("Cancel job"),
                    )
                    .clicked()
                {
                    progress.cancel()
                }
            });
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(110));
            return;
        }
        if let Some(msg) = &f.error {
            ui.label(msg);
        }
        let mut send = false;
        let direct = f.setup.device.is_some();
        ui.horizontal(|ui| {
            ui.add_sized(
                [320., 32.],
                Label::new(RichText::new(status).color(if ok { t.muted } else { t.fg })).wrap(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                send = ui
                    .add_enabled(
                        ok && !self.busy && !f.setup.loading(),
                        Button::new(
                            RichText::new(if direct { "Print" } else { "Choose printer…" })
                                .color(contrast(t.accent)),
                        )
                        .fill(t.accent)
                        .min_size(vec2(141., 34.)),
                    )
                    .clicked();
                if ui.button("Cancel").clicked() {
                    *cancel = true
                }
            });
        });
        if ok && send && !*cancel && !self.busy && !f.setup.loading() {
            if let Ok(pages) = selected {
                let copies = if direct { f.setup.copies } else { 1 };
                let mut request = Request::collated(pages, f.render_mode(), copies);
                request.device = f.setup.device.clone();
                f.progress = Some(request.progress.clone());
                f.error = None;
                self.job(Job::Print(self.hwnd, request));
            }
        }
    }
}
