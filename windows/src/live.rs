//! The magnifier filter technique is adapted from pyglass (licenses/PYGLASS-MIT.txt).
//! Only this control excludes Lumen. System screenshots and sharing are unaffected.
//! Native capture, downsampling, change detection and pacing all stay off the UI thread.
use eframe::egui::Context;
use std::{
    cell::{Cell, RefCell},
    mem::zeroed,
    ptr::null_mut as nil,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::*},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    UI::{Accessibility::*, Magnification::*, WindowsAndMessaging::*},
};

use crate::glass::Field;
#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    tracking: AtomicBool,
    // Three distances in physical pixels delineate the transparent chrome.
    left: AtomicUsize,
    top: AtomicUsize,
    bottom: AtomicUsize,
    frame: Mutex<Option<Arc<Field>>>,
}
pub struct Live(Arc<Shared>);
impl Live {
    pub fn new(hwnd: isize, ctx: Context) -> Self {
        let shared = Arc::new(Shared::default());
        let state = shared.clone();
        let _ = std::thread::Builder::new()
            .name("Lumen glass".into())
            .spawn(move || unsafe { run(hwnd as HWND, state, ctx) });
        Self(shared)
    }
    pub fn layout(&self, left: usize, top: usize, bottom: usize) {
        self.0.left.store(left, Relaxed);
        self.0.bottom.store(bottom, Relaxed);
        self.0.top.store(top, Release);
    }
    pub fn tracking(&self) -> bool {
        self.0.tracking.load(Acquire)
    }
    pub fn current(&self) -> Option<Arc<Field>> {
        self.0.frame.lock().ok()?.clone()
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        self.0.stop.store(true, Release);
    }
}
struct Sample {
    width: usize,
    height: usize,
    step: usize,
    left: usize,
    top: usize,
    bottom: usize,
    out: Vec<u8>,
    received: bool,
}
thread_local! {
    static SAMPLE:RefCell<Option<Sample>>=const{RefCell::new(None)};
    static DRAG:Cell<isize>=const{Cell::new(0)};
    static MOVED:Cell<bool>=const{Cell::new(false)};
}
unsafe extern "system" fn reduce(
    _: HWND,
    src: *mut std::ffi::c_void,
    h: MAGIMAGEHEADER,
    _: *mut std::ffi::c_void,
    _: MAGIMAGEHEADER,
    _: RECT,
    _: RECT,
    _: HRGN,
) -> i32 {
    SAMPLE.with_borrow_mut(|s| {
        let Some(s) = s else { return 0 };
        if src.is_null()
            || s.width != h.width as usize
            || s.height != h.height as usize
            || (h.stride as usize) < s.width * 4
            || h.offset as usize + h.stride as usize * s.height > h.cbSize
        {
            return 0;
        }
        let stride = h.stride as usize;
        let buf = src.cast::<u8>().add(h.offset as usize);
        let step = s.step;
        let half = step / 2;
        let w = s.width / step;
        // Four taps, BGRA8, no full-size copy. Ignore the reading canvas and library.
        for j in 0..s.height / step {
            let y = j * step;
            let row = buf.add(y * stride);
            let cols = if y < s.top || y + s.bottom >= s.height {
                w
            } else {
                w.min(s.left / step)
            };
            for x in 0..cols {
                let a = row.add(x * step * 4);
                let read = |offset| std::ptr::read_unaligned(a.add(offset) as *const u32);
                let (v1, v2, v3, v4) = (
                    read(0),
                    read(half * 4),
                    read(half * stride),
                    read(half * (stride + 4)),
                );
                let sum = |m: u32| (((v1 & m) + (v2 & m) + (v3 & m) + (v4 & m)) >> 2) & m;
                let color = 0xff000000 | sum(0xff00ff) | sum(0xff00);
                std::ptr::write_unaligned(
                    s.out.as_mut_ptr().add((j * w + x) * 4).cast::<u32>(),
                    color,
                );
            }
        }
        s.received = true;
        1
    })
}
unsafe extern "system" fn moved(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    obj: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if event == EVENT_SYSTEM_MOVESIZEEND {
        DRAG.set(0);
        MOVED.set(true);
        return;
    }
    if event == EVENT_SYSTEM_MOVESIZESTART {
        DRAG.set(hwnd as isize);
        return;
    }
    if !hwnd.is_null()
        && obj == 0
        && child == 0
        && IsWindowVisible(hwnd) != 0
        && GetAncestor(hwnd, GA_ROOT) == hwnd
    {
        MOVED.set(true)
    }
}
struct Filter {
    host: HWND,
    control: HWND,
    size: (usize, usize),
    excluded: Vec<HWND>,
    reason: &'static str,
}
impl Drop for Filter {
    fn drop(&mut self) {
        unsafe {
            if !self.control.is_null() {
                MagSetImageScalingCallback(self.control, None);
            }
            if !self.host.is_null() {
                DestroyWindow(self.host);
            }
            MagUninitialize();
        }
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn visible(window: HWND) -> bool {
    let mut cloaked = 0u32;
    IsWindowVisible(window) != 0
        && IsIconic(window) == 0
        && (DwmGetWindowAttribute(window, 14, (&mut cloaked as *mut u32).cast(), 4) != 0
            || cloaked == 0)
}
impl Filter {
    unsafe fn create() -> Option<Self> {
        if MagInitialize() == 0 {
            return None;
        }
        let mut f = Self {
            host: nil(),
            control: nil(),
            size: (0, 0),
            excluded: Vec::new(),
            reason: "starting",
        };
        f.host = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
            wide("Static").as_ptr(),
            nil(),
            WS_POPUP,
            0,
            0,
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
            nil(),
            nil(),
            nil(),
            nil(),
        );
        if f.host.is_null() {
            return None;
        }
        SetLayeredWindowAttributes(f.host, 0, 1, LWA_ALPHA);
        f.control = CreateWindowExW(
            0,
            wide("Magnifier").as_ptr(),
            nil(),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            1,
            1,
            f.host,
            nil(),
            nil(),
            nil(),
        );
        if f.control.is_null() || MagSetImageScalingCallback(f.control, Some(reduce)) == 0 {
            return None;
        }
        Some(f)
    }
    unsafe fn capture(
        &mut self,
        hwnd: HWND,
        state: &Shared,
        buffer: &mut Vec<u8>,
    ) -> Option<(usize, usize, [i32; 2], usize)> {
        self.reason = "not visible";
        if !visible(hwnd) {
            return None;
        }
        let mut b: RECT = zeroed();
        let mut pt: POINT = zeroed();
        self.reason = "client bounds unavailable";
        if GetClientRect(hwnd, &mut b) == 0 || ClientToScreen(hwnd, &mut pt) == 0 {
            return None;
        }
        let (width, height) = (b.right as usize, b.bottom as usize);
        self.reason = "unsupported dimensions";
        if !(16..=10000).contains(&width)
            || !(16..=10000).contains(&height)
            || width * height > 36_000_000
        {
            return None;
        }
        b.left = pt.x;
        b.top = pt.y;
        b.right += pt.x;
        b.bottom += pt.y;
        let mut excluded = vec![hwnd];
        let mut next = hwnd;
        self.reason = "window list overflow";
        for _ in 0..256 {
            next = GetWindow(next, GW_HWNDPREV);
            if next.is_null() {
                break;
            }
            if next == hwnd || excluded.len() > 120 {
                return None;
            }
            if IsWindowVisible(next) == 0 {
                continue;
            }
            let mut r: RECT = zeroed();
            if GetWindowRect(next, &mut r) == 0
                || r.right <= b.left
                || r.bottom <= b.top
                || r.left >= b.right
                || r.top >= b.bottom
            {
                continue;
            }
            if !visible(next) {
                continue;
            }
            if r.left <= b.left
                && r.top <= b.top
                && r.right >= b.right
                && r.bottom >= b.bottom
                // Full-size no-activate overlays can have opaque window styles
                // despite transparent composition. Keep the active viewer's
                // sample alive; the filter excludes these surfaces below.
                && GetForegroundWindow() != hwnd
                && GetWindowLongW(next, GWL_EXSTYLE) as u32 & (WS_EX_LAYERED | WS_EX_TRANSPARENT)
                    == 0
            {
                self.reason = "covered by another window";
                return None;
            }
            excluded.push(next);
        }
        if self.excluded != excluded {
            self.reason = "filter rejected";
            if MagSetWindowFilterList(self.control, 0, excluded.len() as _, excluded.as_mut_ptr())
                == 0
            {
                return None;
            }
            self.excluded = excluded;
        }
        if self.size != (width, height) {
            self.reason = "capture resize failed";
            if MoveWindow(self.control, 0, 0, width as _, height as _, 0) == 0 {
                return None;
            }
            self.size = (width, height)
        }
        // Half-resolution on ordinary displays: 2x2 taps cover every source
        // pixel instead of skipping twelve of each sixteen. Keep the texture
        // budget bounded on large displays without lowering quality on drag.
        let step = (((width * height) as f32 / 1000000.).sqrt().ceil() as usize).max(2);
        // A desktop-anchored lattice avoids text shimmering as the window
        // moves by one pixel. The shader reprojects this frame to the window.
        b.left = pt.x.div_euclid(step as i32) * step as i32;
        b.top = pt.y.div_euclid(step as i32) * step as i32;
        b.right = b.left + width as i32;
        b.bottom = b.top + height as i32;
        let (w, h) = (width / step, height / step);
        buffer.resize(w * h * 4, 0);
        buffer.fill(0);
        SAMPLE.set(Some(Sample {
            width,
            height,
            step,
            out: std::mem::take(buffer),
            received: false,
            top: state.top.load(Acquire),
            left: state.left.load(Relaxed),
            bottom: state.bottom.load(Relaxed),
        }));
        self.reason = "capture callback not received";
        if MagSetWindowSource(self.control, b) != 0
            && !SAMPLE.with_borrow(|s| s.as_ref().is_some_and(|s| s.received))
        {
            InvalidateRect(self.control, nil(), 0);
            UpdateWindow(self.control);
        }
        let sample = SAMPLE.take()?;
        if sample.received {
            self.reason = "captured";
        }
        *buffer = sample.out;
        sample.received.then_some((w, h, [b.left, b.top], step))
    }
}
// Sum change over the sampled strips. Tiny differences accumulate against the
// last frame actually presented, so a slow fade still makes progress.
fn difference(old: &Field, w: usize, h: usize, b: &[u8]) -> usize {
    if old.w != w || old.h != h {
        return usize::MAX;
    }
    if old.bgra == b {
        return 0;
    }
    let mut weight = 0usize;
    for (a, b) in old.bgra.chunks_exact(4).zip(b.chunks_exact(4)) {
        let d = a[0]
            .abs_diff(b[0])
            .max(a[1].abs_diff(b[1]))
            .max(a[2].abs_diff(b[2]));
        if d > 3 {
            weight += d as usize
        }
    }
    weight
}
unsafe fn run(hwnd: HWND, state: Arc<Shared>, ctx: Context) {
    let Some(mut filter) = Filter::create() else {
        return;
    };
    let hooks = [
        EVENT_OBJECT_LOCATIONCHANGE,
        EVENT_SYSTEM_FOREGROUND,
        EVENT_SYSTEM_MOVESIZESTART,
        EVENT_SYSTEM_MOVESIZEEND,
    ]
    .map(|event| {
        SetWinEventHook(
            event,
            event,
            nil(),
            Some(moved),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    });
    let mut buffer = vec![];
    let mut retired: Vec<Arc<Field>> = Vec::with_capacity(3);
    let mut serial = 0u64;
    let mut quiet = 0usize;

    let mut next = Instant::now();
    let mut soon = next;
    let mut paused = false;
    let diagnostics = std::env::var_os("LUMEN_TEST_DIR")
        .map(std::path::PathBuf::from)
        .filter(|p| p.join("capture-diagnostics").exists());
    let mut last_reason = "";
    while !state.stop.load(Acquire) && IsWindow(hwnd) != 0 {
        let mut msg: MSG = zeroed();
        while PeekMessageW(&mut msg, nil(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // Keep sampling on this worker during native moves. A single latest
        // frame and the duty-cycle budget below prevent a render queue.
        let tracking = crate::caption::tracking();
        state.tracking.store(tracking, Release);
        if tracking != paused {
            paused = tracking;
            next = Instant::now();
            quiet = 0;
        }
        let moving = MOVED.get() || tracking;
        if moving {
            next = next.min(soon);
            if next <= Instant::now() {
                MOVED.set(false)
            }
        }
        let start = Instant::now();
        if next > start {
            MsgWaitForMultipleObjectsEx(
                0,
                nil(),
                (next - start).as_millis() as u32 + 1,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            continue;
        }
        let captured = filter.capture(hwnd, &state, &mut buffer);
        if filter.reason != last_reason {
            if let Some(dir) = &diagnostics {
                let _ = std::fs::write(dir.join("capture-status.txt"), filter.reason);
            }
            last_reason = filter.reason;
        }
        if state.stop.load(Acquire) {
            break;
        }
        let mut repaint = false;
        let mut activity = 0;
        if let Some((w, h, origin, step)) = captured {
            let old = state.frame.lock().unwrap().clone();
            let weight = old
                .as_ref()
                .map_or(usize::MAX, |old| difference(old, w, h, &buffer));
            activity = weight / (w * h);
            if weight > 1250
                || old
                    .as_ref()
                    .is_some_and(|v| v.origin != origin || v.step != step)
            {
                serial += 1;
                quiet = 0;
                let field = Arc::new(Field {
                    w,
                    h,
                    bgra: std::mem::take(&mut buffer),
                    serial,
                    origin,
                    step,
                });
                *state.frame.lock().unwrap() = Some(field);
                if let Some(previous) = old {
                    retired.push(previous);
                }
                // The UI often still owns the immediately previous frame.
                // Reuse an older released buffer instead of allocating a new
                // high-resolution sample on every capture.
                if let Some(index) = retired.iter().position(|v| Arc::strong_count(v) == 1) {
                    if let Some(previous) = Arc::into_inner(retired.swap_remove(index)) {
                        buffer = previous.bgra;
                    }
                }
                if retired.len() > 2 {
                    retired.remove(0);
                }
                repaint = true;
            } else {
                quiet += 1
            }
        } else {
            quiet = 20;
            // A transient resize miss should not change the material. Retain
            // one prior sample only during the gesture, never when hidden.
            if !tracking || !visible(hwnd) {
                repaint = state.frame.lock().unwrap().take().is_some();
            }
        }
        if repaint {
            ctx.request_repaint()
        }
        // A single latest frame, bounded capture duty cycle and no polling on the UI thread.
        let cost = start.elapsed().as_millis() as u64;

        let minimum = (cost * 3).clamp(34, 92);
        soon = start + Duration::from_millis(if quiet > 2 { 120 } else { minimum });
        // Reposition promptly on a real window move. Passive movement has
        // a separate budget, while DWM transmits continuously underneath.
        let interval = match quiet {
            0 if moving => minimum,
            0 if activity >= 8 => 42,
            0 if activity >= 3 => 52,
            0 => 60,
            1..=3 => 92,
            4..=6 => 192,
            _ => {
                if captured.is_some() {
                    460
                } else {
                    650
                }
            }
        };
        next = soon.max(start + Duration::from_millis(interval));
    }
    for hook in hooks {
        if !hook.is_null() {
            UnhookWinEvent(hook);
        }
    }
}
