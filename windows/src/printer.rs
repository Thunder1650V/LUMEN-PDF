//! Per-job printer settings. No system defaults or preferences are written.
use crate::pdf::R;
use eframe::egui::*;
use std::{mem::size_of, ptr::null_mut as nil, sync::mpsc};
use windows_sys::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Gdi::*, Printing::*},
};

fn wide(name: &str) -> Vec<u16> {
    name.encode_utf16().chain([0]).collect()
}
fn string(chars: &[u16]) -> String {
    String::from_utf16_lossy(chars.split(|c| *c == 0).next().unwrap_or_default())
}
fn names() -> R<(Vec<String>, String)> {
    unsafe {
        let (mut needed, mut count) = (0, 0);
        let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
        EnumPrintersW(flags, nil(), 4, nil(), 0, &mut needed, &mut count);
        if needed == 0 || needed > 16 * 1024 * 1024 {
            return Err("No printers found.".into());
        }
        let mut data = vec![0usize; (needed as usize).div_ceil(size_of::<usize>())];
        let ptr = data.as_mut_ptr().cast::<u8>();
        let bytes = needed;
        if EnumPrintersW(flags, nil(), 4, ptr, bytes, &mut needed, &mut count) == 0
            || count as usize > bytes as usize / size_of::<PRINTER_INFO_4W>()
        {
            return Err("Cannot list printers.".into());
        }
        let mut names = vec![];
        for item in std::slice::from_raw_parts(ptr as *const PRINTER_INFO_4W, count as usize) {
            let offset = (item.pPrinterName as usize).wrapping_sub(ptr as usize);
            if offset >= bytes as usize || offset % 2 != 0 {
                continue;
            }
            let name = string(std::slice::from_raw_parts(
                item.pPrinterName,
                (bytes as usize - offset) / 2,
            ));
            if !name.is_empty() {
                names.push(name);
            }
        }
        names.sort();
        names.dedup();
        let mut n = 0;
        GetDefaultPrinterW(nil(), &mut n);
        let mut default = vec![0u16; n.min(32768) as usize];
        if n == 0 || n > 32768 || GetDefaultPrinterW(default.as_mut_ptr(), &mut n) == 0 {
            default.clear();
        }
        Ok((names, string(&default)))
    }
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            ClosePrinter(self.0);
        }
    }
}
#[derive(Clone)]
pub struct Device {
    pub name: String,
    // Word aligned storage also retains the private driver data following DEVMODE.
    mode: Vec<u32>,
    pub sheet: Vec2,
    pub area: Rect,
    pub copies: usize,
}
impl Device {
    pub fn load(name: String, properties: Option<(isize, Self)>) -> R<Self> {
        let wide = wide(&name);
        unsafe {
            let mut h = nil();
            if OpenPrinterW(wide.as_ptr(), &mut h, nil()) == 0 {
                return Err("Cannot open this printer.".into());
            }
            let h = Handle(h);
            let bytes = DocumentPropertiesW(nil(), h.0, wide.as_ptr(), nil(), nil(), 0);
            if bytes < size_of::<DEVMODEW>() as i32 || bytes > 4_194_304 {
                return Err("Printer settings unavailable.".into());
            }
            let mut mode = vec![0u32; (bytes as usize).div_ceil(4)];
            let dest = mode.as_mut_ptr().cast::<DEVMODEW>();
            // The driver gets its own copy, so Cancel never changes the current job.
            let mut input = properties.as_ref().map(|(_, old)| old.mode.clone());
            if let (Some(buf), Some((_, old))) = (&mut input, &properties) {
                let p = buf.as_mut_ptr().cast::<DEVMODEW>();
                if (*p).dmFields & DM_COPIES != 0 {
                    (*p).Anonymous1.Anonymous1.dmCopies = old.copies.clamp(1, 99) as i16;
                }
            }
            let (owner, src, flags) = match properties.as_ref() {
                Some((owner, _)) => (
                    *owner as HWND,
                    input.as_ref().unwrap().as_ptr().cast(),
                    DM_OUT_BUFFER | DM_IN_BUFFER | DM_IN_PROMPT,
                ),
                None => (nil(), nil() as *const DEVMODEW, DM_OUT_BUFFER),
            };
            let result = DocumentPropertiesW(owner, h.0, wide.as_ptr(), dest, src, flags);
            if result == IDCANCEL {
                if let Some((_, old)) = properties {
                    return Ok(old);
                }
            }
            if result != IDOK
                || (*dest).dmSize as usize + (*dest).dmDriverExtra as usize > bytes as usize
            {
                return Err("Cannot read this printer’s settings.".into());
            }
            let mut copies = properties.as_ref().map_or(1, |(_, d)| d.copies);
            // The application emits entire collated sets. Never multiply the count twice.
            if (*dest).dmFields & DM_COPIES != 0 {
                if properties.is_some() {
                    copies = (*dest).Anonymous1.Anonymous1.dmCopies.clamp(1, 99) as usize;
                }
                (*dest).Anonymous1.Anonymous1.dmCopies = 1;
            }
            let dc = CreateICW(wide_driver().as_ptr(), wide.as_ptr(), nil(), dest);
            if dc.is_null() {
                return Err("Printer information unavailable.".into());
            }
            let get = |id: u32| GetDeviceCaps(dc, id as _) as f32;
            let dpi = vec2(get(LOGPIXELSX), get(LOGPIXELSY)).max(Vec2::splat(1.));
            let sheet = vec2(get(PHYSICALWIDTH), get(PHYSICALHEIGHT)) / dpi * 72.;
            let pos = vec2(get(PHYSICALOFFSETX), get(PHYSICALOFFSETY)) / dpi * 72.;
            let printed = vec2(get(HORZRES), get(VERTRES)) / dpi * 72.;
            DeleteDC(dc);
            if printed.min_elem() <= 0. {
                return Err("Invalid printable area.".into());
            }
            Ok(Device {
                name,
                mode,
                sheet: sheet.max(printed),
                area: Rect::from_min_size(pos.to_pos2(), printed),
                copies,
            })
        }
    }
    pub fn dc(&self) -> HDC {
        unsafe {
            CreateDCW(
                wide_driver().as_ptr(),
                wide(&self.name).as_ptr(),
                nil(),
                self.mode.as_ptr().cast(),
            )
        }
    }
    pub fn preview(&self, size: Vec2, r: Rect) -> Rect {
        let scale = r.width() / self.sheet.x;
        let box_size = self.area.size();
        let doc = size * (box_size.x / size.x).min(box_size.y / size.y);
        Rect::from_center_size(r.min + self.area.center().to_vec2() * scale, doc * scale)
    }
}
fn wide_driver() -> Vec<u16> {
    wide("WINSPOOL")
}

