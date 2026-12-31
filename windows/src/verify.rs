use crate::pdf::*;
use eframe::egui::*;
use std::path::Path;
pub fn check(dir: &Path) -> R<()> {
    let _lib = Library::new();
    verify_ink(dir)?;
    let mut pdf = Document::load(
        "guide.pdf".into(),
        include_bytes!("../assets/Welcome.pdf").to_vec(),
        "",
    )?;
    if pdf.meta().sizes.len() != 3 {
        return Err("Wrong page count".into());
    }
    // A change to Eco's history budget must not shorten the Lite/Full history.
    for (eco, depth) in [(true, 5), (false, 7)] {
        let mut edits = Document::load("undo.pdf".into(), pdf.data().to_vec(), "")?;
        for _ in 0..7 {
            edits.edit_with_budget(Edit::Rotate(vec![0]), eco)?;
        }
        for _ in 0..depth {
            if !edits.meta().undo {
                return Err("Undo history truncated".into());
            }
            edits.edit_with_budget(Edit::Undo, eco)?;
        }
        if edits.meta().undo {
            return Err("Undo budget exceeded".into());
        }
    }
    let image = pdf.render(0, 600, 845, 0)?;
    if image.pixels.iter().filter(|p| p.r() < 120).count() < 200 {
        return Err("Blank raster".into());
    }
    let region = pdf.render_region(0, 320, 220, 0, Some([63, 100, 600, 845]))?;
    let diff = region
        .pixels
        .iter()
        .enumerate()
        .filter(|(i, p)| **p != image.pixels[(100 + i / 320) * 600 + 63 + i % 320])
        .count();
    if diff > 320
        || pdf
            .render_region(0, 320, 220, 0, Some([400, 100, 600, 845]))
            .is_ok()
    {
        return Err(format!(
            "Clipped page raster failed, {diff} different pixels"
        ));
    }
    let (s, _) = pdf.select(0, None)?;
    if !s.to_lowercase().contains("clarity") {
        return Err(s);
    }
    use crate::printing::selection;
    if selection(0, "", 0, 3) != Some(vec![0, 1, 2])
        || selection(1, "", 1, 3) != Some(vec![1])
        || selection(2, "1, 3-4", 0, 4) != Some(vec![0, 2, 3])
        || ["0", "1-4", "3-1", "1,", "", "2-3-4"]
            .iter()
            .any(|v| selection(2, v, 0, 3).is_some())
    {
        return Err("Print range verification failed".into());
    }
    use crate::printing::{Form, Request, PRINT};
    let mut test = Form::open(1, 0);
    test.mode = 2;
    test.text = "1–3, 2,3, 1-2".into();
    if test.pages(3)? != [0, 1, 2] {
        return Err("Overlapping range".into());
    }
    test.parity = 1;
    test.reverse = true;
    if test.pages(3)? != [2, 0] {
        return Err("Odd reversed".into());
    }
    test.parity = 2;
    if test.pages(3)? != [1] {
        return Err("Even pages".into());
    }
    test.text = "3".into();
    if test.pages(3).is_ok() {
        return Err("Empty parity".into());
    }
    if dir.join("virtual-print").is_file() {
        let abs = std::path::absolute(dir).map_err(|e| e.to_string())?;
        let req = Request::new(selection(2, "1, 3", 0, 3).unwrap(), PRINT);
        if !crate::platform::verify_print(&pdf, &abs.join("print-1-3.pdf"), &req)? {
            return Err("Print test cancelled".into());
        }
        let copies = Request::collated(vec![2, 0], PRINT, 2);
        if !crate::platform::verify_print(&pdf, &abs.join("copies.pdf"), &copies)? {
            return Err("Print copies".into());
        }
        let stopped = Request::new(vec![0], PRINT);
        stopped.progress.cancel();
        let unused = abs.join("cancelled.pdf");
        if crate::platform::verify_print(&pdf, &unused, &stopped)? || unused.exists() {
            return Err("Print cancellation".into());
        }
    }
    let area = Rect::from_min_max(pos2(60., 155.), pos2(270., 204.));
    for kind in [9, 10, 12, 5, 6, 1, 15] {
        pdf.edit(Edit::Mark {
            page: 0,
            kind,
            points: vec![pos2(67., 333.), pos2(155., 400.)],
            rects: vec![area],
            rgb: [255, 210, 10],
            opacity: 110,
            width: 2.,
            text: "Clarity".into(),
            note: "Study note".into(),
        })?;
    }
    if pdf.marks(0)?.len() < 7 {
        return Err("Annotation failure".into());
    }
    let with = pdf.render(0, 600, 845, PRINT)?;
    let without = pdf.render(0, 600, 845, PRINT | 2)?;
    if with.pixels == without.pixels {
        return Err("Print annotations".into());
    }
    if pdf
        .render(0, 600, 845, PRINT | 1)?
        .pixels
        .iter()
        .any(|p| p.r() != p.g() || p.g() != p.b())
    {
        return Err("Grayscale".into());
    }
    if dir.join("virtual-print").is_file() {
        let dir = std::path::absolute(dir).map_err(|e| e.to_string())?;
        for (file, pages, mode) in [
            ("gray-reversed", vec![2, 0], PRINT | 1),
            ("with-marks", vec![0], PRINT),
            ("no-marks", vec![0], PRINT | 2),
        ] {
            if !crate::platform::verify_print(
                &pdf,
                &dir.join(format!("{file}.pdf")),
                &Request::new(pages, mode),
            )? {
                return Err("Print variant".into());
            }
        }
    }
    pdf.edit(Edit::Text(
        0,
        pos2(220., 550.),
        "Rust test 123".into(),
        20.,
        [10, 30, 40],
    ))?;
    let (i, s) = pdf.run_at(0, pos2(230., 543.))?;
    if !s.contains("Rust") {
        return Err(s);
    }
    pdf.edit(Edit::Replace(0, i, "Rust edited".into()))?;
    pdf.edit(Edit::Rotate(vec![1]))?;
    pdf.edit(Edit::Duplicate(vec![2]))?;
    pdf.edit(Edit::Move(vec![3], 2))?;
    pdf.edit(Edit::Blank(4))?;
    pdf.edit(Edit::Delete(vec![4]))?;
    pdf.edit(Edit::Undo)?;
    pdf.edit(Edit::Redo)?;
    let p = dir.join("edited.pdf");
    pdf.save(p.clone(), false)?;
    let other = Document::open(p, "")?;
    if other.meta().sizes.len() != 4
        || other.marks(0)?.len() < 7
        || !other.select(0, None)?.0.contains("Rust edited")
    {
        return Err("Reopen".into());
    }
    atomic(&dir.join("extract.pdf"), &other.extract(&[0, 2])?, false)?;
    let m = pdf.marks(0)?.remove(0);
    pdf.edit(Edit::Update(m.clone(), [0, 130, 255], "Updated".into()))?;
    if pdf.marks(0)?[0].note != "Updated" {
        return Err("Note update".into());
    }
    pdf.edit(Edit::Remove(m))?;
    if pdf.marks(0)?.len() != 6 {
        return Err("Remove mark".into());
    }
    pdf.edit(Edit::Insert(1, dir.join("extract.pdf")))?;
    if pdf.count() != 6 {
        return Err("Merge".into());
    }
    pdf.edit(Edit::Crop(
        0,
        Rect::from_min_max(pos2(50., 60.), pos2(360., 570.)),
    ))?;
    if (pdf.meta().sizes[0].x - 310.).abs() > 1. {
        return Err("Crop".into());
    }
    let image = image::load_from_memory(include_bytes!("../assets/lumen.png"))
        .unwrap()
        .to_rgba8();
    pdf.edit(Edit::Image(0, area, image))?;
    pdf.save(dir.join("image.pdf"), false)?;
    let mut original = Document::load(
        "draft.pdf".into(),
        include_bytes!("../assets/Welcome.pdf").to_vec(),
        "",
    )?;
    let data = original.data().to_vec();
    if original.edit(Edit::Delete(vec![0, 1, 2])).is_ok() || original.data() != data {
        return Err("Rejected edit changed PDF".into());
    }
    let path = dir.join("conflict.pdf");
    original.save(path.clone(), false)?;
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&path, b"external change").map_err(|e| e.to_string())?;
    if original.save(path.clone(), true).is_ok() {
        return Err("External write not detected".into());
    }
    let recovered = dir.join("sample-recovery.pdf");
    crate::platform::snapshot(&recovered, &data)?;
    if crate::platform::recover(&recovered)? != data {
        return Err("Recovery mismatch".into());
    }
    crate::platform::clear(&recovered);
    let extra = dir.join("fixtures");
    if extra.is_dir() {
        if Document::open(extra.join("malformed.pdf"), "").is_ok() {
            return Err("Malformed accepted".into());
        }
        let mut signed = Document::open(extra.join("signed.pdf"), "")?;
        if !signed.meta().locked || signed.edit(Edit::Blank(0)).is_ok() {
            return Err("Signed file protection".into());
        }
        signed.save(dir.join("signed-copy.pdf"), false)?;
        if Document::open(extra.join("password.pdf"), "").is_ok() {
            return Err("No password needed".into());
        }
        let mut locked = Document::open(extra.join("password.pdf"), "reader")?;
        if !locked.meta().locked || locked.edit(Edit::Blank(0)).is_ok() {
            return Err("Encrypted file protection".into());
        }
        locked.save(dir.join("protected-copy.pdf"), false)?;
        let big = Document::open(extra.join("large.pdf"), "")?;
        if big.meta().sizes.len() != 300 {
            return Err("Large file".into());
        }
        big.render(299, 420, 565, 0)?;
        let scan = Document::open(extra.join("scan.pdf"), "")?;
        scan.render(0, 630, 900, 0)?;
        let rot = Document::open(extra.join("rotated.pdf"), "")?;
        for i in 0..3 {
            rot.render(i, 410, 410, 0)?;
        }
    }
    Ok(())
}
fn verify_ink(dir:&Path)->R<()> {
    let sample=include_bytes!("../assets/Welcome.pdf");
    let clean=Document::load("baseline.pdf".into(),sample.to_vec(),"")?;
    let base=clean.render(0,600,845,0)?;
    let points:Vec<_>=(0..48).map(|i|pos2(95.+i as f32*7.,410.+(i as f32*0.23).sin()*22.)).collect();
    for nib in 0..8 {
        let mut doc=Document::load("ink.pdf".into(),sample.to_vec(),"")?;
        doc.edit(Edit::StyledInk{page:0,points:points.clone(),rgb:[180,30,120],width:7.,nib})?;
        let raster=doc.render(0,600,845,0)?;
        let changed=base.pixels.iter().zip(&raster.pixels).filter(|(a,b)|a!=b).count();
        if changed<150 {return Err(format!("Invisible ink preset {nib}: {changed}"));}
        if nib<6 {
            let size=doc.meta().sizes[0];
            for pair in points.windows(2).skip(2).take(42) {
                let pt=pair[0].lerp(pair[1],0.5);
                let pixel=raster[((pt.x/size.x*600.).round() as usize,(pt.y/size.y*845.).round() as usize)];
                if pixel.g()>75||pixel.r()<150 {return Err(format!("Gap in opaque stroke {nib}"));}
            }
        }
        let marks=doc.marks(0)?;
        if marks.len()!=1||marks[0].kind!=15||marks[0].text!=crate::ink::NAMES[nib]{return Err(format!("Preset metadata {nib}"));}
        doc.save(dir.join(format!("preset-{nib}.pdf")),false)?;
        let reopened=Document::open(dir.join(format!("preset-{nib}.pdf")),"")?;
        if reopened.render(0,600,845,0)?.pixels!=raster.pixels{return Err(format!("Preset reopen {nib}"));}
        doc.edit(Edit::Update(marks[0].clone(),[10,150,50],"Brush note".into()))?;
        let recolored=doc.render(0,600,845,0)?;
        if recolored.pixels==raster.pixels{return Err(format!("Recolour {nib}"));}
        doc.edit(Edit::Undo)?;
        if doc.render(0,600,845,0)?.pixels!=raster.pixels{return Err(format!("Recolour undo {nib}"));}
        doc.edit(Edit::Erase(0,points[10]))?;
        if !doc.marks(0)?.is_empty(){return Err(format!("Eraser {nib}"));}
        doc.edit(Edit::Undo)?;
        if doc.render(0,600,845,0)?.pixels!=raster.pixels{return Err(format!("Eraser undo {nib}"));}
        let bytes:Vec<_>=raster.pixels.iter().flat_map(|p|p.to_srgba_unmultiplied()).collect();
        image::save_buffer(dir.join(format!("preset-{nib}.png")),&bytes,600,845,image::ColorType::Rgba8).map_err(|e|e.to_string())?;
    }
    Ok(())
}
