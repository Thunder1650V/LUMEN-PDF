//! Let Windows handle title dragging, snapping, resize and restore-drag.
//! The GPU surface never has to win a pointer gesture against a child tab.
use eframe::egui::{pos2, Rect};
use std::{
    cell::RefCell,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};
static TRACKING: AtomicBool = AtomicBool::new(false);
pub fn tracking() -> bool {
    TRACKING.load(Ordering::Relaxed)
}
pub fn origin(hwnd: isize) -> [i32; 2] {
    let mut p = POINT { x: 0, y: 0 };
    unsafe {
        windows_sys::Win32::Graphics::Gdi::ClientToScreen(hwnd as _, &mut p);
    }
    [p.x, p.y]
}
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::ScreenToClient,
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
#[derive(Default)]
struct Bar {
    scale: f32,
    skip: Vec<Rect>,
    modal: bool,
    moving: bool,
    composed: bool,
    last: Option<(Instant, i32, i32)>,
}
thread_local! {static BAR:RefCell<Bar>=RefCell::new(Bar::default());}
pub fn attach(hwnd: isize) -> bool {
    unsafe { SetWindowSubclass(hwnd as _, Some(proc), 101, 0) != 0 }
}
pub fn layout(scale: f32, skip: Vec<Rect>, modal: bool) {
    BAR.with_borrow_mut(|b| {
        b.scale = scale;
        b.skip = skip;
        b.modal = modal;
    })
}
fn position(v: LPARAM) -> POINT {
    POINT {
        x: v as i16 as i32,
        y: (v >> 16) as i16 as i32,
    }
}
unsafe extern "system" fn proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_ENTERSIZEMOVE | WM_EXITSIZEMOVE => {
            TRACKING.store(msg == WM_ENTERSIZEMOVE, Ordering::Relaxed);
            BAR.with_borrow_mut(|bar| {
                bar.moving = false;
                bar.composed = false;
            });
            windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        // A move without a size change needs only one client paint. Let DWM
        // translate that surface independently of the OpenGL swap interval.
        WM_MOVING if tracking() => BAR.with_borrow_mut(|b| b.moving = true),
        WM_SIZE | WM_DPICHANGED | WM_SIZING if tracking() => BAR.with_borrow_mut(|b| {
            b.moving = false;
            b.composed = false;
        }),
        WM_PAINT if tracking() => {
            let reuse = BAR.with_borrow_mut(|b| {
                let reuse = b.moving && b.composed;
                b.composed = true;
                reuse
            });
            if reuse {
                return DefWindowProcW(hwnd, msg, w, l);
            }
        }
        WM_NCHITTEST => {
            let mut point = position(l);
            let mut size = std::mem::zeroed();
            if ScreenToClient(hwnd, &mut point) != 0 && GetClientRect(hwnd, &mut size) != 0 {
                let zoom = IsZoomed(hwnd) != 0;
                let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                let hit = BAR.with_borrow(|b| {
                    if b.scale == 0. || b.modal {
                        return HTCLIENT;
                    }
                    let p = pos2(point.x as f32 / b.scale, point.y as f32 / b.scale);
                    let right = size.right as f32 / b.scale - p.x;
                    let bottom = size.bottom as f32 / b.scale - p.y;
                    if !zoom {
                        if p.x < 10. && p.y < 10. {
                            return HTTOPLEFT;
                        }
                        if right < 10. && p.y < 10. {
                            return HTTOPRIGHT;
                        }
                        if p.x < 10. && bottom < 10. {
                            return HTBOTTOMLEFT;
                        }
                        if right < 10. && bottom < 10. {
                            return HTBOTTOMRIGHT;
                        }
                        if p.x < 5. {
                            return HTLEFT;
                        }
                        if right < 5. {
                            return HTRIGHT;
                        }
                        if p.y < 5. {
                            return HTTOP;
                        }
                        if bottom < 5. {
                            return HTBOTTOM;
                        }
                    }
                    if p.y < 64. && !ctrl && !b.skip.iter().any(|r| r.contains(p)) {
                        HTCAPTION
                    } else {
                        HTCLIENT
                    }
                });
                return hit as _;
            }
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if w == HTCAPTION as usize => {
            let pt = position(l);
            let max = GetDoubleClickTime() as u128;
            let double = BAR.with_borrow_mut(|b| {
                let prev = b.last.take();
                if msg == WM_NCLBUTTONDBLCLK
                    || prev.is_some_and(|(t, x, y)| {
                        t.elapsed().as_millis() <= max
                            && (pt.x - x).abs() <= 4
                            && (pt.y - y).abs() <= 4
                    })
                {
                    true
                } else {
                    b.last = Some((Instant::now(), pt.x, pt.y));
                    false
                }
            });
            if double {
                PostMessageW(
                    hwnd,
                    WM_SYSCOMMAND,
                    if IsZoomed(hwnd) != 0 {
                        SC_RESTORE
                    } else {
                        SC_MAXIMIZE
                    } as usize,
                    0,
                );
                return 0;
            }
        }
        WM_NCDESTROY => {
            RemoveWindowSubclass(hwnd, Some(proc), 101);
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, w, l)
}

// Exercise the hit-test chain of this window, without synthesizing desktop input.
pub fn check(hwnd: isize, scale: f32, width: f32) -> [isize; 8] {
    unsafe {
        use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
        let hit = |x: f32, y: f32| {
            let mut p = POINT {
                x: (x * scale) as _,
                y: (y * scale) as _,
            };
            ClientToScreen(hwnd as _, &mut p);
            SendMessageW(
                hwnd as _,
                WM_NCHITTEST,
                0,
                ((p.x & 65535) | ((p.y & 65535) << 16)) as _,
            )
        };
        [
            hit(353., 31.),
            hit(width - 210., 9.),
            hit(123., 31.),
            hit(33., 37.),
            hit(279., 37.),
            hit(width - 28., 37.),
            hit(width - 2., 250.),
            hit(420., 220.),
        ]
    }
}
