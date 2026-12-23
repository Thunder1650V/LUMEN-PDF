use crate::{
    app::*,
    pdf::Edit,
    platform,
    shell::COMMANDS,
    style::{alpha, rgb, C},
    worker::Job,
};
use eframe::egui::*;
fn primary(ui: &mut Ui, text: &str, c: C) -> bool {
    ui.add(
        Button::new(RichText::new(text).color(C::WHITE))
            .fill(c)
            .min_size(vec2(88., 33.)),
    )
    .clicked()
}
fn switch(ui: &mut Ui, label: &str, on: &mut bool, accent: C) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (r, a) = ui.allocate_exact_size(vec2(40., 23.), Sense::click());
            if a.clicked() {
                *on = !*on
            }
            a.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *on, label));
            let f = ui.ctx().animate_bool(a.id, *on);
            ui.painter()
                .rect_filled(r, 12, if *on { accent } else { C::from_gray(132) });
            let stretch = 4. * f * (1. - f);
            let knob = Rect::from_center_size(
                r.left_center() + vec2(11.5 + 17. * f, 0.),
                vec2(18. + 6. * stretch, 18. - stretch),
            );
            ui.painter()
                .rect_filled(knob.translate(vec2(0., 1.)), 10, C::from_black_alpha(40));
            ui.painter().rect_filled(knob, 10, C::WHITE);
            if a.has_focus() {
                ui.painter().rect_stroke(
                    r.expand(3.),
                    14,
                    Stroke::new(2_f32, accent),
                    StrokeKind::Outside,
                );
            }
        });
    });
}
fn options(ui: &mut Ui, selected: &mut usize, names: &[&str]) {
    ui.horizontal_wrapped(|ui| {
        for (j, s) in names.iter().enumerate() {
            ui.selectable_value(selected, j, *s);
        }
    });
}
use crate::printing::range;
impl App {
    fn settings(&mut self, ui: &mut Ui) {
        let t = self.theme;
        let prefs = &mut self.pref;
        let group = Frame::new().fill(t.card).corner_radius(15).inner_margin(13);
        ui.strong("Performance");
        group.show(ui, |ui| {
            ui.set_min_width(407.);
            use crate::performance::MODES;
            let mut mode = prefs.launch_mode.unwrap_or(prefs.performance);
            let before = mode;
            options(ui, &mut mode, &MODES);
            if mode != before {
                prefs.launch_mode = None;
                prefs.performance = mode;
                ui.ctx().request_repaint();
            }
            ui.strong(format!("{} active",MODES[prefs.effective_mode()]));
            if prefs.eco() {
                ui.label("Smaller page tiles and a 6 MiB cache for shared graphics memory. Keeps fewer undo steps.");
            } else if prefs.reduced_graphics() {
                ui.label("Solid controls, smaller cache and no live desktop effects.");
            }
            ui.weak("Auto checks CPU, RAM, active GPU and dedicated VRAM.");
            if let Some(g)=crate::performance::gpu::get(){
                ui.label(format!("Active · {}",g.summary)).on_hover_text(&g.details);
                if let Some(other)=&g.other {ui.weak(format!("Also detected · {other}"));}
            }
        });
        ui.strong("Appearance");
        group.show(ui, |ui| {
            ui.set_min_width(407.);
            options(ui, &mut prefs.theme, &["System", "Light", "Dark", "AMOLED"]);
            ui.separator();
            if prefs.reduced_graphics() {
                ui.horizontal(|ui| {
                    ui.label("Accent");
                    ui.color_edit_button_srgb(&mut prefs.accent);
                });
                return;
            }
            ui.label("Window material");
            #[cfg(target_os="linux")]
            ui.horizontal(|ui| {
                ui.selectable_value(&mut prefs.material, 0, "Liquid Glass");
                ui.selectable_value(&mut prefs.material, 3, "Solid");
            });
            #[cfg(windows)]
            options(
                ui,
                &mut prefs.material,
                &["Liquid Glass", "Acrylic", "Mica", "Solid"],
            );
            ui.horizontal(|ui| {
                ui.label("Tint");
                ui.add(Slider::new(&mut prefs.tint, 90..=245).show_value(false));
                ui.label("Accent");
                ui.color_edit_button_srgb(&mut prefs.accent);
            });
            if prefs.material==0{
                ui.separator();
                options(ui,&mut prefs.finish,&["Clear","Regular","Thick"]);
                ui.add(Slider::new(&mut prefs.refraction,0.0..=24.).text("Edge refraction"));
                #[cfg(windows)]
                switch(ui,"Refract the live desktop",&mut prefs.live_desktop,t.accent);
                ui.strong(crate::glass::status());
                #[cfg(target_os="linux")]
                if let Some((label, active)) = crate::desktop_glass::setting(prefs) {
                    switch(ui, label, active, t.accent);
                    if *active {
                        ui.weak(crate::desktop_glass::status(prefs));
                        ui.weak("Windows behind LUMEN may be visible in screen shares.");
                    }
                }
                #[cfg(windows)]
                ui.weak("Uses an in-memory sample behind Lumen. Background windows may appear in screen shares. Turn off for Windows blur only.");
            }
        });
        ui.strong("Reading");
        group.show(ui, |ui| {
            ui.set_min_width(407.);
            let mut m = prefs.mode as usize;
            options(ui, &mut m, &["Original", "Inverted", "Sepia", "Grayscale"]);
            prefs.mode = m as _;
            switch(ui, "Smooth scrolling", &mut prefs.smooth, t.accent);
            switch(ui, "Reduce motion", &mut prefs.reduced, t.accent);
            switch(ui, "Show editing dock at the top", &mut prefs.top, t.accent);
            ui.add(Slider::new(&mut prefs.gap, 8.0..=48.).text("Page spacing"));
            if ui
                .add(Slider::new(&mut prefs.scale, 0.85..=1.2).text("Interface scale"))
                .changed()
            {
                ui.ctx().set_zoom_factor(prefs.scale)
            }
        });
        ui.strong("Files");
        group.show(ui, |ui| {
            ui.set_min_width(407.);
            #[cfg(target_os = "linux")]
            if platform::recovery_unavailable() {
                ui.weak("Recovery is off. Install secret-tool, unlock your keyring and restart LUMEN.");
            }
            switch(ui, "Keep a backup when saving", &mut prefs.backup, t.accent);
            switch(
                ui,
                "Reopen documents at startup",
                &mut prefs.restore,
                t.accent,
            );
        });
        ui.collapsing("Keyboard shortcuts", |ui| {
            for (j, v) in prefs.keys.iter_mut().enumerate().take(6) {
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(v).desired_width(32.).char_limit(1));
                    *v = v.to_uppercase();
                    ui.label(TOOLS[[0, 2, 3, 4, 5, 6][j]]);
                });
            }
        });
    }
    fn palette(&mut self, ui: &mut Ui) {
        let colors = [
            [255, 217, 65],
            [255, 159, 10],
            [255, 95, 134],
            [138, 98, 236],
            [46, 135, 255],
            [41, 192, 116],
            [28, 30, 34],
            [240, 240, 244],
        ];
        ui.horizontal_wrapped(|ui| {
            for col in colors.into_iter().chain(self.pref.colors.clone()) {
                let (r, a) = ui.allocate_exact_size(Vec2::splat(32.), Sense::click());
                ui.painter()
                    .circle_filled(r.center(), 12., C::from_rgb(col[0], col[1], col[2]));
                if col == self.color {
                    ui.painter().circle_stroke(
                        r.center(),
                        15.,
                        Stroke::new(1.5_f32, self.theme.fg),
                    );
                }
                if a.clicked() {
                    self.color = col
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Custom");
            ui.color_edit_button_srgb(&mut self.color);
            if ui.button("Keep colour").clicked() {
                self.pref.colors.retain(|v| *v != self.color);
                self.pref.colors.insert(0, self.color);
                self.pref.colors.truncate(6);
                self.persist()
            }
        });
        ui.add(Slider::new(&mut self.width, 0.5..=15.).text("Pen width"));
    }
    fn signature(&mut self, ui: &mut Ui) -> bool {
        ui.label("Draw on the pad or choose an image. Click the page to place it.");
        let (r, a) = ui.allocate_exact_size(vec2(414., 140.), Sense::drag());
        ui.painter().rect_filled(r, 12, C::WHITE);
        if a.drag_started() {
            self.ink.push(vec![])
        }
        if a.dragged() {
            if let (Some(pts), Some(q)) = (self.ink.last_mut(), a.interact_pointer_pos()) {
                pts.push((r.clamp(q) - r.min).to_pos2())
            }
        }
        for stroke in &self.ink {
            ui.painter().add(Shape::line(
                stroke.iter().map(|p| r.min + p.to_vec2()).collect(),
                Stroke::new(2_f32, C::BLACK),
            ));
        }
        ui.add(Slider::new(&mut self.sig_width, 48.0..=350.).text("Width"));
        let mut done = false;
        ui.horizontal(|ui| {
            if ui.button("Clear").clicked() {
                self.ink.clear()
            }
            if ui.button("Choose image…").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Image", &["png", "jpg", "jpeg"])
                    .pick_file()
                {
                    if let Ok(img) = image::open(path) {
                        self.sig_image = Some(img.thumbnail(1800, 1800).into_rgba8());
                        done = true
                    }
                }
            }
            if !self.ink.is_empty() && primary(ui, "Use drawing", self.theme.accent) {
                let mut img = image::RgbaImage::new(1242, 420);
                for line in &self.ink {
                    for seg in line.windows(2) {
                        let n = (seg[0].distance(seg[1]) * 3.).ceil().max(1.) as usize;
                        for i in 0..=n {
                            let p = seg[0].lerp(seg[1], i as f32 / n as f32) * 3.;
                            for x in -3..=3 {
                                for y in -3..=3 {
                                    let (a, b) = (p.x as i32 + x, p.y as i32 + y);
                                    if x * x + y * y <= 10
                                        && (0..1242).contains(&a)
                                        && (0..420).contains(&b)
                                    {
                                        img.put_pixel(
                                            a as _,
                                            b as _,
                                            image::Rgba([22, 28, 45, 255]),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                self.sig_image = Some(img);
                done = true;
            }
        });
        done
    }
    fn web_sheet(
        &mut self,
        ui: &mut Ui,
        link: bool,
        first: bool,
        enter: bool,
        cancel: &mut bool,
    ) -> bool {
        let t = self.theme;
        if let Some(task) = &self.transfer {
            if let Some(outcome) = task.poll() {
                self.transfer = None;
                match outcome {
                    Ok(path) => {
                        self.pending.push(path);
                        return true;
                    }
                    Err(msg) => self.web_error = Some(msg),
                }
            } else {
                let (received, total) = task.progress();
                ui.strong("Downloading PDF…");
                if total > 0 {
                    ui.add(ProgressBar::new(received as f32 / total as f32).show_percentage());
                } else {
                    ui.label(format!("{:.1} MiB received", received as f32 / 1048576.));
                }
                if ui.button("Cancel download").clicked() {
                    *cancel = true;
                }
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(150));
                return false;
            }
        }
        if link {
            ui.label("This PDF links to a website. Check the address before opening it.");
            if let Ok(url) = crate::web::address(&self.field) {
                ui.strong(url.origin().ascii_serialization());
            }
            Frame::new()
                .fill(t.card)
                .inner_margin(10)
                .corner_radius(12)
                .show(ui, |ui| {
                    ui.add(Label::new(&self.field).wrap().selectable(true));
                });
        } else {
            ui.label("Paste a direct link to a PDF");
            let a = ui.add(
                TextEdit::singleline(&mut self.field)
                    .hint_text("https://example.org/document.pdf")
                    .desired_width(414.)
                    .margin(vec2(10., 9.))
                    .char_limit(8192),
            );
            if first {
                a.request_focus();
            }
            if a.changed() {
                self.web_error = None;
            }
        }
        let url = crate::web::address(&self.field);
        if url.as_ref().is_ok_and(|u| u.scheme() == "http") {
            ui.label("This HTTP connection is unencrypted.");
        }
        ui.weak(
            "Opening a PDF here saves a local copy in LUMEN’s Web PDFs folder. Maximum 100 MiB.",
        );
        if let Some(e) = &self.web_error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        ui.add_space(5.);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Cancel").clicked() {
                *cancel = true;
                return false;
            }
            if link && ui.button("Copy link").clicked() {
                ui.ctx().copy_text(self.field.clone());
            }
            let download = if link {
                ui.button("Open as PDF").clicked()
            } else {
                primary(ui, "Open PDF", t.accent) || enter
            };
            if link && primary(ui, "Open in browser", t.accent) {
                if let Ok(url) = &url {
                    ui.ctx().open_url(OpenUrl::new_tab(url.as_str()));
                    return true;
                }
            }
            if download {
                match url {
                    Ok(url) => {
                        self.web_error = None;
                        self.transfer = Some(crate::web::Transfer::start(ui.ctx().clone(), url));
                        ui.ctx().request_repaint();
                    }
                    Err(msg) => self.web_error = Some(msg),
                }
            }
            false
        })
        .inner
    }
    pub fn sheets(&mut self, c: &Context) {
        use Dialog::*;
        if matches!(self.dialog, None) {
            return;
        }
        let dialog = std::mem::replace(&mut self.dialog, None);
        let t = self.theme;
        let title = match &dialog {
            Settings => "Settings",
            Web(true) => "Open web link",
            Web(false) => "Open PDF from URL",
            Commands => "Find a command",
            Print => "Print",
            Tools => "More tools",
            Color => "Ink colour",
            Organize => "Organize pages",
            Password(..) => "Unlock PDF",
            Recover(_) => "Recover unsaved changes?",
            Close(_) => "Save changes?",
            Note(..) => "Add note",
            Mark(_) => "Edit annotation",
            Add(..) => "Add text",
            Replace(..) => "Edit original text",
            Signature => "Signature",
            Go => "Go to page",
            Zoom => "Zoom",
            Error(_) => "LUMEN PDF",
            None => return,
        };
        let mut cancel =
            !c.memory(|m| m.any_popup_open()) && c.input(|i| i.key_pressed(Key::Escape));
        let mut done = false;
        let enter = c.input(|i| i.key_pressed(Key::Enter));
        let first = self.initial;
        self.initial = false;
        let mut next: Option<String> = Option::None;
        let shade = c.layer_painter(LayerId::background());
        shade.rect_filled(c.screen_rect(), 0, C::from_black_alpha(55));
        let layer = shade.add(Shape::Noop);
        let is_print = matches!(dialog, Print);
        let width = if is_print { 572. } else { 446. };
        let shown=Window::new(title).fade_in(false).id(Id::new(("sheet",is_print))).title_bar(false).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER,Vec2::ZERO).default_width(width).frame(Frame::window(&c.style()).fill(alpha(t.bg,if t.glass{12}else{246})).corner_radius(22)).show(c,|ui|{
 ui.set_width(width);
 ui.horizontal(|ui|{let (r,a)=ui.allocate_exact_size(Vec2::splat(22.),Sense::click());ui.painter().circle_filled(r.center(),7.,rgb(0xff6058));if a.on_hover_text("Close").clicked(){cancel=true}ui.add_space(6.);ui.heading(title);});
 ui.add_space(7.);
 if is_print{
    self.print_sheet(ui,&mut cancel);
    return
 }
 ScrollArea::vertical().id_salt(title).max_height((c.screen_rect().height()-164.).min(620.)).show(ui,|ui|{
 ui.set_min_width(435.);
 let input=|ui:&mut Ui,v:&mut String,pass:bool|{let a=ui.add(TextEdit::singleline(v).desired_width(410.).password(pass).margin(vec2(10.,8.)));if first{a.request_focus()}};
 match &dialog{

 Web(link)=>{if !cancel {done=self.web_sheet(ui,*link,first,enter,&mut cancel);}},
 Settings=>{self.settings(ui);done=primary(ui,"Done",t.accent)},
 Commands=>{input(ui,&mut self.field,false);let q=self.field.to_lowercase();
 for (s,k) in COMMANDS.iter().copied().chain(TOOLS.iter().map(|v|(*v,""))){
 if s.to_lowercase().contains(&q)&& (self.active.is_some()||matches!(s,"Open PDF"|"Open PDF from URL"|"Settings"|"New tab"|"Reopen closed"|"Search")){
 let (r,a)=ui.allocate_exact_size(vec2(413.,33.),Sense::click());
 if a.hovered()||a.has_focus(){ui.painter().rect_filled(r,13,alpha(t.accent,46));}
 crate::style::label(ui.painter(),r.left_center()+vec2(10.,0.),s,14.,t.fg);
 ui.painter().text(r.right_center()-vec2(11.,0.),Align2::RIGHT_CENTER,k,FontId::proportional(13.),t.muted);
 if a.clicked()||enter&&next.is_none(){next=Some(s.into());done=true}
 }}
 },
 Tools=>{ui.horizontal_wrapped(|ui|{for (j,s) in TOOLS.iter().enumerate(){if ui.selectable_label(self.tool==j,*s).clicked(){next=Some(s.to_string());done=true}}});ui.separator();self.palette(ui);},
 Color=>{self.palette(ui);done=primary(ui,"Done",t.accent)},
 Error(s)=>{ui.label(s);done=primary(ui,"OK",t.accent)||enter},
 Password(id,p)=>{input(ui,&mut self.field,true);if primary(ui,"Unlock",t.accent)||enter{self.busy=true;self.worker.send(*id,Job::Open(p.clone(),std::mem::take(&mut self.field),false));done=true}},
 Recover(p)=>{ui.label(name(p));ui.horizontal(|ui|{if primary(ui,"Recover a copy",t.accent){self.load(p.clone(),true);done=true}if ui.button("Open original").clicked(){platform::clear(p);self.load(p.clone(),false);done=true}});},
 Close(id)=>{ui.label("This document has unsaved edits.");ui.horizontal(|ui|{if primary(ui,"Save",t.accent){self.after_save=Some(*id);self.save(false);done=true}if ui.button("Discard edits").clicked(){self.close(*id,true);done=true}if ui.button("Cancel").clicked(){cancel=true}});},
 Organize=>{if let Some(i)=self.active{
 let n=self.tabs[i].meta.sizes.len();
 ui.label(format!("{} pages   ·   Enter pages or ranges, such as 1, 3-5",n));input(ui,&mut self.field,false);
 if let Some(v)=range(&self.field,n){
 ui.horizontal_wrapped(|ui|{if ui.button("Rotate 90°").clicked(){self.edit(Edit::Rotate(v.clone()));done=true}
 if ui.button("Duplicate").clicked(){self.edit(Edit::Duplicate(v.clone()));done=true}
 if ui.button("Add blank after").clicked(){self.edit(Edit::Blank(v[v.len()-1]+1));done=true}
 if ui.button(RichText::new("Delete").color(rgb(0xe04048))).clicked(){self.edit(Edit::Delete(v.clone()));done=true}});
 ui.horizontal(|ui|{ui.label("Move to position");ui.add(DragValue::new(&mut self.org_dest).range(1..=n+1-v.len()));if ui.button("Move").clicked(){self.edit(Edit::Move(v.clone(),self.org_dest.saturating_sub(1)));done=true}});
 ui.separator();ui.horizontal_wrapped(|ui|{
 if ui.button("Insert PDF after…").clicked(){if let Some(path)=picker().pick_file(){self.edit(Edit::Insert(v[v.len()-1]+1,path));done=true}}
 if ui.button("Extract…").clicked(){if let Some(path)=picker().save_file(){self.job(Job::Extract(v.clone(),path,false));done=true}}
 if ui.button("Split into files…").clicked(){if let Some(dir)=rfd::FileDialog::new().pick_folder(){self.job(Job::Extract(v.clone(),dir,true));done=true}}});
 ui.weak("You can also drag thumbnails to reorder pages.");
 }else{ui.label("Check the page numbers.");}
 }},
 Signature=>{done=self.signature(ui)},
 Mark(m)=>{ui.label(&m.text);ui.text_edit_multiline(&mut self.field);self.palette(ui);
 ui.horizontal(|ui|{if primary(ui,"Apply",t.accent){self.edit(Edit::Update(m.clone(),self.color,self.field.clone()));done=true}if ui.button("Delete annotation").clicked(){self.edit(Edit::Remove(m.clone()));done=true}});},
 _=>{input(ui,&mut self.field,false);
 if matches!(dialog,Replace(..)){ui.weak("Leave empty to remove this text object. The original font is retained.");}
 if matches!(dialog,Add(..)){ui.add(Slider::new(&mut self.font_size,6.0..=96.).text("Font size"));ui.color_edit_button_srgb(&mut self.color);}
 if primary(ui,"Apply",t.accent)||enter{done=true;match dialog{
 Note(page,q)=>self.edit(Edit::Mark{page,kind:1,points:vec![],rects:vec![Rect::from_min_size(q,Vec2::splat(19.))],rgb:self.color,opacity:255,width:1.,text:String::new(),note:self.field.clone()}),
 Add(page,q)=>self.edit(Edit::Text(page,q,self.field.clone(),self.font_size,self.color)),
 Replace(page,j)=>self.edit(Edit::Replace(page,j,self.field.clone())),
 Go=>if let Ok(n)=self.field.parse::<usize>(){self.jump(n.saturating_sub(1))}else{done=false},
 Zoom=>if let (Ok(z),Some(i))=(self.field.trim_end_matches('%').parse::<f32>(),self.active){if z.is_finite()&&z>0.{self.zoom(z/(100.*self.tabs[i].zoom),0)}else{done=false}}else{done=false},_=>{}
 }}
 }
 }
 });});
        if t.glass {
            if let Some(response) = shown {
                let r = crate::glass::reveal(
                    c,
                    first,
                    self.pref.reduced,
                    response.response.layer_id,
                    response.response.rect,
                );
                if !crate::glass::paint(&shade, r, 22., t.dark, crate::glass::Source::Sheet) {
                    shade.set(layer, Shape::rect_filled(r, 22, t.bg));
                }
            }
        }
        if is_print && cancel {
            if let Some(p) = &self.print.progress {
                p.cancel();
                cancel = false;
            }
        }
        if done || cancel {
            if matches!(dialog, Web(_)) {
                self.transfer = Option::None;
                self.web_error = Option::None;
            }
            if cancel {
                if matches!(dialog, Password(..) | Recover(_)) {
                    self.cancel_shell_request();
                }
                self.quit = false;
                self.after_save = Option::None
            }
            if matches!(dialog, Settings) {
                self.persist()
            }
            self.field.clear();
            if let Some(s) = next {
                self.action(&s)
            }
            c.request_repaint()
        } else {
            self.dialog = dialog
        }
    }
}
