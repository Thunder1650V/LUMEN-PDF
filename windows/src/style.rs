use crate::icons::icon;
use eframe::egui::*;
pub type C = Color32;
pub fn alpha(c: C, a: u8) -> C {
    C::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}
pub fn rgb(hex: u32) -> C {
    C::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
pub fn box_at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(0.), h.max(0.)))
}
pub fn center(p: &Painter, at: Pos2, text: &str, size: f32, c: C) {
    p.text(
        at,
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(size),
        c,
    );
}
pub fn label(p: &Painter, at: Pos2, text: &str, size: f32, c: C) {
    p.text(at, Align2::LEFT_CENTER, text, FontId::proportional(size), c);
}
pub fn fit_label(p: &Painter, at: Pos2, text: &str, size: f32, c: C, w: f32) {
    if w <= 0. {
        return;
    }
    let mut job =
        epaint::text::LayoutJob::simple_singleline(text.to_owned(), FontId::proportional(size), c);
    job.wrap.max_rows = 1;
    job.wrap.max_width = w;
    job.wrap.break_anywhere = true;
    let g = p.layout_job(job);
    p.galley(at - vec2(0., g.size().y / 2.), g, c)
}
#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub fg: C,
    pub muted: C,
    pub card: C,
    pub bg: C,
    pub page: C,
    pub accent: C,
    pub tint: u8,
    pub opaque: bool,
    pub glass: bool,
}
impl Theme {
    pub fn new(dark: bool, accent: [u8; 3], tint: u8, mode: usize, live: bool) -> Self {
        let c = |a, b| rgb(if dark { b } else { a });
        Self {
            dark,
            fg: c(0x17191f, 0xf6f7fe),
            muted: c(0x444956, 0xc2c8d6),
            card: c(0xffffff, 0x27282d),
            bg: c(0xf3f4f8, 0x18191d),
            page: c(0xe7e8ed, 0x1b1c20),
            accent: C::from_rgb(accent[0], accent[1], accent[2]),
            tint,
            opaque: !live || mode == 3,
            glass: mode == 0,
        }
    }
    pub fn pane(&self, p: &Painter, r: Rect, rad: u8) {
        #[cfg(target_os = "linux")]
        if self.glass && !self.opaque {
            crate::desktop_glass::pane(r, rad);
        }
        let col = if self.dark { rgb(0x21232c) } else { C::WHITE };
        let o = if self.opaque {
            255
        } else if self.glass {
            // No live sample available. Avoid stacking full tint on DWM blur.
            self.tint.saturating_sub(66)
        } else {
            self.tint
        };
        if self.glass {
            for i in (1..=5u8).rev() {
                p.rect_stroke(
                    r.translate(vec2(0., 1.)).expand(i as _),
                    rad + i,
                    Stroke::new(1_f32, C::from_black_alpha(3 * (6 - i))),
                    StrokeKind::Inside,
                );
            }
        }
        if self.glass
            && crate::glass::paint(p, r, rad as f32, self.dark, crate::glass::Source::Desktop)
        {
            return;
        }
        p.rect_filled(r, rad, alpha(col, o));
        if self.glass {
            p.rect_stroke(
                r,
                rad,
                Stroke::new(1_f32, C::from_white_alpha(if self.dark { 65 } else { 165 })),
                StrokeKind::Inside,
            );
            p.rect_stroke(
                r.expand(0.6),
                rad,
                Stroke::new(0.65_f32, C::from_black_alpha(26)),
                StrokeKind::Outside,
            );
            for i in 1..4u8 {
                p.rect_stroke(
                    r.shrink(i as _),
                    rad.saturating_sub(i),
                    Stroke::new(1_f32, C::from_white_alpha(18 / i)),
                    StrokeKind::Inside,
                );
            }
        }
    }
    pub fn hit(&self, ui: &mut Ui, r: Rect, id: &str, active: bool) -> Response {
        let a = ui
            .interact(
                r,
                ui.id()
                    .with((id, r.min.x.round() as i32, r.min.y.round() as i32)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        let f = ui.ctx().animate_bool(a.id.with("hover"), a.hovered());
        if active {
            ui.painter().rect_filled(r, 20, self.accent);
        } else if f > 0. {
            ui.painter().rect_filled(
                r,
                20,
                alpha(
                    self.fg,
                    (f * if a.is_pointer_button_down_on() {
                        38.
                    } else {
                        21.
                    }) as _,
                ),
            );
        }
        if a.has_focus() {
            ui.painter()
                .rect_stroke(r, 19, Stroke::new(2_f32, self.accent), StrokeKind::Outside);
        }
        a
    }
    pub fn btn(&self, ui: &mut Ui, r: Rect, name: &str, tip: &str, active: bool) -> bool {
        let a = self.hit(ui, r, tip, active);
        let s = 19.
            - 3. * ui
                .ctx()
                .animate_bool(a.id.with("press"), a.is_pointer_button_down_on());
        icon(
            ui.painter(),
            r.center(),
            name,
            s,
            if active { C::WHITE } else { self.fg },
        );
        a.on_hover_text(tip).clicked()
    }
    pub fn pill(&self, ui: &mut Ui, r: Rect, text: &str, active: bool) -> bool {
        let a = self.hit(ui, r, text, active);
        center(
            ui.painter(),
            r.center(),
            text,
            13.,
            if active { C::WHITE } else { self.fg },
        );
        a.clicked()
    }
    pub fn row(&self, ui: &mut Ui, r: Rect, name: &str, text: &str, active: bool) -> bool {
        let a = self.hit(ui, r, text, active);
        icon(
            ui.painter(),
            r.left_center() + vec2(21., 0.),
            name,
            18.,
            if active {
                C::WHITE
            } else if self.dark {
                rgb(0x74b6ff)
            } else {
                self.accent
            },
        );
        label(
            ui.painter(),
            r.left_center() + vec2(42., 0.),
            text,
            14.,
            if active { C::WHITE } else { self.fg },
        );
        a.clicked()
    }
}
pub fn landscape(p: &Painter, r: Rect, night: bool) {
    let point = |x: f32, y: f32| r.min + vec2(x * r.width() / 1000., y * r.height() / 240.);
    let col = |day, n| rgb(if night { n } else { day });
    let mut mesh = Mesh::default();
    for (y, c) in [
        (0., col(0x83b4f4, 0x152348)),
        (100., col(0xf2cce1, 0x735c99)),
        (188., col(0xffd5b6, 0xdc8788)),
        (240., col(0x88acd3, 0x334677)),
    ] {
        mesh.colored_vertex(point(0., y), c);
        mesh.colored_vertex(point(1000., y), c);
    }
    for i in [0, 2, 4] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 3, i + 2)
    }
    p.add(mesh);
    for i in (1..=15).rev() {
        p.circle_filled(
            point(627., 126.),
            r.height() * (0.18 + i as f32 * 0.034),
            C::from_rgba_unmultiplied(255, 204, 96, 11),
        );
    }
    p.circle_filled(point(627., 126.), r.height() * 0.196, rgb(0xffffe4));
    let ridge = |pts: &[(f32, f32)], c: C| {
        let mut m = Mesh::default();
        for (j, &(x, y)) in pts.iter().enumerate() {
            m.colored_vertex(point(x, y), c);
            m.colored_vertex(point(x, 188.), c);
            if j > 0 {
                let k = j as u32 * 2;
                m.add_triangle(k - 2, k - 1, k);
                m.add_triangle(k - 1, k, k + 1)
            }
        }
        p.add(m);
    };
    ridge(
        &[
            (0., 120.),
            (113., 53.),
            (183., 109.),
            (236., 83.),
            (342., 138.),
            (416., 85.),
            (508., 141.),
            (550., 118.),
            (608., 157.),
            (743., 56.),
            (789., 90.),
            (867., 44.),
            (1000., 132.),
        ],
        col(0xc7a6c7, 0x935d80),
    );
    ridge(
        &[
            (0., 68.),
            (122., 147.),
            (221., 104.),
            (300., 133.),
            (343., 117.),
            (492., 166.),
            (551., 146.),
            (606., 162.),
            (695., 111.),
            (750., 140.),
            (866., 83.),
            (1000., 151.),
        ],
        col(0x929cc6, 0x754d87),
    );
    ridge(
        &[
            (0., 130.),
            (55., 94.),
            (177., 162.),
            (246., 142.),
            (335., 165.),
            (411., 134.),
            (517., 171.),
            (613., 155.),
            (721., 176.),
            (822., 136.),
            (851., 143.),
            (1000., 63.),
        ],
        col(0x5979aa, 0x4c4576),
    );
    ridge(
        &[
            (0., 127.),
            (129., 170.),
            (182., 159.),
            (265., 183.),
            (342., 170.),
            (396., 183.),
            (507., 173.),
            (614., 186.),
            (711., 179.),
            (778., 164.),
            (857., 171.),
            (948., 127.),
            (1000., 142.),
        ],
        col(0x334f77, 0x232f52),
    );
    for j in 0..7 {
        let i = j as f32;
        let q = point(627. + (i * 4.).sin() * 20., 191. + i * 6.);
        let dx = vec2(40. - i * 4., 0.);
        p.line_segment(
            [q - dx, q + dx],
            Stroke::new(1.3_f32, C::from_white_alpha(165 - 17 * j)),
        );
    }
}
