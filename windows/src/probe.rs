//! Opt-in smoke test. Injects events into this instance only, never the desktop.
use crate::app::*;
use eframe::egui::*;
use std::{fs, time::Duration};
impl App {
    pub fn test_input(&mut self, raw: &mut RawInput) {
        raw.events.retain(|e| matches!(e, Event::Screenshot { .. }));
        if self.profile.as_ref().is_some_and(|p|p.join("annotate").exists()) { return; }
        if let Some(port) = self.test_port {
            let key = |key, modifiers| Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            };
            match self.snapped {
                2 => {
                    raw.modifiers.ctrl = true;
                    raw.events.push(key(Key::L, raw.modifiers));
                }
                4 => raw
                    .events
                    .push(Event::Paste(format!("http://127.0.0.1:{port}/start"))),
                7 => raw.events.push(key(Key::Enter, Modifiers::NONE)),
                10 | 11 | 12 | 17 | 18 | 19 => {
                    let scale = self.tabs[0].zoom / 0.75;
                    let screen = raw.screen_rect.unwrap_or(self.ctx.screen_rect());
                    let pos = pos2(
                        (screen.width() + self.pref.sidebar + 11.) * 0.5,
                        95. + scale * if self.snapped < 17 { 180. } else { 280. },
                    );
                    raw.events.push(Event::PointerMoved(pos));
                    if !matches!(self.snapped, 10 | 17) {
                        raw.events.push(Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed: matches!(self.snapped, 11 | 18),
                            modifiers: Modifiers::NONE,
                        });
                    }
                }
                16 => raw.events.push(key(Key::Escape, Modifiers::NONE)),
                _ => {}
            }
            return;
        }
        let pt = match self.snapped {
            1 | 2 => Some(pos2(
                41.,
                raw.screen_rect.unwrap_or(self.ctx.screen_rect()).height() - 41.,
            )),
            6 | 7 => Some(pos2(65., 180.)),

            _ => None,
        };
        if let Some(pos) = pt {
            raw.events.push(Event::PointerMoved(pos));
            raw.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: matches!(self.snapped, 1 | 6 | 10),
                modifiers: Modifiers::NONE,
            })
        }
    }
    pub fn test_ui(&mut self, c: &Context) {
        let dir = self.profile.clone().unwrap();
        if dir.join("shell-test").is_file() && self.active.is_some() && !self.busy && self.frame > 5
        {
            let mode = if matches!(self.dialog, Dialog::Print) {
                "Print preview"
            } else if self.tool == 5 {
                "Edit text"
            } else {
                "Open"
            };
            let _ = fs::write(dir.join("verb.txt"), mode);
            self.allow_exit = true;
            c.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if self.start.elapsed().as_secs() >= 20 {
            self.allow_exit = true;
            c.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        let capture = |name: &str| {
            let img = c.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(img) = img {
                let data: Vec<u8> = img
                    .pixels
                    .iter()
                    .flat_map(|p| p.to_srgba_unmultiplied())
                    .collect();
                let _ = image::save_buffer(
                    dir.join(name),
                    &data,
                    img.width() as _,
                    img.height() as _,
                    image::ColorType::Rgba8,
                );
                true
            } else {
                false
            }
        };
        let snap = || c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        let mut advance = true;
        if dir.join("annotate").exists() {
            let now=c.input(|i|i.time);
            match self.snapped {
                0 if self.active.is_some()&&!self.busy&&self.requested.is_none()=>{
                    self.annotation.open=true;self.annotation.started=now;self.snapped=1;
                }
                1 if now-self.annotation.started>0.5=>{
                    self.annotation.family=Some(true);self.annotation.preset_started=now;self.snapped=2;
                }
                2 if now-self.annotation.preset_started>0.5=>{snap();self.snapped=3;}
                3 if capture("annotation.png")=>{
                    self.allow_exit=true;c.send_viewport_cmd(ViewportCommand::Close);
                }
                _=>{}
            }
            c.request_repaint_after(Duration::from_millis(30));return;
        }
        if self.test_port.is_some() {
            match self.snapped {
                0 | 1 | 2 | 3 | 4 | 7 | 9 | 10 | 11 | 12 | 13 | 16 | 17 | 18 | 19 => {}
                5 => snap(),
                6 => advance = capture("web.png"),
                8 => {
                    advance = self.active.is_some() && !self.busy && self.requested.is_none();
                    if let Some(error) = &self.web_error {
                        let _ = fs::write(dir.join("error"), error);
                    }
                }
                14 => {
                    advance = matches!(self.dialog, Dialog::Web(true));
                    if advance {
                        snap();
                    }
                }
                15 => {
                    advance = capture("link.png");
                    if advance {
                        let _ = fs::write(dir.join("target"), &self.field);
                        let _ = fs::write(
                            dir.join("found"),
                            self.links
                                .items
                                .iter()
                                .map(|v| format!("{:?}", v.target))
                                .collect::<Vec<_>>()
                                .join("\n"),
                        );
                    }
                }
                _ => {
                    if self.tabs[0].page == 1 {
                        let _ = fs::write(dir.join("complete"), "Internal destination 2");
                        self.allow_exit = true;
                        c.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
            }
            if advance {
                self.snapped += 1;
                let _ = fs::write(dir.join("stage"), self.snapped.to_string());
            }
            c.request_repaint_after(Duration::from_millis(55));
            return;
        }
        match self.snapped {
            0 => {
                advance = self.frame > 4
                    && !self.busy
                    && self.active.is_some()
                    && self.requested.is_none()
                    && self.desired.iter().all(|k| self.tiles.contains_key(k));
                #[cfg(windows)]
                if advance {
                    let hits = crate::caption::check(
                        self.hwnd,
                        c.pixels_per_point(),
                        c.screen_rect().width(),
                    );
                    let _ = fs::write(dir.join("caption.txt"), format!("{hits:?}"));
                }
            }
            1 | 2 => {}
            3 => {
                let _ = fs::write(
                    dir.join("settings-hit"),
                    matches!(self.dialog, Dialog::Settings).to_string(),
                );
                if !matches!(self.dialog, Dialog::Settings) {
                    self.show(Dialog::Settings, "");
                }
            }
            4 => {
                if self.start.elapsed().as_secs_f32() < 1.35 {
                    advance = false
                } else {
                    snap()
                }
            }
            5 => {
                advance = capture("settings.png");
                if advance {
                    self.dialog = Dialog::None;
                    self.pref.theme = 1
                }
            }
            6 | 7 => {}
            8 => {
                self.sidebar(0);
                self.pref.theme = 1;
                self.side = true;
                self.jump(0);
                self.tabs[0].target.y = 186.;
                self.tabs[0].offset.y = 186.;
                self.tabs[0].jump = None;
                self.tool = 3;
            }
            9 => {
                snap();
                self.counters[0] = self.tabs[0].offset.y.round() as u64
            }
            10 => {
                advance = capture("reader.png");
            }
            11 => {
                self.stroke = None;
                self.edit(crate::pdf::Edit::Mark {
                    page: 0,
                    kind: 15,
                    points: vec![pos2(32., 401.), pos2(120., 435.)],
                    rects: vec![],
                    rgb: [35, 80, 255],
                    opacity: 255,
                    width: 2.,
                    text: String::new(),
                    note: String::new(),
                })
            }
            12 => {
                advance = !self.busy
                    && self.requested.is_none()
                    && self.desired.iter().all(|k| self.tiles.contains_key(k));
                if advance {
                    let _ = fs::write(
                        dir.join("edit.txt"),
                        format!(
                            "dirty {} before {} after {:.0}",
                            self.tabs[0].meta.dirty, self.counters[0], self.tabs[0].offset.y
                        ),
                    );
                    self.action("Undo");
                }
            }
            13 => {
                advance = !self.busy
                    && self.requested.is_none()
                    && self.desired.iter().all(|k| self.tiles.contains_key(k));
                if advance {
                    self.show(Dialog::Commands, "");
                }
            }
            14 => {}
            15 => snap(),
            16 => {
                advance = capture("commands.png");
                if advance {
                    self.dialog = Dialog::None;
                    self.activate(None);
                }
            }
            17 => {}
            18 => snap(),
            19 => {
                advance = capture("library.png");
                if advance {
                    self.activate(Some(0));
                    c.send_viewport_cmd(ViewportCommand::InnerSize(vec2(855., 580.)));
                    self.pref.theme = 2;
                }
            }
            20 | 21 => {}
            22 => {
                advance = self.requested.is_none()
                    && self.desired.iter().all(|k| self.tiles.contains_key(k));
                if advance {
                    snap()
                }
            }
            23 => advance = capture("small.png"),
            24 => {
                self.action("Print");
                self.print.mode = 2;
                self.print.text = "1, 3".into();
            }
            25 => self.counters[2] = self.start.elapsed().as_millis() as _,
            26 => {
                advance = self.start.elapsed().as_millis() as u64 >= self.counters[2] as u64 + 520
                    && self.requested.is_none()
                    && !self.print.setup.loading();
                if advance {
                    snap()
                }
            }
            27 => {
                advance = capture("print.png");
                if advance {
                    let _ = fs::write(
                        dir.join("print-check.txt"),
                        format!("print sheet {}", matches!(self.dialog, Dialog::Print)),
                    );
                    self.dialog = Dialog::None;
                }
            }

            28 => {
                self.zoom(3.5 / self.tabs[0].zoom, 0);
                self.jump(0);
            }
            29 => {
                self.tabs[0].offset.y = 820.;
                self.tabs[0].target.y = 820.;
            }
            30 => {
                advance = self.requested.is_none()
                    && self.desired.iter().all(|k| self.tiles.contains_key(k));
                if advance {
                    let regions = self.desired.iter().filter(|k| k.region.is_some()).count();
                    let bytes: usize = self.tiles.keys().map(|k| k.w * k.h * 4).sum();
                    let _ = fs::write(
                        dir.join("tiles.txt"),
                        format!(
                            "{} regions {regions} cache {bytes}",
                            crate::performance::MODES[self.pref.effective_mode()]
                        ),
                    );
                    snap();
                }
            }
            31 => advance = capture("zoom.png"),
            32 if dir.join("switch").exists() => {
                self.pref.launch_mode = None;
                self.pref.performance = 1;
                self.pref.material = 0;
            }
            33 if dir.join("switch").exists() => {
                let _ = fs::write(dir.join("full.txt"), crate::glass::status());
                self.pref.performance = 2;
            }
            34 if dir.join("switch").exists() => {
                let _ = fs::write(dir.join("lite.txt"), crate::glass::status());
                self.pref.performance = 1;
            }
            35 if dir.join("switch").exists() => {
                let _ = fs::write(dir.join("restored.txt"), crate::glass::status());
                self.pref.performance = 2;
            }
            _ => {
                let _ = fs::write(
                    dir.join("complete"),
                    format!("Undo clean {}", !self.tabs[0].meta.dirty),
                );
                self.allow_exit = true;
                c.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        if advance {
            self.snapped += 1
        }
        c.request_repaint_after(Duration::from_millis(38));
    }
}
