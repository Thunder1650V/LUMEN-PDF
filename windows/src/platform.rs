use crate::pdf::*;
use std::{
    fs,
    hash::{Hash, Hasher},
    mem::{size_of, zeroed},
    path::{Path, PathBuf},
    ptr::null_mut as nil,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    Security::Cryptography::*,
    Storage::Xps::*,
    UI::Controls::Dialogs::*,
};
pub fn root() -> PathBuf {
    let p = std::env::var_os("LUMEN_RUST_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("LumenRust")
        });
    let _ = fs::create_dir_all(&p);
    p
}
fn location(p: &Path) -> PathBuf {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    p.hash(&mut h);
    root().join(format!("{:016x}.recovery", h.finish()))
}
pub fn clear(p: &Path) {
    let _ = fs::remove_file(location(p));
}
fn protect(data: &[u8], encrypt: bool) -> R<Vec<u8>> {
    unsafe {
        let src = CRYPT_INTEGER_BLOB {
            cbData: data.len().try_into().map_err(|_| "Backup too large")?,
            pbData: data.as_ptr().cast_mut(),
        };
        let mut out = zeroed();
        let ok = if encrypt {
            CryptProtectData(&src, nil(), nil(), nil(), nil(), 1, &mut out)
        } else {
            CryptUnprotectData(&src, nil(), nil(), nil(), nil(), 1, &mut out)
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as _).to_vec();
        LocalFree(out.pbData.cast());
        Ok(v)
    }
}
pub fn snapshot(p: &Path, data: &[u8]) -> R<()> {
    atomic(&location(p), &protect(data, true)?, false)
}
pub fn recover(p: &Path) -> R<Vec<u8>> {
    protect(&fs::read(location(p)).map_err(|e| e.to_string())?, false)
}
pub fn has_recovery(p: &Path) -> bool {
    location(p).exists()
}
pub fn appearance(hwnd: isize, mode: usize, dark: bool) -> bool {
    unsafe {
        let attr = |id: i32, v: i32| {
            DwmSetWindowAttribute(hwnd as _, id as _, (&v as *const i32).cast(), 4)
        };
        attr(33, 2);
        attr(20, dark as i32);
        // DWM provides continuous transmission and the fallback behind the optical layer.
        let kind = match mode {
            0 | 1 => 3,
            2 => 2,
            _ => 1,
        };
        attr(38, kind) >= 0 && kind != 1
    }
}
pub fn dark() -> bool {
    unsafe {
        use windows_sys::Win32::System::Registry::*;
        let mut v = 1u32;
        let mut len = 4;
        let key: Vec<_> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
            .encode_utf16()
            .collect();
        let value: Vec<_> = "AppsUseLightTheme\0".encode_utf16().collect();
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            nil(),
            (&mut v as *mut u32).cast(),
            &mut len,
        );
        v == 0
    }
}
use crate::printing::{Request, PRINT};
pub fn print(d: &Document, hwnd: isize, request: &Request) -> R<bool> {
    let pages = &request.pages;
    if d.print_quality().is_none() {
        return Err("Printing not permitted".into());
    }
    unsafe {
        if let Some(printer) = &request.device {
            return spool(d, request, printer.dc(), nil());
        }
        let mut dlg: PRINTDLGW = zeroed();
        dlg.lStructSize = size_of::<PRINTDLGW>() as _;
        dlg.hwndOwner = hwnd as _;
        // Lumen has already selected the pages. The driver owns copies and collation.
        dlg.Flags = PD_RETURNDC
            | PD_NOPAGENUMS
            | PD_NOSELECTION
            | PD_HIDEPRINTTOFILE
            | PD_USEDEVMODECOPIESANDCOLLATE;
        dlg.nMinPage = 1;
        dlg.nMaxPage = pages.len().min(65535) as _;
        dlg.nFromPage = 1;
        dlg.nToPage = dlg.nMaxPage;
        dlg.nCopies = 1;
        let clicked = PrintDlgW(&mut dlg);
        let code = if clicked == 0 {
            CommDlgExtendedError()
        } else {
            0
        };
        GlobalFree(dlg.hDevMode);
        GlobalFree(dlg.hDevNames);
        if code != 0 {
            return Err(format!(
                "Windows could not open the print dialog ({code:#x}). Check the selected printer."
            ));
        }
        if clicked == 0 {
            return Ok(false);
        }
        spool(d, request, dlg.hDC, nil())
    }
}
// Explicit virtual-output smoke test. Never targets the default printer.
pub fn verify_print(d: &Document, path: &Path, request: &Request) -> R<bool> {
    if path.exists() || !path.is_absolute() {
        return Err("Choose a fresh test path".into());
    }
    let printer = crate::printer::Device::load("Microsoft Print to PDF".into(), None)?;
    if printer.sheet.min_elem() <= 0. {
        return Err("Paper dimensions".into());
    }
    use std::os::windows::ffi::OsStrExt;
    let dest: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let dc = printer.dc();
        spool(d, request, dc, dest.as_ptr())
    }
}
unsafe fn spool(d: &Document, request: &Request, dc: HDC, out: *const u16) -> R<bool> {
    use std::sync::atomic::Ordering::Relaxed;
    let progress = &request.progress;
    let pages = &request.pages;
    if dc.is_null() {
        return Err("Printer unavailable".into());
    }
    let mut started = false;
    let result = (|| -> R<bool> {
        if progress.stopped() {
            return Ok(false);
        }
        if !(PRINT..=PRINT + 3).contains(&request.mode) {
            return Err("Invalid print mode".into());
        }
        let high_quality = d.print_quality().ok_or("Printing not permitted")?;
        let meta = d.meta();
        if !meta.print || pages.is_empty() || pages.iter().any(|&p| p >= meta.sizes.len()) {
            return Err("Cannot print the selected pages.".into());
        }
        let name: Vec<u16> = d
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .encode_utf16()
            .chain([0])
            .collect();
        let mut doc: DOCINFOW = zeroed();
        doc.cbSize = size_of::<DOCINFOW>() as _;
        doc.lpszDocName = name.as_ptr();
        doc.lpszOutput = out;
        if StartDocW(dc, &doc) <= 0 {
            if GetLastError() == ERROR_CANCELLED {
                return Ok(false);
            }
            return Err(
                "The print job could not start. Check the printer or file location.".into(),
            );
        }
        started = true;
        let (w, h) = (
            GetDeviceCaps(dc, HORZRES as _),
            GetDeviceCaps(dc, VERTRES as _),
        );
        if w < 1 || h < 1 {
            return Err("The printer has no printable area.".into());
        }
        let ratio = GetDeviceCaps(dc, LOGPIXELSX as _).max(1) as f32
            / GetDeviceCaps(dc, LOGPIXELSY as _).max(1) as f32;
        let total = pages.len() * request.copies;
        for (pos, &i) in pages.iter().cycle().take(total).enumerate() {
            if progress.stopped() {
                return Ok(false);
            }
            progress.page.store(pos + 1, Relaxed);
            let size = meta.sizes[i];
            let scale = (w as f32 / (size.x * ratio)).min(h as f32 / size.y);
            let dest = eframe::egui::vec2(size.x * ratio, size.y) * scale;
            let limit = if high_quality {
                3200. / size.max_elem()
            } else {
                (150_f32 / 72.).min(3200. / size.max_elem())
            };
            let res = size * (scale * ratio.max(1.)).min(limit);
            let mut img = d.render(
                i,
                res.x.round().max(1.) as _,
                res.y.round().max(1.) as _,
                request.mode,
            )?;
            for px in &mut img.pixels {
                *px = eframe::egui::Color32::from_rgb(px.b(), px.g(), px.r())
            }
            let mut info: BITMAPINFO = zeroed();
            let b = &mut info.bmiHeader;
            b.biSize = size_of::<BITMAPINFOHEADER>() as _;
            b.biWidth = img.width() as i32;
            b.biHeight = -(img.height() as i32);
            b.biPlanes = 1;
            b.biBitCount = 32;
            if progress.stopped() {
                return Ok(false);
            }
            if StartPage(dc) <= 0 {
                return Err("Cannot start print page".into());
            }
            // StartPage can reset the stretch mode. Preserve fine lines in downscaled output.
            SetStretchBltMode(dc, HALFTONE);
            SetBrushOrgEx(dc, 0, 0, nil());
            let n = StretchDIBits(
                dc,
                (w - dest.x as i32) / 2,
                (h - dest.y as i32) / 2,
                dest.x.round().max(1.) as _,
                dest.y.round().max(1.) as _,
                0,
                0,
                img.width() as _,
                img.height() as _,
                img.pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            if n <= 0 || EndPage(dc) <= 0 {
                return Err("Print failed".into());
            }
        }
        if progress.stopped() {
            return Ok(false);
        }
        progress.page.store(total + 1, Relaxed);
        if EndDoc(dc) <= 0 {
            return Err("Print failed".into());
        }
        Ok(true)
    })();
    if !matches!(result, Ok(true)) && started {
        AbortDoc(dc);
    }
    DeleteDC(dc);
    result
}

pub fn initial_size() -> [f32; 2] {
    unsafe {
        use windows_sys::Win32::UI::{HiDpi::*, WindowsAndMessaging::*};
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut area: RECT = zeroed();
        let scale = (GetDpiForSystem() as f32 / 96.).max(1.);
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0) == 0 {
            return [1024., 640.];
        }
        let w = (area.right - area.left) as f32 / scale;
        let h = (area.bottom - area.top) as f32 / scale;
        [
            (w * 0.82).clamp(850., 1280.).round(),
            (h * 0.89).clamp(570., 840.).round(),
        ]
    }
}

pub fn reduce_motion() -> bool {
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let mut enabled = 1i32;
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        ) != 0
            && enabled == 0
    }
}
