//! Isolated optical regression test. Only aggregate colour readings leave memory.
use crate::{app::App, glass};
use eframe::egui::*;
use std::{ptr::null_mut as nil, time::Duration};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
#[derive(Default)]
pub struct Test {
    pattern: isize,
    motion: bool,
    events: Vec<(f32, u64, f32, usize)>,
    rect: Option<[i32; 4]>,
    readings: Vec<([u32; 3], [u32; 3], String)>,
}
impl Drop for Test {
    fn drop(&mut self) {
        unsafe {
            if self.pattern != 0 {
                DestroyWindow(self.pattern as HWND);
            }
        }
    }
}
impl Test {
    pub fn new(motion: bool) -> Self {
        let mut test = Self::default();
        test.motion = motion;
        test
    }

    unsafe fn pattern(&mut self, win: HWND, phase: u8, dpi: f32) {
        let mut pt = POINT { x: 0, y: 0 };
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetClientRect(win, &mut r);
        ClientToScreen(win, &mut pt);
        if self.pattern == 0 {
            self.pattern = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                "Static\0".encode_utf16().collect::<Vec<_>>().as_ptr(),
                nil(),
                WS_POPUP,
                pt.x,
                pt.y,
                r.right,
                r.bottom,
                nil(),
                nil(),
                nil(),
                nil(),
            ) as isize;
        }
        let h = self.pattern as HWND;
        if h.is_null() {
            return;
        }
        SetWindowPos(
            h,
            win,
            pt.x,
            pt.y,
            r.right,
            r.bottom,
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
        UpdateWindow(h);
        let dc = GetDC(h);
        let fill = |r: &RECT, color| {
            let b = CreateSolidBrush(color);
            FillRect(dc, r, b);
            DeleteObject(b);
        };
        fill(
            &r,
            match phase {
                0 => 0x2222ee,
                1 => 0xee2222,
                _ => 0xffffff,
            },
        );
        if phase == 2 {
            r.bottom = (20. * dpi) as i32;
            fill(&r, 0);
        }
        ReleaseDC(h, dc);
    }
}
impl App {
    pub fn check_glass(&mut self, c: &Context) {
        // Opt-in foreground gate for manual QA; no global input injection.
        if self
            .profile
            .as_ref()
            .is_some_and(|p| p.join("motion-wait").exists() && !p.join("motion-ready").exists())
        {
            self.start = std::time::Instant::now();
            c.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let t = self.start.elapsed().as_secs_f32();
        let state = self.optical.as_mut().unwrap();
        let dpi = c.pixels_per_point();
        let phase = self.snapped / 3;
        if state.motion {
            let hwnd = self.hwnd as HWND;
            // Drive only the isolated test window. No cursor or desktop input.
            if t > 0.45 && state.rect.is_none() {
                unsafe {
                    state.pattern(hwnd, 2, dpi);
                    let mut r: RECT = std::mem::zeroed();
                    GetWindowRect(hwnd, &mut r);
                    state.rect = Some([r.left, r.top, r.right - r.left, r.bottom - r.top]);
                }
            }
            if let Some([x, y, w, h]) = state.rect {
                if t > 1.1 && self.snapped == 0 {
                    // An independent clock drives the native move. The test must
                    // continue when the UI intentionally skips redundant paints.
                    self.snapped = 1;
                    let handle = self.hwnd;
                    let file = self.profile.as_ref().unwrap().join("move.json");
                    std::thread::spawn(move || unsafe {
                        let win = handle as HWND;
                        let mut times = vec![];
                        let start = std::time::Instant::now();
                        SendMessageW(win, WM_ENTERSIZEMOVE, 0, 0);
                        while start.elapsed().as_millis() < 940 {
                            let dx =
                                (48. * (start.elapsed().as_secs_f32() * 6.6).sin()).round() as i32;
                            let mut rect = RECT {
                                left: x + dx,
                                top: y,
                                right: x + dx + w,
                                bottom: y + h,
                            };
                            SendMessageW(win, WM_MOVING, 0, (&mut rect as *mut RECT) as isize);
                            let tick = std::time::Instant::now();
                            if SetWindowPos(
                                win,
                                nil(),
                                x + dx,
                                y,
                                0,
                                0,
                                SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
                            ) != 0
                            {
                                times.push((
                                    start.elapsed().as_micros() as u64,
                                    tick.elapsed().as_micros() as u64,
                                    dx,
                                ));
                            }
                            std::thread::sleep(Duration::from_millis(7));
                        }
                        SendMessageW(win, WM_EXITSIZEMOVE, 0, 0);
                        let _ = std::fs::write(file, serde_json::to_vec(&times).unwrap());
                    });
                }
                if (2.15..3.1).contains(&t) && !crate::caption::tracking() && self.snapped == 1 {
                    unsafe {
                        SendMessageW(hwnd, WM_ENTERSIZEMOVE, 0, 0);
                    }
                    self.snapped = 2;
                }
                if self.snapped == 2 {
                    let width = w + if t < 3.1 {
                        (70. * (t * 7.).cos()).round() as i32
                    } else {
                        0
                    };
                    unsafe {
                        SetWindowPos(hwnd, nil(), x, y, width, h, SWP_NOACTIVATE | SWP_NOZORDER);
                        if t >= 3.1 {
                            SendMessageW(hwnd, WM_EXITSIZEMOVE, 0, 0);
                            self.snapped = 3;
                        }
                    }
                }
                if (3.75..6.75).contains(&t) && state.pattern != 0 {
                    unsafe {
                        let win = state.pattern as HWND;
                        let dc = GetDC(win);
                        let key = ((t * 4.).sin() * 100. + 124.) as u32;
                        let b = CreateSolidBrush(0x003300 | key | ((255 - key) << 16));
                        FillRect(
                            dc,
                            &RECT {
                                left: 0,
                                top: 0,
                                right: w,
                                bottom: (69. * dpi) as i32,
                            },
                            b,
                        );
                        DeleteObject(b);
                        ReleaseDC(win, dc);
                    }
                }
                let (serial, blend) = glass::measurements();
                state
                    .events
                    .push((t, serial, blend, self.total_renders as usize));
            }
            if t > 7.1 {
                let _ = std::fs::write(
                    self.profile.as_ref().unwrap().join("status.txt"),
                    format!(
                        "{}; opaque={}; foreground={}",
                        glass::status(),
                        self.theme.opaque,
                        unsafe { GetForegroundWindow() == self.hwnd as HWND }
                    ),
                );
                let _ = std::fs::write(
                    self.profile.as_ref().unwrap().join("motion.json"),
                    serde_json::to_vec(&state.events).unwrap(),
                );
                self.allow_exit = true;
                c.send_viewport_cmd(ViewportCommand::Close);
            } else {
                c.request_repaint();
            }
            return;
        }
        if self.bench {
            if state.pattern == 0 && t > 0.35 {
                unsafe {
                    state.pattern(self.hwnd as HWND, 2, dpi);
                }
            }
            if state.pattern == 0 || t < 1.6 {
                c.request_repaint_after(Duration::from_millis(80));
                if t < 4. {
                    return;
                }
            }
            if self.snapped == 0 {
                let _ = std::fs::write(
                    self.profile.as_ref().unwrap().join("status.txt"),
                    glass::status(),
                );
                self.snapped = 2;
            }
            self.probe(c);
            return;
        }
        if t > 8. || phase >= 5 {
            let _ = std::fs::write(
                self.profile.as_ref().unwrap().join("optics.json"),
                serde_json::to_string_pretty(&state.readings).unwrap(),
            );
            self.allow_exit = true;
            c.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        match self.snapped % 3 {
            0 if t > 0.45 + phase as f32 * 1.1 => {
                if phase <= 2 {
                    unsafe {
                        state.pattern(self.hwnd as HWND, phase, dpi);
                    }
                } else if phase == 3 {
                    self.pref.refraction = 0.01
                } else {
                    self.pref.live_desktop = false
                }
                self.snapped += 1;
            }
            1 if t > 1.36 + phase as f32 * 1.1 => {
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                self.snapped += 1;
            }
            2 => {
                if let Some(img) = c.input(|i| {
                    i.events.iter().find_map(|e| {
                        if let Event::Screenshot { image, .. } = e {
                            Some(image.clone())
                        } else {
                            None
                        }
                    })
                }) {
                    let mean = |start: f32, end: f32| {
                        let mut sum = [0u32; 3];
                        let mut n = 0;
                        for y in (start * dpi) as usize..(end * dpi) as usize {
                            for x in img.width() / 2..img.width() / 2 + 48 {
                                if x >= img.width() || y >= img.height() {
                                    continue;
                                }
                                let col = img[(x, y)].to_srgba_unmultiplied();
                                for k in 0..3 {
                                    sum[k] += col[k] as u32;
                                }
                                n += 1;
                            }
                        }
                        sum.map(|s| s / n.max(1))
                    };
                    state
                        .readings
                        .push((mean(11., 16.), mean(31., 42.), glass::status().into()));
                    self.snapped += 1;
                }
            }
            _ => {}
        }
        c.request_repaint_after(Duration::from_millis(60));
    }
}
