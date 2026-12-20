//! One GL program, two low-resolution desktop samples, and three local
//! framebuffer textures. Calls execute on eframe's single GL render thread.
use crate::app::Prefs;
#[cfg(windows)]
use crate::live::Live;
#[derive(Default)]
pub struct Field {
    pub w: usize,
    pub h: usize,
    pub bgra: Vec<u8>,
    pub serial: u64,
    pub origin: [i32; 2],
    pub step: usize,
}

pub fn tracking() -> bool {
    #[cfg(windows)]
    { crate::caption::tracking() }
    #[cfg(target_os = "linux")]
    { false }
}
use eframe::{
    egui::*,
    egui_glow::CallbackFn,
    glow::{self as gl, HasContext},
};
use std::{cell::RefCell, sync::Arc};

#[derive(Clone, Copy, PartialEq)]
pub enum Source {
    Desktop,
    Dock,
    Sheet,
    Pill,
}
#[derive(Clone, Copy, Default)]
struct Dynamics {
    pos: Pos2,
    start: f64,
    release: f64,
    down: bool,
    active: bool,
}
#[derive(Clone, Copy)]
struct Params {
    optics: [f32; 4],
    tint: f32,
    light: [f32; 2],
    press: [f32; 3],
    finish: usize,
    origin: [i32; 2],
    blend: f32,
}
struct State {
    gpu: Option<Gpu>,
    #[cfg(windows)]
    live: Option<Live>,
    frame: Option<Arc<Field>>,
    fast: bool,
    params: Params,
    motion: Dynamics,
    enabled: bool,
    clear: bool,
    #[cfg(windows)]
    arrival: f64,
    #[cfg(windows)]
    transition: f32,
}
thread_local! {static STATE:RefCell<Option<State>>=const{RefCell::new(None)};}
pub fn init(gl: Option<&gl::Context>) {
    let gpu = gl.and_then(|gl| unsafe {
        Gpu::create(gl)
            .map_err(|s| eprintln!("Glass unavailable: {s}"))
            .ok()
    });
    STATE.set(Some(State {
        gpu,
        #[cfg(windows)]
        live: None,
        frame: None,
        params: Params {
            optics: [0.; 4],
            tint: 0.,
            light: [0., 1.],
            press: [0.; 3],
            finish: 0,
            origin: [0; 2],
            blend: 1.,
        },
        fast: false,
        motion: Default::default(),
        enabled: false,
        clear: false,
        #[cfg(windows)]
        arrival: 0.,
        #[cfg(windows)]
        transition: 0.,
    }))
}
pub fn shutdown(gl: Option<&gl::Context>) {
    if let Some(state) = STATE.take() {
        if let (Some(gpu), Some(gl)) = (state.gpu, gl) {
            unsafe { gpu.destroy(gl) }
        }
    }
}
pub fn status() -> &'static str {
    STATE.with_borrow(|s| match s.as_ref() {
        None => "Glass renderer off",
        Some(s) if s.gpu.is_none() => "Using the compatibility renderer",
        #[cfg(target_os="linux")]
        _ => "Live refraction over the document",
        #[cfg(windows)]
        Some(s) if s.frame.is_some() => "Live desktop refraction is active",
        #[cfg(windows)]
        Some(s) if s.live.is_some() => "Windows blur while the desktop is unavailable",
        #[cfg(windows)]
        _ => "Windows blur only",
    })
}
pub fn begin(
    ctx: &Context,
    hwnd: isize,
    p: &Prefs,
    side: bool,
    reader: bool,
    allow_capture: bool,
    g: Option<&gl::Context>,
) {
    let active = STATE.with_borrow(Option::is_some);
    if p.reduced_graphics() || p.material != 0 {
        if active {
            shutdown(g);
        }
        return;
    }
    if !active {
        init(g);
    }
    let now = ctx.input(|i| i.time);
    let (pointer, press, held) = ctx.input(|i| {
        (
            i.pointer.hover_pos(),
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
        )
    });
    let screen = ctx.screen_rect();
    #[cfg(target_os="linux")]
    let _ = (hwnd, side, reader);
    #[cfg(windows)]
    let dpi = ctx.pixels_per_point();
    let mut transition_due = false;
    let animate = STATE.with_borrow_mut(|s| {
        let Some(s) = s.as_mut() else { return false };
        s.fast = tracking() && allow_capture;
        s.enabled = p.material == 0 && s.gpu.is_some();
        #[cfg(target_os="linux")]
        let (blend, origin, transitioning) = (1., [0;2], false);
        #[cfg(windows)]
        let (blend, origin, transitioning) = {
        let mut blend = 1.;
        let mut origin = [0; 2];
        let mut transitioning = false;
        if s.enabled && p.live_desktop && allow_capture && p.refraction > 0. {
            let service = s.live.get_or_insert_with(|| Live::new(hwnd, ctx.clone()));
            let left = if side {
                p.sidebar.min((screen.width() - 495.).max(180.)) + 28.
            } else {
                0.
            };
            service.layout(
                (left * dpi) as _,
                (88. * dpi) as _,
                if reader { (78. * dpi) as _ } else { 0 },
            );
            s.fast = service.tracking() || crate::caption::tracking();
            origin = crate::caption::origin(hwnd);
            let frame = service.current();
            if let Some(b) = &frame {
                if let Some(a) = &s.frame {
                    if a.serial != b.serial {
                        let same =
                            a.origin == b.origin && a.w == b.w && a.h == b.h && a.step == b.step;
                        s.transition = if same {
                            ((now - s.arrival) as f32 * 0.78).clamp(0.024, 0.065)
                        } else {
                            0.
                        };
                        s.arrival = now;
                    }
                } else {
                    s.arrival = now;
                    s.transition = 0.;
                }
                if !p.reduced
                    && s.transition > 0.
                    && origin == b.origin
                    && !crate::caption::tracking()
                {
                    blend = ((now - s.arrival) as f32 / s.transition + 0.18).clamp(0., 1.);
                    transitioning = blend < 1.;
                }
            }
            if frame.is_none() && s.frame.is_some() {
                s.clear = true
            }
            s.frame = frame;
        } else {
            s.live = None;
            if s.frame.take().is_some() {
                s.clear = true
            }
        }
        (blend, origin, transitioning)
        };
        if s.clear {
            if let (Some(gpu), Some(g)) = (&mut s.gpu, g) {
                unsafe {
                    for slot in [0, 4] {
                        g.bind_texture(gl::TEXTURE_2D, Some(gpu.tex[slot]));
                        g.tex_image_2d(
                            gl::TEXTURE_2D,
                            0,
                            gl::RGBA8 as _,
                            1,
                            1,
                            0,
                            gl::RGBA,
                            gl::UNSIGNED_BYTE,
                            gl::PixelUnpackData::Slice(None),
                        );
                        g.bind_texture(gl::TEXTURE_2D, None);
                        gpu.sizes[slot] = (0, 0);
                    }
                    gpu.serial = 0;
                }
            }
            s.clear = false;
        }
        if !s.enabled {
            return false;
        }
        let m = &mut s.motion;
        if p.reduced || s.fast {
            m.active = false
        } else if press {
            if let Some(pos) = pointer {
                *m = Dynamics {
                    pos,
                    start: now,
                    release: 0.,
                    down: true,
                    active: true,
                }
            }
        }
        if m.down && !held {
            m.release = now;
            m.down = false
        }
        let mut strength = 0.;
        let mut repaint = false;
        if m.active {
            let elapsed = (now - m.start) as f32;
            let age = (now - m.release) as f32;
            if m.down {
                strength = 1. - (-elapsed * 34.).exp();
                repaint = elapsed < 0.15;
            } else if age < 0.34 {
                strength = (-age * 14.).exp() * (age * 27.).cos();
                repaint = true
            } else {
                m.active = false
            }
        }
        let light = if !p.reduced {
            pointer
                .map(|q| {
                    ((q - screen.center()) / screen.size() * 0.9 + vec2(-0.62, -0.88)).normalized()
                })
                .unwrap_or(vec2(-0.57, -0.82))
        } else {
            vec2(-0.57, -0.82)
        };
        let (bend, band, blur, split, base) = match p.finish {
            1 => (18., 14., 1.4, 0.12, 0.14),
            2 => (32., 23., 2.1, 0.09, 0.26),
            _ => (24., 18., 0.75, 0.19, 0.035),
        };
        s.params = Params {
            optics: [
                bend * (p.refraction / 14.).clamp(0., 1.8),
                band,
                blur,
                split,
            ],
            tint: (base + (p.tint as f32 - 134.) / 275.).clamp(0., 0.75),
            light: [light.x, light.y],
            press: [m.pos.x, m.pos.y, strength],
            finish: p.finish,
            origin,
            blend,
        };
        if transitioning && !repaint {
            // Let native input and wheel glides run at full speed. When only
            // the wallpaper moves there is no need to drive a 144 Hz monitor.
            transition_due = true;
        }
        repaint
    });
    if animate {
        ctx.request_repaint()
    } else if transition_due {
        ctx.request_repaint_after(std::time::Duration::from_millis(18));
    }
}
pub fn paint(p: &Painter, r: Rect, rad: f32, dark: bool, source: Source) -> bool {
    if !r.is_positive() || !p.clip_rect().intersects(r) {
        return false;
    }
    // During native size/move, DWM can move an already composed window
    // without waiting for a swap or a new desktop image from this process.
    if STATE.with_borrow(|s| s.as_ref().is_some_and(|s| s.fast && s.enabled)) {
        if source == Source::Pill {
            return false;
        }
        // Use one translucent primitive per control while tracking. Avoid both
        // desktop capture and framebuffer copies on the window message path.
        let a = match source {
            Source::Desktop => 68,
            Source::Sheet => 175,
            _ => 136,
        };
        let tint = if dark {
            Color32::from_rgba_unmultiplied(25, 28, 36, a)
        } else {
            Color32::from_white_alpha(a)
        };
        p.rect_filled(r, rad, tint);
        p.rect_stroke(
            r,
            rad,
            Stroke::new(0.8_f32, Color32::from_white_alpha(70)),
            StrokeKind::Inside,
        );
        return true;
    }
    let Some(mut params) = STATE.with_borrow(|s| {
        s.as_ref()
            .filter(|s| s.enabled && (source != Source::Desktop || s.frame.is_some()))
            .map(|s| s.params)
    }) else {
        return false;
    };
    params.press[0] -= r.left();
    params.press[1] -= r.top();
    let mut tint = params.tint;
    if source == Source::Pill {
        tint = 0.;
        params.optics[0] *= 0.36;
        params.optics[2] = 0.65;
    } else if source == Source::Sheet {
        // The Linux print sheet often overlaps high-contrast page text.
        tint = if cfg!(target_os = "linux") {
            (tint + 0.72).clamp(0.76, 0.92)
        } else {
            (tint + 0.22).clamp(0.22, 0.74)
        };
    } else if source == Source::Dock {
        tint = (tint + 0.035).clamp(0.04, 0.58);
        params.optics[0] *= 0.76;
        params.optics[3] *= 0.65;
    }
    let face = [
        dark as u8 as f32,
        tint,
        source as usize as f32,
        if params.finish == 2 { 0.88 } else { 1. },
    ];
    let cb = CallbackFn::new(move |info, renderer| {
        STATE.with_borrow_mut(|s| {
            if let Some(st) = s {
                if let Some(gpu) = &mut st.gpu {
                    unsafe {
                        gpu.draw(
                            renderer.gl(),
                            info,
                            source,
                            st.frame.as_deref(),
                            params,
                            face,
                            rad,
                        );
                    }
                }
            }
        })
    });
    p.add(Shape::Callback(PaintCallback {
        rect: r,
        callback: Arc::new(cb),
    }));
    true
}
struct Gpu {
    program: gl::Program,
    vao: gl::VertexArray,
    tex: [gl::Texture; 5],
    sizes: [(i32, i32); 5],
    serial: u64,
    uniforms: [Option<gl::UniformLocation>; 8],
}
const VERT: &str = r#"#version 140
out vec2 uv;
void main(){
    vec2 pt=vec2(gl_VertexID==1?2.:0.,gl_VertexID==2?2.:0.);
    gl_Position=vec4(pt*2.-1.,0.,1.);
    uv=vec2(pt.x,1.-pt.y);
}"#;
impl Gpu {
    unsafe fn create(g: &gl::Context) -> Result<Self, String> {
        let program = g.create_program()?;
        for (kind, src) in [
            (gl::VERTEX_SHADER, VERT),
            (gl::FRAGMENT_SHADER, include_str!("glass.frag")),
        ] {
            let shader = g.create_shader(kind)?;
            g.shader_source(shader, src);
            g.compile_shader(shader);
            if !g.get_shader_compile_status(shader) {
                let log = g.get_shader_info_log(shader);
                g.delete_shader(shader);
                g.delete_program(program);
                return Err(log);
            }
            g.attach_shader(program, shader);
            g.delete_shader(shader);
        }
        g.link_program(program);
        if !g.get_program_link_status(program) {
            let log = g.get_program_info_log(program);
            g.delete_program(program);
            return Err(log);
        }
        let uniforms = [
            "box", "region", "optics", "face", "touch", "light", "previous", "blend",
        ]
        .map(|s| g.get_uniform_location(program, s));
        let vao = g.create_vertex_array()?;
        let tex = [
            g.create_texture()?,
            g.create_texture()?,
            g.create_texture()?,
            g.create_texture()?,
            g.create_texture()?,
        ];
        for id in tex {
            g.bind_texture(gl::TEXTURE_2D, Some(id));
            for (k, v) in [
                (gl::TEXTURE_MIN_FILTER, gl::LINEAR),
                (gl::TEXTURE_MAG_FILTER, gl::LINEAR),
                (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE),
                (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE),
            ] {
                g.tex_parameter_i32(gl::TEXTURE_2D, k, v as _);
            }
        }
        g.bind_texture(gl::TEXTURE_2D, None);
        Ok(Self {
            program,
            vao,
            tex,
            sizes: [(0, 0); 5],
            serial: 0,
            uniforms,
        })
    }
    unsafe fn destroy(self, g: &gl::Context) {
        for t in self.tex {
            g.delete_texture(t)
        }
        g.delete_program(self.program);
        g.delete_vertex_array(self.vao);
    }
    unsafe fn draw(
        &mut self,
        g: &gl::Context,
        info: PaintCallbackInfo,
        source: Source,
        data: Option<&Field>,
        params: Params,
        face: [f32; 4],
        rad: f32,
    ) {
        let view = info.viewport_in_pixels();
        let (x, y, w, h) = (
            view.left_px,
            view.from_bottom_px,
            view.width_px,
            view.height_px,
        );
        if w < 1 || h < 1 {
            return;
        }
        let n = source as usize;
        let target = gl::TEXTURE_2D;
        g.active_texture(gl::TEXTURE0);
        if source == Source::Desktop && data.is_some_and(|d| d.serial != self.serial) {
            self.tex.swap(0, 4);
            self.sizes.swap(0, 4);
        }
        g.bind_texture(target, Some(self.tex[n]));
        let region = if source == Source::Desktop {
            let Some(data) = data else { return };
            let (tw, th) = (data.w as i32, data.h as i32);
            if self.serial != data.serial || self.sizes[0] != (tw, th) {
                let bytes = gl::PixelUnpackData::Slice(Some(&data.bgra));
                if self.sizes[0] != (tw, th) {
                    g.tex_image_2d(
                        target,
                        0,
                        gl::RGBA8 as _,
                        tw,
                        th,
                        0,
                        gl::BGRA,
                        gl::UNSIGNED_BYTE,
                        bytes,
                    );
                    self.sizes[0] = (tw, th)
                } else {
                    g.tex_sub_image_2d(target, 0, 0, 0, tw, th, gl::BGRA, gl::UNSIGNED_BYTE, bytes)
                }
                self.serial = data.serial;
            }
            // Convert each physical fragment to a screen point in the captured
            // sample. During native dragging only this mapping changes.
            let step = data.step as f32;
            let (sw, sh) = (tw as f32 * step, th as f32 * step);
            let top = info.screen_size_px[1] as i32 - y - h;
            let correction = step * 0.25 - 0.5;
            [
                (params.origin[0] - data.origin[0] + x) as f32 / sw + correction / sw,
                (params.origin[1] - data.origin[1] + top) as f32 / sh + correction / sh,
                w as f32 / sw,
                h as f32 / sh,
            ]
        } else {
            // Copy only the pixels covered by the dock or sheet, entirely on the GPU.
            if self.sizes[n] != (w, h) {
                g.tex_image_2d(
                    target,
                    0,
                    gl::RGBA8 as _,
                    w,
                    h,
                    0,
                    gl::RGBA,
                    gl::UNSIGNED_BYTE,
                    gl::PixelUnpackData::Slice(None),
                );
                self.sizes[n] = (w, h);
            }
            g.copy_tex_sub_image_2d(target, 0, 0, 0, x, y, w, h);
            [0., 1., 1., -1.]
        };
        g.use_program(Some(self.program));
        g.bind_vertex_array(Some(self.vao));
        let size = info.viewport.size();
        for (i, v) in [
            [size.x, size.y, rad, info.pixels_per_point],
            region,
            params.optics,
            face,
            [params.press[0], params.press[1], params.press[2], 62.],
        ]
        .iter()
        .enumerate()
        {
            g.uniform_4_f32_slice(self.uniforms[i].as_ref(), v);
        }
        g.uniform_2_f32_slice(self.uniforms[5].as_ref(), &params.light);
        let pair = source == Source::Desktop && params.blend < 1. && self.sizes[0] == self.sizes[4];
        g.uniform_1_i32(self.uniforms[6].as_ref(), 1);
        g.uniform_1_f32(
            self.uniforms[7].as_ref(),
            if pair { params.blend } else { 1. },
        );
        if pair {
            g.active_texture(gl::TEXTURE1);
            g.bind_texture(target, Some(self.tex[4]));
        }
        g.draw_arrays(gl::TRIANGLES, 0, 3);
        if pair {
            g.bind_texture(target, None);
            g.active_texture(gl::TEXTURE0);
        }
        g.bind_vertex_array(None);
        g.bind_texture(target, None);
    }
}

