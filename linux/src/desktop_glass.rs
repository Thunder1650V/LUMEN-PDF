//! Optional compositor effects. Only rounded rectangles and optical strength cross the socket.
use crate::app::Prefs;
use eframe::egui::{Context, Rect};
use std::{
    cell::RefCell, env, io::Read, net::Shutdown, os::fd::AsRawFd, os::unix::net::UnixStream,
    path::PathBuf, sync::mpsc, sync::OnceLock, thread, time::Duration,
};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Desktop {
    Kde,
    Gnome,
    Hyprland,
    Other,
}

impl Desktop {
    fn detect(names: &str, kde: bool, hypr: bool) -> Self {
        for name in names.split(':') {
            if name.eq_ignore_ascii_case("Hyprland") {
                return Self::Hyprland;
            }
            if name.eq_ignore_ascii_case("GNOME") {
                return Self::Gnome;
            }
            if name.eq_ignore_ascii_case("KDE") {
                return Self::Kde;
            }
        }
        if names.is_empty() && hypr {
            Self::Hyprland
        } else if names.is_empty() && kde {
            Self::Kde
        } else {
            Self::Other
        }
    }

    fn socket(self) -> &'static str {
        match self {
            Self::Kde => "lumen-pdf-kwin-v1",
            Self::Gnome => "lumen-pdf-gnome-v1",
            Self::Hyprland => "lumen-pdf-hyprland-v1",
            Self::Other => "",
        }
    }

    fn opted_in(self, p: &Prefs) -> bool {
        match self {
            Self::Kde => p.kwin_glass,
            Self::Gnome => p.gnome_glass,
            Self::Hyprland => p.hyprland_glass,
            Self::Other => false,
        }
    }

    fn enabled(self, p: &Prefs) -> bool {
        self.opted_in(p) && !p.reduced_graphics() && p.material == 0 && p.refraction > 0.
    }
}

fn desktop() -> Desktop {
    static DESKTOP: OnceLock<Desktop> = OnceLock::new();
    *DESKTOP.get_or_init(|| {
        Desktop::detect(
            &env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
            env::var_os("KDE_FULL_SESSION").is_some(),
            env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some(),
        )
    })
}

pub fn candidate() -> bool {
    desktop() != Desktop::Other
}

pub fn setting(p: &mut Prefs) -> Option<(&'static str, &mut bool)> {
    match desktop() {
        Desktop::Kde => Some(("Live desktop refraction (KDE Plasma)", &mut p.kwin_glass)),
        Desktop::Gnome => Some(("Live desktop refraction (GNOME)", &mut p.gnome_glass)),
        Desktop::Hyprland => Some(("Live desktop refraction (Hyprland)", &mut p.hyprland_glass)),
        Desktop::Other => None,
    }
}

#[derive(Default, PartialEq, serde::Serialize)]
struct Layout {
    width: f32,
    height: f32,
    bend: f32,
    panes: Vec<[f32; 5]>,
}

struct Link(UnixStream);
impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

#[derive(Default)]
struct Session {
    events: Option<mpsc::Receiver<Option<Link>>>,
    link: Option<Link>,
    current: Layout,
    sent: Option<Layout>,
    failed: bool,
}
thread_local! {static SESSION: RefCell<Session> = RefCell::default();}

fn connect(ctx: Context) -> mpsc::Receiver<Option<Link>> {
    let (tx, rx) = mpsc::channel();
    // Never wait on the compositor on the UI thread. A blocked read sleeps until
    // the effect unloads, the socket breaks or Link is dropped on a mode change.
    let _ = thread::Builder::new()
        .name("desktop-glass".into())
        .spawn(move || {
            let open = || -> Option<UnixStream> {
                let dir = PathBuf::from(env::var_os("XDG_RUNTIME_DIR")?);
                if !dir.is_absolute() {
                    return None;
                }
                let mut socket = UnixStream::connect(dir.join(desktop().socket())).ok()?;
                socket.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
                let mut ack = [0; 3];
                socket.read_exact(&mut ack).ok()?;
                if &ack != b"OK\n" {
                    return None;
                }
                socket.set_read_timeout(None).ok()?;
                let link = Link(socket.try_clone().ok()?);
                tx.send(Some(link)).ok()?;
                ctx.request_repaint();
                Some(socket)
            };
            if let Some(mut socket) = open() {
                let _ = socket.read(&mut [0]);
            }
            if tx.send(None).is_ok() {
                ctx.request_repaint();
            }
        });
    rx
}

pub fn begin(ctx: &Context, p: &Prefs) -> bool {
    SESSION.with_borrow_mut(|s| {
        if !desktop().enabled(p) {
            if s.events.is_some() || s.failed {
                *s = Session::default();
            }
            return false;
        }
        if s.failed {
            return false;
        }
        let events = s.events.get_or_insert_with(|| connect(ctx.clone()));
        loop {
            match events.try_recv() {
                Ok(Some(link)) => s.link = Some(link),
                Err(mpsc::TryRecvError::Empty) => break,
                _ => {
                    *s = Session {
                        failed: true,
                        ..Default::default()
                    };
                    return false;
                }
            }
        }
        s.current.panes.clear();
        s.link.is_some()
    })
}