type Answer = (Vec<String>, String, R<Option<Device>>);
#[derive(Default)]
pub struct Setup {
    pub device: Option<Device>,
    names: Vec<String>,
    chosen: String,
    rx: Option<mpsc::Receiver<Answer>>,
    message: Option<String>,
    pub copies: usize,
    started: bool,
}
impl Setup {
    pub fn loading(&self) -> bool {
        self.rx.is_some()
    }
    fn load(&mut self, ctx: Context, owner: Option<isize>) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.message = None;
        let initial = !self.started;
        self.started = true;
        let old = self.device.clone();
        let mut list = self.names.clone();
        let mut target = self.chosen.clone();
        std::thread::spawn(move || {
            let load = || -> R<Option<Device>> {
                if initial {
                    (list, target) = names()?;
                    if !list.contains(&target) {
                        target.clear()
                    }
                }
                if target.is_empty() {
                    return Ok(None);
                }
                Device::load(target.clone(), owner.zip(old)).map(Some)
            };
            let result = load();
            let _ = tx.send((list, target, result));
            ctx.request_repaint();
        });
    }
    pub fn ui(&mut self, ui: &mut Ui, hwnd: isize, running: bool) {
        if !self.started {
            self.copies = 1;
            self.load(ui.ctx().clone(), None);
        }
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok((list, chosen, result)) => {
                    self.rx = None;
                    self.names = list;
                    self.chosen = chosen;
                    match result {
                        Ok(device) => {
                            if let Some(d) = &device {
                                self.copies = d.copies;
                            }
                            self.device = device;
                        }
                        Err(e) => {
                            self.message = Some(e);
                            self.device = None;
                        }
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.rx = None;
                    self.message = Some("Cannot load printer.".into());
                }
                Err(_) => {}
            }
        }
        ui.add_enabled_ui(!self.loading() && !running, |ui| {
            ui.horizontal(|ui| {
                let prior = self.chosen.clone();
                let label = if self.loading() {
                    "Loading printers…"
                } else if self.chosen.is_empty() {
                    "Windows dialog…"
                } else {
                    self.chosen.as_str()
                };
                ComboBox::from_id_salt("print-target")
                    .width(267.)
                    .truncate()
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        for name in &self.names {
                            ui.selectable_value(&mut self.chosen, name.clone(), name);
                        }
                        ui.separator();
                        ui.selectable_value(&mut self.chosen, String::new(), "Windows dialog…");
                    });
                if prior != self.chosen {
                    self.device = None;
                    self.copies = 1;
                    self.load(ui.ctx().clone(), None);
                }
                if ui
                    .add_enabled(self.device.is_some(), Button::new("Properties…"))
                    .on_hover_text("Paper, orientation and printer options")
                    .clicked()
                {
                    if let Some(d) = &mut self.device {
                        d.copies = self.copies;
                    }
                    self.load(ui.ctx().clone(), Some(hwnd));
                }
                ui.add_space(6.);
                ui.label("Copies");
                let enabled = self.device.is_some();
                if ui
                    .add_enabled(enabled && self.copies > 1, Button::new("−"))
                    .on_hover_text("Fewer copies")
                    .clicked()
                {
                    self.copies -= 1;
                }
                ui.add_enabled(
                    enabled,
                    DragValue::new(&mut self.copies).range(1..=99).speed(0.1),
                );
                if ui
                    .add_enabled(enabled && self.copies < 99, Button::new("+"))
                    .on_hover_text("More copies")
                    .clicked()
                {
                    self.copies += 1;
                }
            });
        });
        if let Some(error) = &self.message {
            ui.label(format!("{error} Use the Windows dialog."));
        }
    }
}