#[derive(Clone, Copy)]
struct Spring {
    from: Rect,
    to: Rect,
    start: f64,
}
fn settle(t: f32) -> f32 {
    let t = t.max(0.) * 15.;
    1. - (-t).exp() * (t.cos() + t.sin())
}
impl Spring {
    fn value(self, now: f64) -> Rect {
        let t = (now - self.start) as f32;
        if t >= 0.43 {
            return self.to;
        }
        let delta = self.to.center().x - self.from.center().x;
        let front = settle(t * 1.25);
        let back = settle(t * 0.83);
        let progress = (front + back) * 0.5;
        let x =
            self.from.center().x + (progress * delta).clamp(delta.min(0.) - 2., delta.max(0.) + 2.);
        let size = self.from.size() + (self.to.size() - self.from.size()) * progress;
        let pull = ((front - back) * delta.abs()).clamp(-size.x * 0.1, size.x.min(44.));
        Rect::from_center_size(
            pos2(x, self.to.center().y),
            vec2(size.x + pull, size.y * (1. - 0.16 * pull / size.x.max(1.))),
        )
    }
}
// Restart from the visible lens on rapid changes. Layout and hit targets stay fixed.
pub fn lens(ctx: &Context, key: &str, target: Rect, still: bool) -> Rect {
    if still {
        return target;
    }
    let now = ctx.input(|i| i.time);
    let id = Id::new(key);
    let motion = ctx.data_mut(|d| {
        let mut m = d.get_temp::<Spring>(id).unwrap_or(Spring {
            from: target,
            to: target,
            start: now,
        });
        if (m.to.center().y - target.center().y).abs() > 0.5 || m.to.size() != target.size() {
            m = Spring {
                from: target,
                to: target,
                start: now,
            };
        } else if m.to != target {
            m = Spring {
                from: m.value(now),
                to: target,
                start: now,
            };
        }
        d.insert_temp(id, m);
        m
    });
    if motion.from != motion.to && now - motion.start < 0.43 {
        ctx.request_repaint();
    }
    motion.value(now)
}
pub fn reveal(ctx: &Context, first: bool, still: bool, layer: LayerId, r: Rect) -> Rect {
    let now = ctx.input(|i| i.time);
    let id = Id::new("sheet-open");
    let start = ctx.data_mut(|d| {
        if first {
            d.insert_temp(id, now);
        }
        d.get_temp::<f64>(id).unwrap_or(now - 1.)
    });
    if still || now - start >= 0.36 {
        return r;
    }
    let scale = 0.94 + 0.06 * settle((now - start) as f32 * 1.2);
    let tr = emath::TSTransform::new(r.center().to_vec2() * (1. - scale), scale);
    ctx.transform_layer_shapes(layer, tr);
    ctx.request_repaint();
    tr * r
}

#[cfg(windows)]
pub fn measurements() -> (u64, f32) {
    STATE.with_borrow(|s| {
        s.as_ref()
            .map(|s| (s.frame.as_ref().map_or(0, |f| f.serial), s.params.blend))
            .unwrap_or((0, 1.))
    })
}