pub fn pane(r: Rect, radius: u8) {
    SESSION.with_borrow_mut(|s| {
        if r.is_positive() && r.is_finite() && s.current.panes.len() < 5 {
            s.current
                .panes
                .push([r.left(), r.top(), r.width(), r.height(), radius.into()]);
        }
    });
}

pub fn end(ctx: &Context, p: &Prefs) {
    SESSION.with_borrow_mut(|s| {
        let Some(link) = &s.link else { return };
        let rect = ctx.screen_rect();
        s.current.width = rect.width();
        s.current.height = rect.height();
        s.current.bend = p.refraction.clamp(0., 24.);
        if s.sent.as_ref() == Some(&s.current) {
            return;
        }
        let Ok(mut data) = serde_json::to_vec(&s.current) else {
            return;
        };
        data.push(b'\n');
        // One bounded nonblocking write. A truncated record must never be reused.
        let n = unsafe {
            libc::send(
                link.0.as_raw_fd(),
                data.as_ptr().cast(),
                data.len(),
                libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL,
            )
        };
        if n != data.len() as isize {
            *s = Session {
                failed: true,
                ..Default::default()
            };
            ctx.request_repaint();
        } else {
            s.sent = Some(std::mem::take(&mut s.current));
        }
    });
}

pub fn status(p: &Prefs) -> &'static str {
    if p.reduced_graphics() {
        return "Choose Full to use live glass.";
    }
    if p.refraction <= 0. {
        return "Raise Edge refraction to activate live glass.";
    }
    SESSION.with_borrow(|s| {
        if s.failed {
            match desktop() {
                Desktop::Kde => {
                    "Enable LUMEN Glass in KDE Desktop Effects, then toggle here to retry."
                }
                Desktop::Gnome => {
                    "Enable the LUMEN Glass GNOME extension, then toggle here to retry."
                }
                Desktop::Hyprland => {
                    "Load the LUMEN Glass Hyprland plugin, then toggle here to retry."
                }
                Desktop::Other => "Desktop glass unavailable.",
            }
        } else if s.link.is_some() {
            "Live · desktop pixels stay in the compositor"
        } else {
            "Connecting to the compositor…"
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::performance::{ECO, FULL, LITE};
    #[test]
    fn unchanged_geometry_does_not_stream_frames() {
        use eframe::egui::{pos2, vec2};
        let (stream, mut peer) = UnixStream::pair().unwrap();
        peer.set_nonblocking(true).unwrap();
        let ctx = Context::default();
        let p = Prefs::default();
        SESSION.with_borrow_mut(|s| s.link = Some(Link(stream)));
        let frame = |x| {
            pane(Rect::from_min_size(pos2(x, 10.), vec2(350., 54.)), 27);
            end(&ctx, &p);
            SESSION.with_borrow_mut(|s| s.current.panes.clear());
        };
        let mut buf = [0; 1024];
        frame(25.);
        let n = peer.read(&mut buf).unwrap();
        let msg: serde_json::Value = serde_json::from_slice(&buf[..n]).unwrap();
        assert_eq!(msg.as_object().unwrap().len(), 4);
        assert_eq!(
            msg["panes"][0],
            serde_json::json!([25.0, 10.0, 350.0, 54.0, 27.0])
        );
        frame(25.);
        assert_eq!(
            peer.read(&mut buf).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        frame(120.);
        assert!(peer.read(&mut buf).unwrap() > 0);
        drop(peer);
        frame(150.);
        SESSION.with_borrow_mut(|s| {
            assert!(s.failed && s.link.is_none());
            *s = Session::default();
        });
    }

    #[test]
    fn desktops_do_not_share_permission_or_sockets() {
        use Desktop::*;
        assert_eq!(Desktop::detect("ubuntu:GNOME", false, false), Gnome);
        assert_eq!(Desktop::detect("Hyprland", false, false), Hyprland);
        assert_eq!(Desktop::detect("KDE", false, false), Kde);
        assert_eq!(Desktop::detect("XFCE", true, true), Other);
        let mut p: Prefs = serde_json::from_str(r#"{"kwin_glass":true}"#).unwrap();
        p.performance = FULL;
        p.material = 0;
        for d in [Gnome, Hyprland] {
            assert!(!d.enabled(&p));
            assert_ne!(d.socket(), Kde.socket());
            p.gnome_glass = d == Gnome;
            p.hyprland_glass = d == Hyprland;
            assert!(d.enabled(&p));
            for mode in [LITE, ECO] {
                p.launch_mode = Some(mode);
                assert!(!d.enabled(&p));
            }
            p.launch_mode = None;
        }
        assert_ne!(Gnome.socket(), Hyprland.socket());
        assert!(!Other.enabled(&p));
    }

    #[test]
    fn existing_settings_do_not_authorize_desktop_glass() {
        let mut p: Prefs = serde_json::from_str(r#"{"live_desktop":true}"#).unwrap();
        p.performance = FULL;
        p.material = 0;
        assert!(!Desktop::Kde.enabled(&p));
        p.kwin_glass = true;
        assert!(Desktop::Kde.enabled(&p));
        for mode in [LITE, ECO] {
            p.launch_mode = Some(mode);
            assert!(!Desktop::Kde.enabled(&p));
        }
        p.launch_mode = None;
        p.material = 3;
        assert!(!Desktop::Kde.enabled(&p));
        p.material = 0;
        p.refraction = 0.;
        assert!(!Desktop::Kde.enabled(&p));
    }
}
