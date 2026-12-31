use crate::{app::*, icons::icon, pdf::Edit, style::*, worker::*};
use eframe::egui::*;

// A critically settling, frame-rate independent wheel filter. Never integrate
// elapsed idle time, and stop scheduling frames once the error is subpixel.
pub fn glide(now: Vec2, target: Vec2, dt: f32) -> Vec2 {
    if (target - now).length_sq() < 0.09 {
        return target;
    }
    now + (target - now) * (1. - (-dt.clamp(0.001, 0.032) * 23.).exp())
}
fn wheel(t: &mut Tab, delta: Vec2, animated: bool) {
    if delta.y * (t.target.y - t.offset.y) < 0. {
        t.target.y = t.offset.y
    }
    if delta.x * (t.target.x - t.offset.x) < 0. {
        t.target.x = t.offset.x
    }
    t.target += delta;
    if !animated {
        t.offset = t.target
    }
}
pub(crate) fn key(tab: &Tab, page: usize, sz: Vec2, dpi: f32, mode: u8, thumb: bool) -> Tile {
    let scale = dpi
        .min((if thumb { 170. } else { 4096. }) / sz.max_elem())
        .min((10_000_000. / (sz.x * sz.y)).sqrt());
    let res = sz * scale;
    Tile {
        id: tab.id,
        revision: tab.rev,
        page,
        w: res.x.round().max(1.) as _,
        h: res.y.round().max(1.) as _,
        mode,
        thumb,
        region: None,
    }
}
impl App {
    pub(crate) fn texture(&mut self, k: Tile) -> Option<TextureId> {
        self.desired.push(k);
        if let Some(v) = self.tiles.get_mut(&k) {
            v.last = self.frame;
            return Some(v.tex.id());
        }
        self.tiles
            .iter()
            .filter(|(x, _)| {
                x.region.is_none()
                    && x.page == k.page
                    && x.id == k.id
                    && x.revision == k.revision
                    && x.mode == k.mode
            })
            .max_by_key(|(x, _)| x.w)
            .map(|(_, v)| v.tex.id())
    }
    // Keep the grid fixed in document coordinates so panning reuses previous
    // tiles. A small full-page preview covers missing tiles while moving.
    fn draw_regions(&mut self, p: &Painter, dest: Rect, viewport: Rect, page: Tile, dpi: f32) {
        let (block, pixel_budget) = if self.pref.eco() {
            (320usize, 1_050_000.)
        } else {
            (512usize, 2_400_000.)
        };
        let scale = dpi
            .min(16384. / dest.size().max_elem())
            .min((pixel_budget / viewport.area()).sqrt());
        let full = (dest.size() * scale).round().max(Vec2::splat(1.));
        let (fw, fh) = (full.x as usize, full.y as usize);
        let visible = dest.intersect(viewport);
        let start = (visible.min - dest.min) / dest.size() * full;
        let end = (visible.max - dest.min) / dest.size() * full;
        let at = |x: usize, y: usize| {
            let q = dest.min + vec2(x as f32, y as f32) / full * dest.size();
            (q * dpi).round() / dpi
        };
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        let first = self.desired.len();
        let mut ready = Vec::with_capacity(12);
        let mut missing = false;
        for y in (start.y as usize / block * block..(end.y.ceil() as usize).min(fh)).step_by(block)
        {
            for x in
                (start.x as usize / block * block..(end.x.ceil() as usize).min(fw)).step_by(block)
            {
                let w = block.min(fw - x);
                let h = block.min(fh - y);
                let tile = Tile {
                    w,
                    h,
                    region: Some([x, y, fw, fh]),
                    ..page
                };
                if let Some(v) = self.tiles.get_mut(&tile) {
                    v.last = self.frame;
                    ready.push((v.tex.id(), Rect::from_min_max(at(x, y), at(x + w, y + h))));
                } else {
                    missing = true;
                }
                self.desired.push(tile);
            }
        }
        if missing {
            let size =
                dest.size() * (if self.pref.eco() { 320. } else { 480. } / dest.size().max_elem());
            let preview = Tile {
                w: size.x.round().max(1.) as _,
                h: size.y.round().max(1.) as _,
                ..page
            };
            if let Some(tex) = self.texture(preview) {
                p.image(tex, dest, uv, C::WHITE);
            }
            // Resolve the preview before filling the viewport at reading quality.
            let last = self.desired.len() - 1;
            self.desired[first..=last].rotate_right(1);
        }
        for (id, rect) in ready {
            p.image(id, rect, uv, C::WHITE);
        }
    }
    pub fn cache(&mut self) {
        // Permit only one in-flight render. Recompute priorities from the visible
        // pages each frame, dropping obsolete resize and scroll requests.
        if self.requested.is_none() && self.print.progress.is_none() && !crate::glass::tracking()
        {
            if self.resized.elapsed().as_millis() < 85
                && self.desired.iter().any(|k| {
                    !k.thumb
                        && !self.tiles.contains_key(k)
                        && self.tiles.keys().any(|v| {
                            !v.thumb && v.id == k.id && v.page == k.page && v.revision == k.revision
                        })
                })
            {
                self.ctx.request_repaint_after(
                    std::time::Duration::from_millis(86).saturating_sub(self.resized.elapsed()),
                );
                return;
            }
            if let Some(&k) = self
                .desired
                .iter()
                .filter(|k| !self.tiles.contains_key(k) && !self.failed.contains(k))
                .min_by_key(|k| k.thumb)
            {
                self.worker.send(k.id, Job::Render(k));
                self.requested = Some(k)
            }
        }
        let mut used: usize = self.tiles.keys().map(|k| k.w * k.h * 4).sum();
        let (mib, count) = if self.pref.eco() {
            (6, 24)
        } else if self.pref.reduced_graphics() {
            (12, 24)
        } else {
            (48, 48)
        };
        while used > mib * 1024 * 1024 || self.tiles.len() > count {
            let Some((&k, _)) = self
                .tiles
                .iter()
                .filter(|(_, v)| v.last != self.frame)
                .min_by_key(|(_, v)| v.last)
            else {
                break;
            };
            used -= k.w * k.h * 4;
            self.tiles.remove(&k);
        }
    }
    pub fn side_content(&mut self, ui: &mut Ui, r: Rect) {
        let Some(i) = self.active else { return };
        let t = self.theme;
        let id = self.tabs[i].id;
        let panel = self.panel;
        let mut go = None;
        let mut mark_box = None;
        ui.scope_builder(UiBuilder::new().max_rect(r).id_salt((id, panel)), |ui| {
            if panel == 3 {
                let response = ui.add_sized(
                    [r.width(), 32.],
                    TextEdit::singleline(&mut self.tabs[i].search).hint_text("Search this PDF"),
                );
                if self.search_focus {
                    response.request_focus();
                    self.search_focus = false;
                }
                if response.changed() {
                    self.seq = self.worker.generation();
                    let a = &mut self.tabs[i];
                    a.results.clear();
                    if !a.search.is_empty() {
                        self.worker.send(id, Job::Find(a.search.clone(), self.seq))
                    }
                }
                ui.weak(format!("{} matching pages", self.tabs[i].results.len()));
            }
            let tab = &self.tabs[i];
            let mut scroll = ScrollArea::vertical()
                .id_salt("side")
                .auto_shrink([false, false]);
            if panel == 0 && self.thumb_jump {
                scroll = scroll.vertical_scroll_offset((tab.page as f32 * 199. - 35.).max(0.));
                self.thumb_jump = false
            }
            if panel == 0 {
                let count = tab.meta.sizes.len();
                scroll.show_rows(ui, 192., count, |ui, range| {
                    for j in range {
                        let (b, a) = ui.allocate_exact_size(
                            vec2(ui.available_width(), 192.),
                            Sense::click_and_drag(),
                        );
                        let size = self.tabs[i].meta.sizes[j];
                        let dim = size * (133. / size.x).min(151. / size.y);
                        let dest = Rect::from_center_size(b.center() - vec2(0., 10.), dim);
                        let dpi = if self.pref.eco() {
                            0.75
                        } else if self.pref.reduced_graphics() {
                            1.
                        } else {
                            1.25
                        };
                        let k = key(&self.tabs[i], j, dim, dpi, self.pref.mode, true);
                        let selected = j == self.tabs[i].page;
                        let p = ui.painter();
                        if a.hovered() {
                            p.rect_filled(b, 15, alpha(t.fg, 14));
                        }
                        p.rect_filled(dest, 2, C::WHITE);
                        if let Some(tex) = self.texture(k) {
                            p.image(
                                tex,
                                dest,
                                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                C::WHITE,
                            );
                        }
                        if selected {
                            p.rect_stroke(
                                dest.expand(4.),
                                6,
                                Stroke::new(2.5_f32, t.accent),
                                StrokeKind::Outside,
                            );
                        }
                        center(
                            p,
                            b.center_bottom() - vec2(0., 10.),
                            &(j + 1).to_string(),
                            13.,
                            if selected && !t.dark { t.accent } else { t.fg },
                        );
                        if a.clicked() {
                            go = Some(j)
                        }
                        if a.drag_started() {
                            self.dragged = Some(j)
                        }
                        if a.contains_pointer() && ui.input(|i| i.pointer.any_released()) {
                            if let Some(old) = self.dragged.take() {
                                if old != j {
                                    self.edit(Edit::Move(vec![old], j));
                                    go = Some(j)
                                }
                            }
                        }
                    }
                });
                if ui.input(|i| i.pointer.any_released()) {
                    self.dragged = None
                }
            } else {
                scroll.show(ui, |ui| {
                    if panel == 1 {
                        if ui.button("Bookmark this page").clicked() {
                            self.action("Bookmark page")
                        }
                        let tab = &self.tabs[i];
                        for &j in self.pref.marks.get(&tab.path).into_iter().flatten() {
                            if ui.button(format!("★  Page {}", j + 1)).clicked() {
                                go = Some(j)
                            }
                        }
                        ui.separator();
                        if tab.meta.outline.is_empty() {
                            ui.weak("No embedded outline");
                        }
                        for (s, j) in &tab.meta.outline {
                            if ui.add(Button::new(s).frame(false).wrap()).clicked() {
                                go = Some(*j)
                            }
                        }
                    } else if panel == 2 {
                        if ui.button("Export notes…").clicked() {
                            self.action("Export notes")
                        }
                        if self.tabs[i].notes.is_empty() {
                            ui.weak("Highlights and notes appear here.");
                        }
                        let mut change = None;
                        for m in &self.tabs[i].notes {
                            ui.separator();
                            ui.weak(format!(
                                "Page {}   ·   {}",
                                m.page + 1,
                                match m.kind {
                                    1 => "Note",
                                    9 => "Highlight",
                                    10 => "Underline",
                                    12 => "Strikeout",
                                    15 => "Ink",
                                    _ => "Shape",
                                }
                            ));
                            let s = if m.text.is_empty() && m.note.is_empty() {
                                "Show annotation".into()
                            } else {
                                format!("{} {}", m.text, m.note)
                            };
                            if ui.add(Button::new(s).wrap().frame(false)).clicked() {
                                go = Some(m.page);
                                mark_box = Some((m.page, m.area));
                            }
                            if ui.small_button("Edit note or colour").clicked() {
                                change = Some(m.clone())
                            }
                        }
                        if let Some(m) = change {
                            self.show(Dialog::Mark(m.clone()), m.note)
                        }
                    } else {
                        for (j, s) in &self.tabs[i].results {
                            if ui
                                .add(
                                    Button::new(format!("{}   {}", j + 1, s))
                                        .wrap()
                                        .frame(false),
                                )
                                .clicked()
                            {
                                go = Some(*j)
                            }
                            ui.separator();
                        }
                    }
                });
            }
        });
        if let Some(page) = go {
            self.jump(page);
            if let Some((page, b)) = mark_box {
                self.tabs[i].selection = Some((page, String::new(), vec![b]));
            }
        }
    }
    pub fn reader(&mut self, ui: &mut Ui, r: Rect) {
        if self.focus { self.annotation.close(); }
        if self.last_size != r.size() {
            self.last_size = r.size();
            self.resized = std::time::Instant::now();
        }
        let i = self.active.unwrap();
        let c = ui.ctx().clone();
        let t = self.theme;
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, 18, t.page);
        let input = c.input(|s| {
            (
                s.pointer.hover_pos(),
                s.pointer.primary_pressed(),
                s.pointer.primary_released(),
                s.pointer.delta(),
                s.stable_dt,
                s.pointer.primary_down(),
            )
        });
        let (mouse, down, up, delta, dt, held) = input;
        let dock_w = (r.width() - 22.).min(513.);
        let dock = Rect::from_center_size(
            pos2(
                r.center().x,
                if self.pref.top {
                    r.top() + 44.
                } else {
                    r.bottom() - 46.
                },
            ),
            vec2(dock_w, 56.),
        );
        let area = ui.interact(r, Id::new("pdf-area"), Sense::click_and_drag());
        let menu_bounds = self.annotation.bounds(dock, r);
        let menu_hit = mouse.is_some_and(|pt| menu_bounds.iter().any(|b| b.contains(pt)));
        let dismiss_menu = self.annotation.open && down && !menu_hit && mouse.is_some_and(|pt| !dock.contains(pt));
        if dismiss_menu { self.annotation.close(); }
        let enabled = ui.is_enabled() && matches!(self.dialog, Dialog::None) && !menu_hit && !dismiss_menu;
        let over = mouse.is_some_and(|pt| {
            r.contains(pt)
                && (self.focus || !dock.contains(pt))
                && pt.x < r.right() - 13.
                && pt.y < r.bottom() - 12.
        }) && enabled
            && !(self.tabs[i].selection.is_some()
                && mouse.is_some_and(|m| {
                    (m.x - r.center().x).abs() < 96.
                        && m.y < r.top() + if self.pref.top { 125. } else { 54. }
                }));
        if over {
            area.on_hover_cursor(match self.tool {
                0 | 2 | 4 | 5 | 7 | 8 => CursorIcon::Text,
                1 => {
                    if held {
                        CursorIcon::Grabbing
                    } else {
                        CursorIcon::Grab
                    }
                }
                _ => CursorIcon::Crosshair,
            });
        }
        let lite = self.pref.reduced_graphics();
        let tab = &mut self.tabs[i];
        let n = tab.meta.sizes.len();
        let spread = tab.mode == 2;
        let single = tab.mode == 1;
        let cols = if spread { 2 } else { 1 };
        let gap = self.pref.gap;
        let page_size = tab.meta.sizes[if single {
            tab.page
        } else {
            tab.fit_ref.min(n - 1)
        }];
        let fw = (r.width() - 44. - if spread { gap } else { 0. }) / (page_size.x * cols as f32);
        let scale = match tab.fit {
            1 => fw.min((r.height() - 76.) / page_size.y),
            2 => fw,
            _ => tab.zoom * 1.3333334,
        }
        .clamp(0.01, 10.);
        tab.zoom = scale * 0.75;
        // Only geometry changes invalidate the row index. Scrolling and mouse
        // movement use binary search and visit just the visible rows.
        let layout = (
            tab.rev,
            tab.mode,
            if single { tab.page } else { 0 },
            scale,
            gap,
        );
        if tab.layout_key != Some(layout) {
            tab.rows.clear();
            let mut bottom = 22.;
            let mut width = 0f32;
            let indices = if single { tab.page..tab.page + 1 } else { 0..n };
            for j in indices.step_by(cols) {
                let mut size = tab.meta.sizes[j];
                if spread && j + 1 < n {
                    let other = tab.meta.sizes[j + 1];
                    size = vec2(size.x + other.x, size.y.max(other.y));
                }
                width = width.max(size.x);
                tab.rows.push((j, bottom));
                bottom += size.y * scale + gap;
            }
            tab.layout_size = vec2(width * scale + if spread { gap } else { 0. } + 40., bottom);
            tab.layout_key = Some(layout);
        }
        let width = tab.layout_size.x;
        let y = tab.layout_size.y;
        if let Some(page) = tab.jump {
            if let Some(&(_, top)) = tab.rows.get(if single { 0 } else { page / cols }) {
                tab.offset = vec2(((width - r.width()) * 0.5).max(0.), top - 22.);
                tab.target = tab.offset;
            }
        }
        if tab.jump.take().is_none()
            && tab.last_scale > 0.
            && (scale - tab.last_scale).abs() > 0.00001
        {
            let origin = mouse.filter(|v| r.contains(*v)).unwrap_or(r.center()) - r.min;
            tab.offset = (tab.offset + origin) * (scale / tab.last_scale) - origin;
            tab.target = tab.offset;
        }
        tab.last_scale = scale;
        let extent = vec2(width, y - gap + if self.focus { 22. } else { 91. });
        let limit = (extent - r.size()).max(Vec2::ZERO);
        if enabled && over && self.stroke.is_none() {
            let events = c.input(|s| {
                s.events
                    .iter()
                    .filter(|e| matches!(e, Event::MouseWheel { .. }))
                    .cloned()
                    .collect::<Vec<_>>()
            });
            for e in events {
                if let Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                } = e
                {
                    if modifiers.ctrl {
                        tab.fit = 0;
                        tab.zoom = (tab.zoom * (delta.y.signum() * 0.08).exp()).clamp(0.2, 6.);
                        c.request_repaint();
                        continue;
                    }
                    let wheel_motion = match unit {
                        MouseWheelUnit::Point => 1.,
                        MouseWheelUnit::Line => 96.,
                        MouseWheelUnit::Page => r.height() * 0.85,
                    };
                    let v = if modifiers.shift && delta.x == 0. {
                        vec2(delta.y, 0.)
                    } else {
                        delta
                    };
                    wheel(
                        tab,
                        -v * wheel_motion,
                        self.pref.smooth && !self.pref.reduced && unit != MouseWheelUnit::Point,
                    );
                }
            }
        }
        if down && over || self.stroke.is_some() {
            tab.target = tab.offset
        }
        if self.tool == 1 && held && over && self.stroke.is_none() {
            tab.target = tab.offset - delta;
            tab.offset = tab.target;
        }
        tab.target = tab.target.clamp(Vec2::ZERO, limit);
        tab.offset = if self.pref.smooth && !self.pref.reduced {
            glide(tab.offset, tab.target, dt)
        } else {
            tab.target
        }
        .clamp(Vec2::ZERO, limit);
        if tab.offset != tab.target {
            if self.pref.eco() {
                c.request_repaint_after(std::time::Duration::from_millis(16));
            } else {
                c.request_repaint()
            }
        }
        if self.profile.is_some() {
            self.samples
                .push((self.start.elapsed().as_secs_f64(), tab.offset.y));
        }
        let mut bars = vec![];
        for ax in 0..2 {
            if limit[ax] < 1. {
                continue;
            }
            let len = r.size()[ax] - 32.;
            let size = (len * r.size()[ax] / extent[ax]).max(32.);
            let pos = tab.offset[ax] / limit[ax] * (len - size);
            let b = if ax == 1 {
                box_at(r.right() - 11., r.top() + 16. + pos, 7., size)
            } else {
                box_at(r.left() + 16. + pos, r.bottom() - 11., size, 7.)
            };
            let a = ui.interact(b.expand(3.), Id::new(("scroll", ax)), Sense::drag());
            if a.dragged() {
                tab.offset[ax] = (tab.offset[ax] + a.drag_delta()[ax] * limit[ax] / (len - size))
                    .clamp(0., limit[ax]);
                tab.target = tab.offset
            }
            bars.push((b, a.hovered() || a.dragged()));
        }
        let mut visible = vec![];
        let mut seen = false;
        let rows = &tab.rows;
        let start = rows
            .partition_point(|&(_, y)| y < tab.offset.y)
            .saturating_sub(1);
        for &(j, top) in &rows[start..] {
            let y = r.top() + top - tab.offset.y;
            if y > r.bottom() {
                break;
            }
            let total = tab.meta.sizes[j].x * scale
                + if spread && j + 1 < n {
                    tab.meta.sizes[j + 1].x * scale + gap
                } else {
                    0.
                };
            let mut x = r.left() + (width.max(r.width()) - total) * 0.5 - tab.offset.x;
            for page in j..(j + cols).min(n) {
                let sz = tab.meta.sizes[page] * scale;
                let dest = Rect::from_min_size(pos2(x.round(), y.round()), sz);
                x += sz.x + gap;
                if !r.intersects(dest) {
                    continue;
                }
                if !seen && dest.bottom() > r.top() + 30. {
                    if !spread || tab.page < j || tab.page > j + 1 {
                        tab.page = page
                    }
                    seen = true;
                }
                let k = key(tab, page, sz, c.pixels_per_point(), self.pref.mode, false);
                visible.push((page, dest, k));
            }
        }
        // Prefetch a single neighbouring page only after visible work is ready.
        let ahead = visible.last().and_then(|(pg, _, _)| {
            if !lite && *pg + 1 < n && !single {
                let sz = tab.meta.sizes[*pg + 1] * scale;
                if sz.x * sz.y < 2800000. {
                    Some(key(
                        tab,
                        *pg + 1,
                        sz,
                        c.pixels_per_point(),
                        self.pref.mode,
                        false,
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        });

        let mut surfaces = vec![];
        let mut finish = None;
        for (page, dest, k) in visible {
            p.rect_filled(dest.expand(1.), 1, C::from_black_alpha(24));
            p.rect_filled(
                dest,
                0,
                if self.pref.mode == 1 {
                    C::BLACK
                } else {
                    C::WHITE
                },
            );
            if lite && k.needs_regions(self.pref.eco()) {
                self.draw_regions(&p, dest, r, k, c.pixels_per_point());
            } else if let Some(tex) = self.texture(k) {
                p.image(
                    tex,
                    dest,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    C::WHITE,
                );
                surfaces.push((dest, tex))
            } else {
                center(&p, dest.intersect(r).center(), "Rendering…", 13., C::GRAY)
            }
            let map = |q: Pos2| dest.min + q.to_vec2() * scale;
            if let Some((j, _, boxes)) = &self.tabs[i].selection {
                if *j == page {
                    for b in boxes {
                        p.rect_filled(
                            Rect::from_two_pos(map(b.min), map(b.max)),
                            1,
                            alpha(t.accent, 66),
                        );
                    }
                }
            }
            if let Some(m) = mouse {
                let pt = ((dest.clamp(m) - dest.min) / scale).to_pos2();
                if self.tool == 0
                    && over
                    && dest.contains(m)
                    && !self.busy
                    && self.stroke.is_none()
                    && (down || self.tabs[i].offset == self.tabs[i].target)
                {
                    let tab = &self.tabs[i];
                    let key = (tab.id, tab.rev, page);
                    if self.links.key != Some(key) && (!self.links.pending || down) {
                        self.links = LinkCache {
                            key: Some(key),
                            pending: true,
                            ..Default::default()
                        };
                        self.worker.send(tab.id, Job::Links(tab.rev, page));
                    }
                    if self.links.key == Some(key) {
                        if let Some(link) = self.links.items.iter().find(|l| l.rect.contains(pt)) {
                            c.set_cursor_icon(CursorIcon::PointingHand);
                            let hint = match &link.target {
                                crate::pdf::Target::Page(n) => format!("Go to page {}", n + 1),
                                crate::pdf::Target::Web(url) => url.chars().take(140).collect(),
                            };
                            ui.interact(
                                Rect::from_two_pos(map(link.rect.min), map(link.rect.max))
                                    .intersect(r),
                                Id::new(("pdf-link", tab.id, page)),
                                Sense::hover(),
                            )
                            .on_hover_text(hint);
                        }
                    }
                }
                if down && over && dest.contains(m) && !self.busy && self.tool != 1 {
                    self.tabs[i].selection = None;
                    self.stroke = Some((page, vec![pt]));
                }
                if let Some((j, pts)) = &mut self.stroke {
                    if page == *j {
                        if pts.last().unwrap().distance(pt) > 0.4 {
                            pts.push(pt)
                        }
                        let b = Rect::from_two_pos(map(pts[0]), map(pt));
                        let col = C::from_rgb(self.color[0], self.color[1], self.color[2]);
                        let stroke = Stroke::new(self.width * scale, col);
                        match self.tool {
                            3 => {
                                crate::ink::paint(&p, &pts.iter().copied().map(map).collect::<Vec<_>>(), self.width*scale, self.pref.nib, col);
                            }
                            9 => {
                                p.add(Shape::line(
                                    pts.iter().copied().map(map).collect(),
                                    if self.tool == 9 {
                                        Stroke::new(14. * scale, alpha(col, 115))
                                    } else {
                                        stroke
                                    },
                                ));
                            }
                            11 | 16 => {
                                p.rect_stroke(b, 1, stroke, StrokeKind::Inside);
                            }
                            12 => {
                                p.add(Shape::ellipse_stroke(b.center(), b.size() * 0.5, stroke));
                            }
                            13 | 14 => {
                                p.line_segment([map(pts[0]), map(pt)], stroke);
                            }
                            0 | 2 | 7 | 8 => {
                                p.rect_filled(
                                    b,
                                    2,
                                    alpha(if self.tool == 0 { t.accent } else { col }, 68),
                                );
                            }
                            _ => {}
                        }
                        if up {
                            finish = Some((page, pts.clone()))
                        }
                    }
                }
            }
        }
        if let Some(k) = ahead {
            if !self.tiles.contains_key(&k)
                && self.desired.iter().all(|key| self.tiles.contains_key(key))
                && self.tiles.keys().map(|k| k.w * k.h * 4).sum::<usize>() + k.w * k.h * 4
                    < 48 * 1024 * 1024
            {
                self.desired.push(k)
            }
        }
        if !held {
            self.stroke = None
        }
        if let Some((page, pts)) = finish {
            if self.tool == 0
                && over
                && c.input(|i| i.pointer.primary_clicked())
                && self.links.key == Some((self.tabs[i].id, self.tabs[i].rev, page))
                && pts.iter().all(|v| v.distance(pts[0]) * scale < 4.)
            {
                self.follow_link(pts[0]);
            } else {
                self.apply_stroke(page, pts)
            }
        }
        for (b, hover) in bars {
            p.rect_filled(b, 4, alpha(t.muted, if hover { 190 } else { 103 }));
        }
        if self.ruler && over {
            let m = mouse.unwrap();
            p.rect_filled(
                box_at(r.left(), m.y - 14., r.width(), 28.),
                0,
                alpha(t.accent, 38),
            );
        }
        if self.tool == 0
            && self.tabs[i]
                .selection
                .as_ref()
                .is_some_and(|v| !v.1.is_empty())
            && !self.focus
        {
            let b = box_at(
                r.center().x - 93.,
                if self.pref.top {
                    r.top() + 81.
                } else {
                    r.top() + 12.
                },
                186.,
                38.,
            );
            p.rect_filled(b, 19, t.card);
            if t.pill(
                ui,
                box_at(b.left() + 4., b.top() + 3., 71., 32.),
                "Copy",
                false,
            ) && self.tabs[i].meta.copy
            {
                if let Some((_, s, _)) = &self.tabs[i].selection {
                    c.copy_text(s.clone());
                    self.tell("Copied")
                }
            }
            if t.pill(
                ui,
                box_at(b.left() + 79., b.top() + 3., 103., 32.),
                "Highlight",
                true,
            ) {
                if let Some((page, s, rects)) = self.tabs[i].selection.take() {
                    self.edit(Edit::Mark {
                        page,
                        kind: 9,
                        rects,
                        points: vec![],
                        rgb: self.color,
                        opacity: 110,
                        width: 1.,
                        text: s,
                        note: String::new(),
                    })
                }
            }
        }
        if !self.focus {
            self.dock(ui, dock, &surfaces);
            self.annotation_menus(ui, dock, r);
            self.bottom(ui, r);
        }
    }
    fn apply_stroke(&mut self, page: usize, mut pts: Vec<Pos2>) {
        if self.tool == 3 {
            self.edit(Edit::StyledInk { page, points: pts, rgb: self.color, width: self.width, nib: self.pref.nib.min(7) });
            return;
        }
        let a = pts[0];
        let b = *pts.last().unwrap();
        let mut area = Rect::from_two_pos(a, b);
        let mut width = self.width;
        let mut opacity = 255;
        let kind = match self.tool {
            0 | 2 | 7 | 8 => {
                if a.distance(b) > 1. {
                    self.job(Job::Select(page, a, b))
                }
                return;
            }
            3 => 15,
            4 => {
                self.show(Dialog::Add(page, a), "");
                return;
            }
            5 => {
                self.job(Job::Run(page, a));
                return;
            }
            6 => {
                if let Some(img) = self.sig_image.clone() {
                    let (w, h) = img.dimensions();
                    let dim = vec2(self.sig_width, self.sig_width * h as f32 / w.max(1) as f32);
                    self.edit(Edit::Image(page, Rect::from_center_size(a, dim), img))
                } else {
                    self.show(Dialog::Signature, "")
                }
                return;
            }
            9 => {
                width = 14.;
                opacity = 105;
                15
            }
            10 => {
                self.show(Dialog::Note(page, a), "");
                return;
            }
            11 => 5,
            12 => 6,
            13 | 14 => {
                pts = vec![a, b];
                if self.tool == 14 {
                    let d = (a - b).normalized() * 10.;
                    pts.extend([b + d + d.rot90() * 0.45, b, b + d - d.rot90() * 0.45])
                }
                15
            }
            15 => {
                self.edit(Edit::Erase(page, a));
                return;
            }
            16 => {
                self.edit(Edit::Crop(page, area));
                self.tool = 0;
                return;
            }
            _ => return,
        };
        if pts.len() < 2 {
            return;
        }
        if kind == 15 {
            area = area.expand(width)
        }
        self.edit(Edit::Mark {
            page,
            kind,
            rects: vec![area],
            points: pts,
            rgb: self.color,
            opacity,
            width,
            text: String::new(),
            note: String::new(),
        })
    }

    fn dock(&mut self, ui: &mut Ui, b: Rect, surfaces: &[(Rect, TextureId)]) {
        let t = self.theme;
        let p = ui.painter().clone();
        let light = self.pref.mode != 1;
        let shadows = if self.pref.reduced_graphics() { 2 } else { 8 };
        for i in (1..=shadows).rev() {
            let shadow = b.translate(vec2(0., 2.)).expand(i as f32 * 0.8);
            if t.glass {
                // The lens samples the framebuffer. Keep its shadow outside.
                p.rect_stroke(
                    shadow,
                    28 + i,
                    Stroke::new(0.9_f32, C::from_black_alpha(4 * (9 - i))),
                    StrokeKind::Inside,
                );
            } else {
                p.rect_filled(
                    shadow,
                    35,
                    C::from_black_alpha(if shadows == 2 { 14 } else { 5 }),
                );
            }
        }
        if !t.glass || !crate::glass::paint(&p, b, 28., !light, crate::glass::Source::Dock) {
            p.rect_filled(b, 28, if light { rgb(0xd6d9e0) } else { rgb(0x121318) });
            if t.glass {
                for &(dest, tex) in surfaces {
                    if b.intersects(dest) {
                        lens(&p, b, dest, tex)
                    }
                }
            }
            p.rect_filled(
                b,
                28,
                if light {
                    C::from_white_alpha(176)
                } else {
                    C::from_black_alpha(156)
                },
            );
            p.rect_stroke(
                b,
                28,
                Stroke::new(1_f32, C::from_white_alpha(200)),
                StrokeKind::Inside,
            );
            p.rect_stroke(
                b.expand(0.6),
                29,
                Stroke::new(0.7_f32, C::from_black_alpha(55)),
                StrokeKind::Outside,
            );
        }
        let step = (b.width() - 15.) / 11.;
        let unit = |j: usize| {
            Rect::from_center_size(
                pos2(b.left() + 7.5 + (j as f32 + 0.5) * step, b.center().y),
                Vec2::splat((step - 2.).min(42.)),
            )
        };
        let idx = match self.tool {
            0 => 0, 1 => 1, 2|3|9|15 => 2, 4 => 3, 5 => 4, 6 => 5, 10 => 6,
            _ => 7,
        };
        let lens = crate::glass::lens(
            ui.ctx(),
            "dock-slide",
            unit(idx),
            self.pref.reduced || !t.glass,
        );
        let x = lens.center().x;
        let size = lens.width();
        let active = t.glass
            && lens != unit(idx)
            && crate::glass::paint(&p, lens, 22., !light, crate::glass::Source::Pill);
        p.rect_filled(lens, 22, alpha(t.accent, if t.glass { 222 } else { 255 }));
        if active {
            p.rect_stroke(
                lens,
                22,
                Stroke::new(0.8_f32, C::from_white_alpha(78)),
                StrokeKind::Inside,
            );
        }
        let fg = if light { rgb(0x121a2a) } else { C::WHITE };
        for (j, title) in ["Select", "Hand", "Annotate", "Add text", "Edit text", "Signature", "Note", "More tools", "Ink colour", "Undo", "Redo"].into_iter().enumerate()
        {
            let r = unit(j);
            let a = t.hit(ui, r, title, false);
            let checked = (x - r.center().x).abs() < size * 0.55;
            if j == 8 {
                p.circle_filled(
                    r.center(),
                    10.,
                    C::from_rgb(self.color[0], self.color[1], self.color[2]),
                );
                p.circle_stroke(r.center(), 10., Stroke::new(1_f32, alpha(fg, 100)));
            } else {
                let available = match j {
                    9 => self.tabs[self.active.unwrap()].meta.undo,
                    10 => self.tabs[self.active.unwrap()].meta.redo,
                    _ => true,
                };
                icon(
                    &p,
                    r.center(),
                    if j == 7 { "More" } else if j == 2 { "Pen" } else { title },
                    20. - 3.
                        * ui.ctx()
                            .animate_bool(a.id.with("press"), a.is_pointer_button_down_on()),
                    if checked {
                        C::WHITE
                    } else if available {
                        fg
                    } else {
                        alpha(fg, 100)
                    },
                );
            }
            if a.on_hover_text(title).clicked() {
                match j {
                    2 => {
                        if self.annotation.open { self.annotation.close(); }
                        else { self.annotation.open=true;self.annotation.started=ui.input(|i|i.time); }
                    },
                    0|1|3..=6 => self.select_tool([0,1,3,4,5,6,10][j]),
                    7 => self.show(Dialog::Tools, ""),
                    8 => self.show(Dialog::Color, ""),
                    9 => self.edit(Edit::Undo),
                    10 => self.edit(Edit::Redo),
                    _ => {}
                }
            }
        }
    }
    fn bottom(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.theme;
        let p = ui.painter().clone();
        let i = self.active.unwrap();
        let tab = &self.tabs[i];
        let (page, n, z, fit, mode) = (tab.page, tab.meta.sizes.len(), tab.zoom, tab.fit, tab.mode);
        let y = r.bottom() + 30.;
        let wide = r.width() > 676.;
        let zoom_w = if wide {
            360.
        } else {
            (r.width() - 158.).min(291.)
        };
        let zoom = box_at(r.right() - zoom_w, y - 22., zoom_w, 44.);
        let nav = box_at(
            if wide { zoom.left() - 166. } else { r.left() },
            y - 22.,
            150.,
            44.,
        );
        if wide {
            let status = box_at(
                r.left(),
                y - 22.,
                (nav.left() - r.left() - 10.).min(145.),
                44.,
            );
            t.pane(&p, status, 21);
            let first = if self.busy {
                "Working…"
            } else if tab.meta.locked {
                "Read only"
            } else if tab.meta.dirty {
                "Unsaved"
            } else {
                "Saved"
            };
            label(&p, status.left_center() + vec2(17., -8.), first, 13., t.fg);
            let second = if let Some((_, s, _)) = &tab.selection {
                format!(
                    "{} words · {} chars",
                    s.split_whitespace().count(),
                    s.chars().count()
                )
            } else {
                format!("{}% read", 100 * (page + 1) / n)
            };
            fit_label(
                &p,
                status.left_center() + vec2(17., 8.),
                &second,
                11.5,
                t.muted,
                status.width() - 23.,
            );
        }
        t.pane(&p, nav, 22);
        t.pane(&p, zoom, 22);
        if t.btn(
            ui,
            box_at(nav.left() + 4., y - 18., 34., 36.),
            "Previous",
            "Previous page",
            false,
        ) {
            self.jump(page.saturating_sub(1))
        }
        if t.pill(
            ui,
            box_at(nav.left() + 38., y - 16., 74., 32.),
            &format!("{}  /  {}", page + 1, n),
            false,
        ) {
            self.show(Dialog::Go, (page + 1).to_string())
        }
        if t.btn(
            ui,
            box_at(nav.right() - 38., y - 18., 34., 36.),
            "Next",
            "Next page",
            false,
        ) {
            self.jump(page + 1)
        }
        let mut x = zoom.left() + 5.;
        for (j, (txt, w)) in [
            (
                ["Continuous", "Single", "Two pages"][mode],
                if wide { 83. } else { 75. },
            ),
            ("Fit page", 61.),
            ("Fit width", 65.),
            (&*format!("{}%", (z * 100.).round()), 52.),
        ]
        .into_iter()
        .enumerate()
        {
            let w = w * ((zoom_w - 10.) / 253.).min(1.);
            let b = box_at(x, y - 17., w, 34.);
            if j > 0 && j < 3 && j == fit as usize {
                p.rect_filled(b, 17, alpha(t.fg, 20));
            }
            if t.pill(ui, b, txt, false) {
                match j {
                    0 => {
                        self.tabs[i].mode = (mode + 1) % 3;
                        self.jump(page)
                    }
                    1 | 2 => self.zoom(1., j as u8),
                    _ => self.show(Dialog::Zoom, (z * 100.).round().to_string()),
                }
            }
            x += w;
        }
        if wide {
            ui.spacing_mut().slider_width = zoom.right() - x - 21.;
            let mut v = z;
            let a = ui.put(
                box_at(x + 4., y - 14., zoom.right() - x - 18., 28.),
                Slider::new(&mut v, 0.2..=5.)
                    .show_value(false)
                    .logarithmic(true),
            );
            if a.changed() {
                self.zoom(v / z, 0)
            }
        }
    }
}
// A rounded surface mesh distorts only the page texture underneath the dock.
// UVs bend towards the interior in the outer 12 points. No GPU readback.
fn lens(p: &Painter, b: Rect, d: Rect, tex: TextureId) {
    let mut mesh = Mesh::with_texture(tex);
    let rad = b.height() / 2.;
    let n = 112u32;
    let m = 18u32;
    for j in 0..=m {
        let y = j as f32 / m as f32 * b.height() - rad;
        let inset = rad - (rad * rad - y * y).max(0.).sqrt();
        for i in 0..=n {
            let x = inset + (b.width() - 2. * inset) * i as f32 / n as f32;
            let pt = b.min + vec2(x, y + rad);
            let q = vec2(x - x.clamp(rad, b.width() - rad), y);
            let depth = (rad - q.length()).max(0.);
            let shift = q.normalized() * (10. * (1. - depth / 12.).clamp(0., 1.).powi(2));
            let uv = (pt - shift - d.min) / d.size();
            mesh.vertices.push(epaint::Vertex {
                pos: pt,
                uv: uv.to_pos2(),
                color: C::WHITE,
            });
            if i > 0 && j > 0 {
                let k = j * (n + 1) + i;
                mesh.add_triangle(k - n - 2, k - n - 1, k);
                mesh.add_triangle(k - n - 2, k, k - 1)
            }
        }
    }
    p.with_clip_rect(d.intersect(b)).add(mesh);
}
