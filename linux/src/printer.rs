//! Stream a private, print-only PDF to the desktop portal. Only one page is rasterized at a time.
use crate::{
    pdf::{Document, R},
    printing::{Request, PRINT},
};
use eframe::egui::*;
use std::{
    fs::File,
    io::{self, Seek, Write},
    path::Path,
    sync::atomic::Ordering::Relaxed,
};

#[derive(Clone)]
pub struct Device {
    pub sheet: Vec2,
}
impl Device {
    pub fn preview(&self, size: Vec2, rect: Rect) -> Rect {
        let scale = (rect.width() / size.x).min(rect.height() / size.y);
        Rect::from_center_size(rect.center(), size * scale)
    }
}
pub struct Setup {
    pub device: Option<Device>,
    pub copies: usize,
    format: usize,
}
impl Default for Setup {
    fn default() -> Self {
        Self {
            device: None,
            copies: 1,
            format: 0,
        }
    }
}
impl Setup {
    pub fn loading(&self) -> bool {
        false
    }
    pub fn ui(&mut self, ui: &mut Ui, _: isize, running: bool) {
        ui.add_enabled_ui(!running, |ui| {
            ui.horizontal(|ui| {
                ui.label("Paper");
                for (i, s) in ["Original", "A4", "Letter"].iter().enumerate() {
                    ui.selectable_value(&mut self.format, i, *s);
                }
                ui.weak("Choose printer in the system dialog");
            });
        });
        self.device = match self.format {
            1 => Some(Device {
                sheet: vec2(595.28, 841.89),
            }),
            2 => Some(Device {
                sheet: vec2(612., 792.),
            }),
            _ => None,
        };
    }
}
fn write_job(file: &mut File, d: &Document, r: &Request) -> io::Result<bool> {
    let error = io::Error::other;
    let high = d
        .print_quality()
        .ok_or_else(|| io::Error::other("Printing is restricted."))?;
    let meta = d.meta();
    if !meta.print
        || !(PRINT..=PRINT + 3).contains(&r.mode)
        || r.pages.is_empty()
        || r.pages.iter().any(|&i| i >= meta.sizes.len())
    {
        return Err(io::Error::other("Invalid print selection."));
    }
    let total = r.pages.len() * r.copies;
    let mut offsets = vec![];
    writeln!(file, "%PDF-1.7")?;
    offsets.push(file.stream_position()?);
    writeln!(file, "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj")?;
    offsets.push(file.stream_position()?);
    write!(file, "2 0 obj\n<< /Type /Pages /Count {total} /Kids [")?;
    for idx in 0..total {
        write!(file, "{} 0 R ", 3 + idx * 3)?
    }
    writeln!(file, "] >>\nendobj")?;
    for (idx, &page) in r.pages.iter().cycle().take(total).enumerate() {
        if r.progress.stopped() {
            return Ok(false);
        }
        r.progress.page.store(idx + 1, Relaxed);
        let src = meta.sizes[page];
        let sheet = r.device.as_ref().map_or(src, |p| p.sheet);
        let rect = Rect::from_min_size(Pos2::ZERO, sheet);
        let area = r.device.as_ref().map_or(rect, |p| p.preview(src, rect));
        let scale = (3200.0 / src.max_elem()).min(if high { 300.0 / 72.0 } else { 150.0 / 72.0 });
        let w = (src.x * scale).round().max(1.) as usize;
        let h = (src.y * scale).round().max(1.) as usize;
        let img = d.render(page, w, h, r.mode).map_err(error)?;
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut line = Vec::with_capacity(w * 3);
        for row in img.pixels.chunks(w) {
            line.clear();
            for px in row {
                line.extend_from_slice(&[px.r(), px.g(), px.b()]);
            }
            enc.write_all(&line)?;
        }
        let image = enc.finish()?;
        let n = idx * 3 + 3;
        offsets.push(file.stream_position()?);
        writeln!(file,"{n} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.4} {:.4}] /Resources << /XObject << /PageImage {} 0 R >> >> /Contents {} 0 R >>\nendobj",sheet.x,sheet.y,n+1,n+2)?;
        offsets.push(file.stream_position()?);
        writeln!(file,"{} 0 obj\n<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream",n+1,image.len())?;
        file.write_all(&image)?;
        writeln!(file, "\nendstream\nendobj")?;
        let commands = format!(
            "q {:.4} 0 0 {:.4} {:.4} {:.4} cm /PageImage Do Q\n",
            area.width(),
            area.height(),
            area.left(),
            area.top()
        );
        offsets.push(file.stream_position()?);
        writeln!(
            file,
            "{} 0 obj\n<< /Length {} >>\nstream\n{commands}endstream\nendobj",
            n + 2,
            commands.len()
        )?;
    }
    let start = file.stream_position()?;
    let count = offsets.len() + 1;
    writeln!(file, "xref\n0 {count}\n0000000000 65535 f ")?;
    for pos in offsets {
        if pos > 9_999_999_999 {
            return Err(io::Error::other("Print job too large."));
        }
        writeln!(file, "{pos:010} 00000 n ")?;
    }
    writeln!(
        file,
        "trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF"
    )?;
    file.rewind()?;
    Ok(!r.progress.stopped())
}
pub fn print(d: &Document, _: isize, r: &Request) -> R<bool> {
    let mut file = tempfile::tempfile().map_err(|e| e.to_string())?;
    if !write_job(&mut file, d, r).map_err(|e| e.to_string())? {
        return Ok(false);
    }
    r.progress.page.store(r.pages.len() * r.copies + 1, Relaxed);
    let result: ashpd::Result<()> = futures_lite::future::block_on(async {
        let proxy = ashpd::desktop::print::PrintProxy::new().await?;
        proxy
            .print(None, "LUMEN PDF", &file, None, true)
            .await?
            .response()
    });
    match result{
        Ok(())=>Ok(true),
        Err(ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled))=>Ok(false),
        Err(_)=>Err("The system print dialog could not complete the job. Check your desktop print portal or use Save as.".into())
    }
}
pub fn verify_print(d: &Document, path: &Path, r: &Request) -> R<bool> {
    if r.progress.stopped() {
        return Ok(false);
    }
    let mut f = File::create_new(path).map_err(|e| e.to_string())?;
    write_job(&mut f, d, r).map_err(|e| e.to_string())
}
