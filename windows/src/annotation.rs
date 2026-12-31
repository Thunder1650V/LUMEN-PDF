//! Two transient menus above the existing dock; no document layout changes.
use crate::{app::*, glass, ink, style::*};
use eframe::egui::*;
#[derive(Default)]
pub struct Menus {
    pub open: bool,
    pub family: Option<bool>,
    pub started: f64,
    pub preset_started: f64,
}
impl Menus {
    pub fn close(&mut self) {
        self.open = false;
        self.family = None;
    }
    pub fn back(&mut self) -> bool {
        if self.family.take().is_some() {
            true
        } else if self.open {
            self.close();
            true
        } else {
            false
        }
    }
    pub fn bounds(&self, dock: Rect, view: Rect) -> Vec<Rect> {
        if !self.open {
            return vec![];
        }
        let height = 320f32.min((view.height() - dock.height() - 28.).max(140.));
        let y = if dock.center().y < view.center().y {
            dock.bottom() + 8.
        } else {
            dock.top() - 8. - height
        };
        let x = (dock.center().x - 188.).clamp(view.left() + 8., view.right() - 376.);
        // Equal surfaces reuse the same GPU texture without reallocating it
        // between the two menus on every animation frame.
        let first = box_at(x, y, 180., height);
        let second = box_at(x + 188., y, 180., height);
        if self.family.is_some() {
            vec![first, second]
        } else {
            vec![first]
        }
    }
}
fn rollout(now: f64, start: f64, reduced: bool) -> f32 {
    if reduced {
        return 1.;
    }
    let t = ((now - start) / 0.34).clamp(0., 1.) as f32;
    1. - (1. - t).powi(3)
}
fn caption(p: &Painter, at: Pos2, text: &str, color: C, glass: bool) {
    if glass {
        let outline = if color.r() < 128 {
            C::from_white_alpha(225)
        } else {
            C::from_black_alpha(220)
        };
        // Protect the label alone: the glass face stays clear, while page
        // text cannot run through the menu's own text.
        let galley = p.layout_no_wrap(text.to_owned(), FontId::proportional(13.), color);
        let bounds = Rect::from_min_size(
            at - vec2(3., galley.size().y * 0.5 + 2.),
            galley.size() + vec2(6., 4.),
        );
        p.rect_filled(bounds, 5, outline);
    }
    label(p, at, text, 13., color);
}
fn row(ui: &mut Ui, text: &str, active: bool, t: crate::style::Theme) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(150., 34.), Sense::click());
    if active || response.hovered() {
        ui.painter()
            .rect_filled(r, 12, alpha(t.accent, if active { 60 } else { 30 }));
    }
    if response.has_focus() {
        ui.painter()
            .rect_stroke(r, 12, Stroke::new(2_f32, t.accent), StrokeKind::Inside);
    }
    caption(
        ui.painter(),
        r.left_center() + vec2(10., 0.),
        text,
        t.fg,
        t.glass,
    );
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, active, text));
    response
}
fn tile(
    ui: &mut Ui,
    rect: Rect,
    start: f64,
    t: crate::style::Theme,
    reduced: bool,
    id: &str,
    body: impl FnOnce(&mut Ui),
) {
    let progress = rollout(ui.input(|i| i.time), start, reduced);
    let visible = Rect::from_min_size(rect.min, vec2(rect.width(), rect.height() * progress));
    let mut menu = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(rect.shrink(8.))
            .layout(Layout::top_down(Align::Min)),
    );
    menu.set_clip_rect(visible.intersect(ui.clip_rect()));
    let p = menu.painter();
    if !t.glass || !glass::paint(p, rect, 22., t.dark, glass::Source::Pill) {
        p.rect_filled(rect, 22, t.card);
    }
    // Hit targets remain at their final position and cannot fire while unrolling.
    if !ui.is_enabled() || progress < 0.98 {
        menu.disable();
    }
    ScrollArea::vertical()
        .id_salt(id)
        .max_height(rect.height() - 16.)
        .show(&mut menu, body);
    if progress < 1. {
        let p = ui.painter().with_clip_rect(visible);
        for i in 0..7 {
            p.hline(
                rect.left() + 10. ..=rect.right() - 10.,
                visible.bottom() - i as f32,
                Stroke::new(
                    1_f32,
                    C::from_white_alpha(((7 - i) as f32 * 9. * (1. - progress)) as u8),
                ),
            );
        }
        ui.ctx().request_repaint();
    }
}
impl App {
    pub fn annotation_menus(&mut self, ui: &mut Ui, dock: Rect, view: Rect) {
        let bounds = self.annotation.bounds(dock, view);
        if bounds.is_empty() {
            return;
        }
        let mut t = self.theme;
        if t.glass {
            t.dark = self.pref.mode == 1;
            t.fg = if t.dark { C::WHITE } else { rgb(0x17191f) };
        }
        let reduced = self.pref.reduced || self.pref.reduced_graphics();
        let now = ui.input(|i| i.time);
        let mut action = None;
        tile(
            ui,
            bounds[0],
            self.annotation.started,
            t,
            reduced,
            "annotate-tile",
            |ui| {
                ui.set_min_width(150.);
                for (index, name) in [
                    "Pen  ›",
                    "Brush  ›",
                    "Highlight",
                    "Free highlight",
                    "Eraser",
                ]
                .iter()
                .enumerate()
                {
                    if row(
                        ui,
                        name,
                        match index {
                            0 => self.tool == 3 && self.pref.nib < 4,
                            1 => self.tool == 3 && self.pref.nib >= 4,
                            2 => self.tool == 2,
                            3 => self.tool == 9,
                            _ => self.tool == 15,
                        },
                        t,
                    )
                    .clicked()
                    {
                        action = Some(index);
                    }
                }
                ui.add_space(4.);
                let (r, _) = ui.allocate_exact_size(vec2(150., 20.), Sense::hover());
                caption(ui.painter(), r.left_center(), "Stroke size", t.fg, t.glass);
                ui.add(Slider::new(&mut self.width, 0.5..=24.).suffix(" pt"));
                if row(ui, "Colour…", false, t).clicked() {
                    action = Some(5);
                }
            },
        );
        if let Some(action) = action {
            match action {
                0 | 1 => {
                    self.annotation.family = Some(action == 1);
                    self.annotation.preset_started = now;
                }
                2 => self.select_tool(2),
                3 => self.select_tool(9),
                4 => self.select_tool(15),
                _ => self.show(Dialog::Color, ""),
            }
        }
        if bounds.len() > 1 {
            if let Some(brush) = self.annotation.family {
                let mut chosen = None;
                let mut back = false;
                tile(
                    ui,
                    bounds[1],
                    self.annotation.preset_started,
                    t,
                    reduced,
                    "preset-tile",
                    |ui| {
                        ui.set_min_width(156.);
                        if row(ui, if brush { "‹ Brushes" } else { "‹ Pens" }, false, t).clicked()
                        {
                            back = true;
                        }
                        for n in if brush { 4..8 } else { 0..4 } {
                            let (r, response) =
                                ui.allocate_exact_size(vec2(156., 59.), Sense::click());
                            if response.hovered() || self.pref.nib == n {
                                ui.painter().rect_filled(r, 12, alpha(t.accent, 35));
                            }
                            if response.has_focus() {
                                ui.painter().rect_stroke(
                                    r,
                                    12,
                                    Stroke::new(2_f32, t.accent),
                                    StrokeKind::Inside,
                                );
                            }
                            caption(
                                ui.painter(),
                                r.left_top() + vec2(8., 15.),
                                ink::NAMES[n],
                                t.fg,
                                t.glass,
                            );
                            let points: Vec<_> = (0..24)
                                .map(|i| {
                                    r.left_top()
                                        + vec2(
                                            10. + i as f32 * 5.8,
                                            42. + (i as f32 * 0.25).sin() * 4.,
                                        )
                                })
                                .collect();
                            ink::paint(ui.painter(), &points, 3., n, t.fg);
                            response.widget_info(|| {
                                WidgetInfo::selected(
                                    WidgetType::SelectableLabel,
                                    true,
                                    self.pref.nib == n,
                                    ink::NAMES[n],
                                )
                            });
                            if response.clicked() {
                                chosen = Some(n);
                            }
                        }
                    },
                );
                if back {
                    self.annotation.family = None;
                }
                if let Some(n) = chosen {
                    self.pref.nib = n;
                    self.select_tool(3);
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn menus_fit_top_bottom_and_compact_readers() {
        for width in [510., 680., 1200.] {
            for top in [true, false] {
                let view = box_at(245., 80., width, 440.);
                let dock = box_at(
                    view.center().x - 245.,
                    if top { 96. } else { 490. },
                    490.,
                    56.,
                );
                let m = Menus {
                    open: true,
                    family: Some(true),
                    ..Default::default()
                };
                let b = m.bounds(dock, view);
                assert!(b
                    .iter()
                    .all(|r| view.contains_rect(*r) && !r.intersects(dock)));
                assert!(!b[0].intersects(b[1]));
            }
        }
        let mut m = Menus {
            open: true,
            family: Some(false),
            ..Default::default()
        };
        assert!(m.back() && m.open && m.family.is_none());
        assert!(m.back() && !m.open);
        assert!(!m.back());
    }
}
