//! All native handles and their backing buffers live on one worker thread.
use crate::ffi::*;
use eframe::egui::{pos2, vec2, ColorImage, Pos2, Rect, Vec2};
use std::{
    ffi::CString,
    fs,
    path::{Path, PathBuf},
    ptr::null_mut as nil,
    sync::Arc,
    time::SystemTime,
};
pub type R<T> = Result<T, String>;
fn ok(n: i32) -> R<()> {
    if n == 0 {
        Err("PDFium rejected the operation. The original is unchanged.".into())
    } else {
        Ok(())
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
#[derive(Clone, Debug)]
pub struct Mark {
    pub page: usize,
    pub index: i32,
    pub kind: i32,
    pub text: String,
    pub note: String,
    pub area: Rect,
}
#[derive(Clone)]
pub struct Meta {
    pub sizes: Vec<Vec2>,
    pub outline: Vec<(String, usize)>,
    pub locked: bool,
    pub copy: bool,
    pub print: bool,
    pub dirty: bool,
    pub undo: bool,
    pub redo: bool,
}
#[derive(Clone, Debug)]
pub enum Edit {
    StyledInk { page: usize, points: Vec<Pos2>, rgb: [u8;3], width: f32, nib: usize },
    Mark {
        page: usize,
        kind: i32,
        rects: Vec<Rect>,
        points: Vec<Pos2>,
        rgb: [u8; 3],
        opacity: u8,
        width: f32,
        text: String,
        note: String,
    },
    Update(Mark, [u8; 3], String),
    Remove(Mark),
    Erase(usize, Pos2),
    Text(usize, Pos2, String, f32, [u8; 3]),
    Replace(usize, i32, String),
    Image(usize, Rect, image::RgbaImage),
    Rotate(Vec<usize>),
    Delete(Vec<usize>),
    Duplicate(Vec<usize>),
    Blank(usize),
    Move(Vec<usize>, usize),
    Insert(usize, PathBuf),
    Crop(usize, Rect),
    Undo,
    Redo,
}
struct NativeDoc {
    h: H,
    bytes: Arc<Vec<u8>>,
}
impl Drop for NativeDoc {
    fn drop(&mut self) {
        unsafe { FPDF_CloseDocument(self.h) }
    }
}
struct Page(H);
impl Drop for Page {
    fn drop(&mut self) {
        unsafe { FPDF_ClosePage(self.0) }
    }
}
struct Text(H);
impl Drop for Text {
    fn drop(&mut self) {
        unsafe { FPDFText_ClosePage(self.0) }
    }
}
struct Annot(H);
impl Drop for Annot {
    fn drop(&mut self) {
        unsafe { FPDFPage_CloseAnnot(self.0) }
    }
}
struct Bitmap(H);
impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe { FPDFBitmap_Destroy(self.0) }
    }
}
unsafe extern "C" fn write(w: *mut Writer, data: *const u8, n: std::ffi::c_ulong) -> i32 {
    let target = &mut *((*w).bytes as *mut Vec<u8>);
    if n == 0 {
        return 1;
    }
    if data.is_null() || target.try_reserve(n as usize).is_err() {
        return 0;
    }
    target.extend_from_slice(std::slice::from_raw_parts(data, n as usize));
    1
}
fn serialize(h: H) -> R<Vec<u8>> {
    let mut data = vec![];
    let mut writer = Writer {
        version: 1,
        write,
        bytes: (&mut data as *mut Vec<u8>).cast(),
    };
    unsafe { ok(FPDF_SaveAsCopy(h, &mut writer, 2))? }
    Ok(data)
}
impl NativeDoc {
    fn open(bytes: Arc<Vec<u8>>, pw: &str) -> R<Self> {
        unsafe {
            let pass = CString::new(pw).map_err(|_| "Invalid password")?;
            let h = FPDF_LoadMemDocument64(bytes.as_ptr() as H, bytes.len(), pass.as_ptr().cast());
            if h.is_null() {
                return Err(if FPDF_GetLastError() == 4 {
                    "Password required"
                } else {
                    "The file is damaged or unsupported."
                }
                .into());
            }
            let doc = Self { h, bytes };
            if !(1..=500000).contains(&FPDF_GetPageCount(h)) {
                return Err("No readable pages or page limit exceeded.".into());
            }
            Ok(doc)
        }
    }
    fn page(&self, i: usize) -> R<Page> {
        unsafe {
            if i >= self.count() {
                return Err("No such page".into());
            }
            let p = FPDF_LoadPage(self.h, i as i32);
            if p.is_null() {
                Err("Cannot load page".into())
            } else {
                Ok(Page(p))
            }
        }
    }
    fn count(&self) -> usize {
        unsafe { FPDF_GetPageCount(self.h).max(0) as usize }
    }
    fn locked(&self) -> bool {
        unsafe {
            FPDF_GetSecurityHandlerRevision(self.h) >= 0 || FPDF_GetSignatureCount(self.h) > 0
        }
    }
}
impl Page {
    fn size(&self) -> [i32; 2] {
        unsafe {
            [
                (FPDF_GetPageWidthF(self.0) * 1000.).round() as i32,
                (FPDF_GetPageHeightF(self.0) * 1000.).round() as i32,
            ]
        }
    }
    fn to_pdf(&self, p: Pos2) -> [f32; 2] {
        unsafe {
            let [w, h] = self.size();
            let (mut x, mut y) = (0., 0.);
            FPDF_DeviceToPage(
                self.0,
                0,
                0,
                w,
                h,
                0,
                (p.x * 1000.) as i32,
                (p.y * 1000.) as i32,
                &mut x,
                &mut y,
            );
            [x as f32, y as f32]
        }
    }
    fn screen(&self, x: f64, y: f64) -> Pos2 {
        unsafe {
            let [w, h] = self.size();
            let (mut a, mut b) = (0, 0);
            FPDF_PageToDevice(self.0, 0, 0, w, h, 0, x, y, &mut a, &mut b);
            pos2(a as f32 / 1000., b as f32 / 1000.)
        }
    }
    fn bounds(&self, r: Rect) -> [f32; 4] {
        let [x, y] = self.to_pdf(r.min);
        let [a, b] = self.to_pdf(r.max);
        [x.min(a), y.max(b), x.max(a), y.min(b)]
    }
    fn rect(&self, [l, t, r, b]: [f32; 4]) -> Rect {
        Rect::from_two_pos(self.screen(l as _, t as _), self.screen(r as _, b as _))
    }
    fn text(&self) -> R<Text> {
        unsafe {
            let t = FPDFText_LoadPage(self.0);
            if t.is_null() {
                Err("No selectable text".into())
            } else {
                Ok(Text(t))
            }
        }
    }
    fn appearances(&self) -> R<()> {
        unsafe {
            let b = Bitmap(FPDFBitmap_Create(1, 1, 0));
            if b.0.is_null() {
                return Err("Out of memory".into());
            }
            FPDF_RenderPageBitmap(b.0, self.0, 0, 0, 1, 1, 0, 1);
            Ok(())
        }
    }
}
pub struct Document {
    doc: NativeDoc,
    pub path: PathBuf,
    stamp: Option<SystemTime>,
    undo: Vec<(Arc<Vec<u8>>, u64)>,
    redo: Vec<(Arc<Vec<u8>>, u64)>,
    state: u64,
    saved: u64,
    seq: u64,
}
pub struct Library;
impl Library {
    pub fn new() -> Self {
        unsafe {
            FPDF_InitLibrary();
            FPDF_SetSandBoxPolicy(0, 0)
        }
        Self
    }
}
impl Drop for Library {
    fn drop(&mut self) {
        unsafe { FPDF_DestroyLibrary() }
    }
}
fn stamp(p: &Path) -> Option<SystemTime> {
    fs::metadata(p).and_then(|v| v.modified()).ok()
}
impl Document {
    pub fn open(path: PathBuf, pw: &str) -> R<Self> {
        let data = fs::read(&path).map_err(|e| e.to_string())?;
        Self::load(path, data, pw)
    }
    pub fn load(path: PathBuf, data: Vec<u8>, pw: &str) -> R<Self> {
        let doc = NativeDoc::open(Arc::new(data), pw)?;
        Ok(Self {
            doc,
            stamp: stamp(&path),
            path,
            undo: vec![],
            redo: vec![],
            state: 0,
            saved: 0,
            seq: 0,
        })
    }
    pub fn count(&self) -> usize {
        self.doc.count()
    }
    pub fn data(&self) -> &[u8] {
        &self.doc.bytes
    }
    pub fn meta(&self) -> Meta {
        unsafe {
            let h = self.doc.h;
            let mut sizes = Vec::with_capacity(self.doc.count());
            for i in 0..self.doc.count() {
                let mut v = [0.; 2];
                if FPDF_GetPageSizeByIndexF(h, i as _, &mut v) == 0
                    || v.iter().any(|n| !n.is_finite() || *n <= 0. || *n > 200000.)
                {
                    v = [595., 842.]
                }
                sizes.push(vec2(v[0], v[1]));
            }
            unsafe fn children(
                h: H,
                parent: H,
                depth: usize,
                v: &mut Vec<(String, usize)>,
                limit: &mut usize,
            ) {
                if depth > 20 {
                    return;
                }
                let mut b = FPDFBookmark_GetFirstChild(h, parent);
                while !b.is_null() && *limit > 0 {
                    *limit -= 1;
                    let n = FPDFBookmark_GetTitle(b, nil(), 0);
                    let dest = FPDFBookmark_GetDest(h, b);
                    if !dest.is_null() && n > 0 && n < 64000 {
                        let mut buf = vec![0u16; n as usize / 2 + 1];
                        FPDFBookmark_GetTitle(b, buf.as_mut_ptr().cast(), n);
                        let i = FPDFDest_GetDestPageIndex(h, dest);
                        if i >= 0 {
                            v.push((
                                format!(
                                    "{}{}",
                                    "  ".repeat(depth),
                                    String::from_utf16_lossy(&buf).trim_matches('\0')
                                ),
                                i as usize,
                            ));
                        }
                    }
                    children(h, b, depth + 1, v, limit);
                    b = FPDFBookmark_GetNextSibling(h, b)
                }
            }
            let mut outline = vec![];
            children(h, nil(), 0, &mut outline, &mut 5000);
            let flags = FPDF_GetDocPermissions(h);
            Meta {
                sizes,
                outline,
                locked: self.doc.locked(),
                copy: flags & 16 != 0,
                print: flags & 4 != 0,
                dirty: self.state != self.saved,
                undo: !self.undo.is_empty(),
                redo: !self.redo.is_empty(),
            }
        }
    }
    pub fn print_quality(&self) -> Option<bool> {
        unsafe {
            let flags = FPDF_GetDocPermissions(self.doc.h);
            (flags & 4 != 0)
                .then(|| FPDF_GetSecurityHandlerRevision(self.doc.h) < 3 || flags & 0x800 != 0)
        }
    }
    pub fn render(&self, page: usize, w: usize, h: usize, mode: u8) -> R<ColorImage> {
        self.render_region(page, w, h, mode, None)
    }
    pub fn render_region(
        &self,
        page: usize,
        w: usize,
        h: usize,
        mode: u8,
        region: Option<[usize; 4]>,
    ) -> R<ColorImage> {
        let [x, y, fw, fh] = region.unwrap_or([0, 0, w, h]);
        if fw > 16384 || fh > 16384 || x > fw || y > fh || w > fw - x || h > fh - y {
            return Err("Invalid page region".into());
        }
        let p = self.doc.page(page)?;
        if w == 0 || h == 0 || w > 16384 || h > 16384 || w * h > 18_000_000 {
            return Err("Page resolution out of range".into());
        }
        let mut img = ColorImage::new([w, h], eframe::egui::Color32::WHITE);
        unsafe {
            let buf = img.pixels.as_mut_ptr().cast::<u8>();
            {
                let bm = Bitmap(FPDFBitmap_CreateEx(w as _, h as _, 3, buf, (w * 4) as i32));
                if bm.0.is_null() {
                    return Err("Bitmap allocation failed".into());
                }
                FPDF_RenderPageBitmap(
                    bm.0,
                    p.0,
                    -(x as i32),
                    -(y as i32),
                    fw as _,
                    fh as _,
                    0,
                    crate::printing::render_flags(mode) | if region.is_some() { 0x200 } else { 0 }, // FPDF_RENDER_LIMITEDIMAGECACHE
                );
            }
            for c in std::slice::from_raw_parts_mut(buf, w * h * 4).chunks_exact_mut(4) {
                c[3] = 255;
                if mode >= crate::printing::PRINT && mode & 1 != 0 {
                    // Some PDFium objects, especially annotation appearances, retain colour.
                    let y = ((c[0] as u32 * 77 + c[1] as u32 * 150 + c[2] as u32 * 29 + 128) >> 8)
                        as u8;
                    c[..3].fill(y);
                } else if mode == 1 {
                    for v in &mut c[..3] {
                        *v = 255 - *v
                    }
                } else if mode == 2 {
                    let k = (c[0] as u32 * 77 + c[1] as u32 * 150 + c[2] as u32 * 29) >> 8;
                    c[0] = k as u8;
                    c[1] = (k * 241 / 255) as u8;
                    c[2] = (k * 213 / 255) as u8;
                }
            }
        }
        Ok(img)
    }
    pub fn select(&self, page: usize, range: Option<(Pos2, Pos2)>) -> R<(String, Vec<Rect>)> {
        unsafe {
            let p = self.doc.page(page)?;
            let t = p.text()?;
            let mut boxes = vec![];
            let (start, n) = if let Some((a, b)) = range {
                let get = |v| {
                    let [x, y] = p.to_pdf(v);
                    let index = FPDFText_GetCharIndexAtPos(t.0, x as _, y as _, 5., 6.);
                    if index >= 0 {
                        return index;
                    }
                    // Drag endpoints often land a little beyond a word. Snap to the nearest
                    // character on that line, never across a gap between columns.
                    let mut best = 3200.;
                    let mut result = -1;
                    for j in 0..FPDFText_CountChars(t.0).min(100000) {
                        let (mut l, mut r, mut b, mut u) = (0., 0., 0., 0.);
                        if FPDFText_GetCharBox(t.0, j, &mut l, &mut r, &mut b, &mut u) == 0 {
                            continue;
                        }
                        let bounds = Rect::from_two_pos(p.screen(l, u), p.screen(r, b));
                        if !bounds.is_positive() {
                            continue;
                        }
                        let diff = v - bounds.clamp(v);
                        let score = diff.x * diff.x + 16. * diff.y * diff.y;
                        if diff.y.abs() < 8. && score < best {
                            best = score;
                            result = j
                        }
                    }
                    result
                };
                let (a, b) = (get(a), get(b));
                if a < 0 || b < 0 {
                    return Ok(Default::default());
                }
                let first = a.min(b);
                let count = (a - b).abs() + 1;
                for i in 0..FPDFText_CountRects(t.0, first, count).min(20000) {
                    let (mut l, mut u, mut r, mut d) = (0., 0., 0., 0.);
                    if FPDFText_GetRect(t.0, i, &mut l, &mut u, &mut r, &mut d) != 0 {
                        let area = Rect::from_two_pos(p.screen(l, u), p.screen(r, d));
                        if area.is_positive() {
                            boxes.push(area)
                        }
                    }
                }
                (first, count)
            } else {
                (0, FPDFText_CountChars(t.0))
            };
            if n <= 0 || n > 4_000_000 {
                return Ok(Default::default());
            }
            let mut text = vec![0u16; n as usize * 2 + 2];
            FPDFText_GetText(t.0, start, n, text.as_mut_ptr().cast());
            Ok((
                String::from_utf16_lossy(&text)
                    .trim_end_matches('\0')
                    .to_owned(),
                boxes,
            ))
        }
    }
    pub fn marks(&self, page: usize) -> R<Vec<Mark>> {
        unsafe {
            let p = self.doc.page(page)?;
            let mut marks = vec![];
            for index in 0..FPDFPage_GetAnnotCount(p.0).min(20000) {
                let a = Annot(FPDFPage_GetAnnot(p.0, index));
                if a.0.is_null() {
                    continue;
                }
                let kind = FPDFAnnot_GetSubtype(a.0);
                if !matches!(kind, 1 | 3..=13 | 15) {
                    continue;
                }
                let read = |key: &str| {
                    let k = key.as_ptr();
                    let n = FPDFAnnot_GetStringValue(a.0, k, nil(), 0);
                    if n == 0 || n > 1000000 {
                        return String::new();
                    }
                    let mut b = vec![0u16; n as usize / 2 + 1];
                    FPDFAnnot_GetStringValue(a.0, k, b.as_mut_ptr().cast(), n);
                    String::from_utf16_lossy(&b).trim_matches('\0').to_string()
                };
                let mut r = [0.; 4];
                FPDFAnnot_GetRect(a.0, &mut r);
                marks.push(Mark {
                    page,
                    index,
                    kind,
                    text: read("LumenText\0"),
                    note: read("Contents\0"),
                    area: p.rect(r),
                })
            }
            Ok(marks)
        }
    }
    pub fn run_at(&self, page: usize, at: Pos2) -> R<(i32, String)> {
        unsafe {
            let p = self.doc.page(page)?;
            let t = p.text()?;
            for i in (0..FPDFPage_CountObjects(p.0)).rev() {
                let o = FPDFPage_GetObject(p.0, i);
                if o.is_null() || FPDFPageObj_GetType(o) != 1 {
                    continue;
                }
                let (mut l, mut b, mut r, mut u) = (0., 0., 0., 0.);
                if FPDFPageObj_GetBounds(o, &mut l, &mut b, &mut r, &mut u) != 0
                    && p.rect([l, u, r, b]).expand(3.).contains(at)
                {
                    let n = FPDFTextObj_GetText(o, t.0, nil(), 0);
                    if n > 0 && n < 1000000 {
                        let mut s = vec![0u16; n as usize / 2 + 1];
                        FPDFTextObj_GetText(o, t.0, s.as_mut_ptr().cast(), n);
                        return Ok((
                            i,
                            String::from_utf16_lossy(&s).trim_matches('\0').to_owned(),
                        ));
                    }
                }
            }
            Err("Click a text object on this page.".into())
        }
    }

    pub fn edit(&mut self, e: Edit) -> R<()> {
        self.edit_with_budget(e, false)
    }
    pub fn edit_with_budget(&mut self, e: Edit, eco: bool) -> R<()> {
        use Edit::*;
        if self.doc.locked() {
            return Err("Signed and encrypted PDFs open read-only.".into());
        }
        let perm = unsafe { FPDF_GetDocPermissions(self.doc.h) };
        if perm
            & (if matches!(e, StyledInk { .. } | Mark { .. } | Update(..) | Remove(..) | Erase(..)) {
                32
            } else {
                8
            })
            == 0
        {
            return Err("Document permissions prevent editing.".into());
        }
        if matches!(e, Undo | Redo) {
            let (src, dst) = if matches!(e, Undo) {
                (&mut self.undo, &mut self.redo)
            } else {
                (&mut self.redo, &mut self.undo)
            };
            if let Some((b, id)) = src.last() {
                let doc = NativeDoc::open(b.clone(), "")?;
                dst.push((self.doc.bytes.clone(), self.state));
                self.doc = doc;
                self.state = *id;
                src.pop();
            }
            return Ok(());
        }
        // Mutate a separate native handle. An error or a failed validation leaves the live document intact.
        let trial = NativeDoc::open(self.doc.bytes.clone(), "")?;
        unsafe { mutate(&trial, e)? }
        let next = NativeDoc::open(Arc::new(serialize(trial.h)?), "")?;
        if next.count() != trial.count() {
            return Err("Save validation failed.".into());
        }
        self.redo.clear();
        self.undo.push((self.doc.bytes.clone(), self.state));
        let (steps, mib) = if eco { (5, 16) } else { (12, 64) };
        while self.undo.len() > steps
            || self.undo.len() > 1
                && self.undo.iter().map(|x| x.0.len()).sum::<usize>() > mib * 1024 * 1024
        {
            self.undo.remove(0);
        }
        self.doc = next;
        self.seq += 1;
        self.state = self.seq;
        Ok(())
    }
    pub fn extract(&self, pages: &[usize]) -> R<Vec<u8>> {
        unsafe {
            if self.doc.locked() || FPDF_GetDocPermissions(self.doc.h) & 16 == 0 {
                return Err("Extraction is restricted.".into());
            }
            let h = FPDF_CreateNewDocument();
            if h.is_null() {
                return Err("Cannot create document".into());
            }
            let out = NativeDoc {
                h,
                bytes: Default::default(),
            };
            let nums = indices(&self.doc, pages)?;
            ok(FPDF_ImportPagesByIndex(
                out.h,
                self.doc.h,
                nums.as_ptr(),
                nums.len() as _,
                0,
            ))?;
            let data = NativeDoc::open(Arc::new(serialize(out.h)?), "")?;
            if data.count() != pages.len() {
                return Err("Extraction did not validate.".into());
            }
            Ok((*data.bytes).clone())
        }
    }
    pub fn save(&mut self, path: PathBuf, backup: bool) -> R<()> {
        if self.path == path && stamp(&path) != self.stamp {
            return Err("File changed on disk. Use Save as to preserve the other changes.".into());
        }
        atomic(&path, self.data(), backup)?;
        self.stamp = stamp(&path);
        self.path = path;
        self.saved = self.state;
        Ok(())
    }
}
#[cfg(target_os = "linux")]
pub use crate::platform::atomic;
#[cfg(windows)]
pub fn atomic(path: &Path, data: &[u8], backup: bool) -> R<()> {
    use std::io::Write;
    let tmp = path.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut file = fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
    let res = (|| -> std::io::Result<()> {
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        if backup && path.exists() {
            let mut name = path.as_os_str().to_owned();
            name.push(".bak");
            fs::copy(path, PathBuf::from(name))?;
        }
        fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = fs::remove_file(tmp);
    }
    res.map_err(|e| e.to_string())
}
fn indices(d: &NativeDoc, pages: &[usize]) -> R<Vec<i32>> {
    if pages.is_empty() || pages.iter().any(|i| *i >= d.count()) {
        return Err("Invalid page range".into());
    }
    Ok(pages.iter().map(|i| *i as i32).collect())
}
unsafe fn set(a: H, key: &'static [u8], v: &str) -> R<()> {
    ok(FPDFAnnot_SetStringValue(a, key.as_ptr(), wide(v).as_ptr()))
}
unsafe fn paint(a: H, [r, g, b]: [u8; 3], opacity: u8, note: &str) -> R<()> {
    ok(FPDFAnnot_SetColor(
        a,
        0,
        r as _,
        g as _,
        b as _,
        opacity as _,
    ))?;
    set(a, b"LumenColor\0", &format!("#FF{r:02X}{g:02X}{b:02X}"))?;
    set(a, b"Contents\0", note)
}
unsafe fn mutate(d: &NativeDoc, edit: Edit) -> R<()> {
    use Edit::*;
    let h = d.h;
    match edit {
        StyledInk {page,points,rgb,width,nib} => {
            let paths=crate::ink::paths(&points,width,nib);
            if paths.is_empty() {return Err("Draw a stroke on the page".into());}
            let p=d.page(page)?;
            let area=paths.iter().fold(Rect::NOTHING,|r,path|r.union(Rect::from_points(&path.points).expand(path.width)));
            let a=Annot(FPDFPage_CreateAnnot(p.0,15));
            if a.0.is_null(){return Err("Cannot create ink".into());}
            ok(FPDFAnnot_SetRect(a.0,&p.bounds(area)))?;
            let mut pts:Vec<_>=points.iter().map(|v|p.to_pdf(*v)).collect();
            if pts.len()==1{pts.push([pts[0][0]+0.01,pts[0][1]]);}
            if FPDFAnnot_AddInkStroke(a.0,pts.as_ptr(),pts.len())<0{return Err("Cannot write ink".into());}
            paint(a.0,rgb,255,"")?;
            ok(FPDFAnnot_SetBorder(a.0,0.,0.,width))?;
            ok(FPDFAnnot_SetFlags(a.0,4))?;
            set(a.0,b"T\0","LUMEN PDF")?;
            set(a.0,b"LumenNib\0",&nib.min(7).to_string())?;
            set(a.0,b"LumenText\0",crate::ink::NAMES[nib.min(7)])?;
            // One filled path for variable-width strokes, or at most five
            // continuous paths for layered brushes. No object per input point.
            let variable=matches!(nib,1|3|4|5);
            let append=|object:H|->R<()> {if FPDFAnnot_AppendObject(a.0,object)==0{FPDFPageObj_Destroy(object);Err("Cannot save brush appearance".into())}else{Ok(())}};
            if variable {
                let [start_x,start_y]=p.to_pdf(paths[0].points[0]);
                let obj=FPDFPageObj_CreateNewPath(start_x,start_y);
                if obj.is_null(){return Err("Cannot create brush path".into());}
                let build=(||->R<()>{
                    for path in &paths {
                        let from=path.points[0];let to=path.points[1];
                        let normal=(to-from).normalized().rot90()*path.width*0.5;
                        let polygon=|points:&[Pos2]|->R<()> {
                            for (index,v) in points.iter().enumerate(){let [x,y]=p.to_pdf(*v);ok(if index==0{FPDFPath_MoveTo(obj,x,y)}else{FPDFPath_LineTo(obj,x,y)})?;}
                            ok(FPDFPath_Close(obj))
                        };
                        polygon(&[from+normal,to+normal,to-normal,from-normal])?;
                        for center in [from,to] {
                            let ring:Vec<_>=(0..12).map(|i|center+vec2((i as f32*std::f32::consts::TAU/12.).cos(),(i as f32*std::f32::consts::TAU/12.).sin())*(path.width*0.5)).collect();
                            // Same winding as the segment quad: union, never holes.
                            polygon(&ring)?;
                        }
                    }
                    ok(FPDFPageObj_SetFillColor(obj,rgb[0] as _,rgb[1] as _,rgb[2] as _,255))?;
                    ok(FPDFPath_SetDrawMode(obj,2,0))
                })();
                if let Err(error)=build {FPDFPageObj_Destroy(obj);return Err(error);}
                append(obj)?;
            } else {
                for path in paths {
                    let [x,y]=p.to_pdf(path.points[0]);let obj=FPDFPageObj_CreateNewPath(x,y);
                    if obj.is_null(){return Err("Cannot create brush path".into());}
                    let build=(||->R<()>{
                        for v in path.points.iter().skip(1){let [x,y]=p.to_pdf(*v);ok(FPDFPath_LineTo(obj,x,y))?;}
                        ok(FPDFPageObj_SetStrokeColor(obj,rgb[0] as _,rgb[1] as _,rgb[2] as _,path.alpha as _))?;
                        ok(FPDFPageObj_SetStrokeWidth(obj,path.width))?;ok(FPDFPageObj_SetLineCap(obj,1))?;ok(FPDFPageObj_SetLineJoin(obj,1))?;
                        ok(FPDFPath_SetDrawMode(obj,0,1))
                    })();
                    if let Err(error)=build{FPDFPageObj_Destroy(obj);return Err(error);}
                    append(obj)?;
                }
            }
            p.appearances()?
        }
        Mark {
            page,
            kind,
            rects,
            points,
            rgb,
            opacity,
            width,
            text,
            note,
        } => {
            let p = d.page(page)?;
            let mut area = rects.iter().copied().fold(Rect::NOTHING, |a, r| a.union(r));
            if kind == 15 {
                if points.len() < 2 {
                    return Err("Draw a longer stroke".into());
                }
                area = Rect::from_points(&points).expand(width)
            }
            if !area.is_positive() || !area.is_finite() {
                return Err("Select an area on the page.".into());
            }
            {
                let a = Annot(FPDFPage_CreateAnnot(p.0, kind));
                if a.0.is_null() {
                    return Err("Unsupported annotation".into());
                }
                ok(FPDFAnnot_SetRect(a.0, &p.bounds(area)))?;
                if matches!(kind, 9..=12) {
                    for r in rects {
                        let [a1, b1] = p.to_pdf(r.left_top());
                        let [a2, b2] = p.to_pdf(r.right_top());
                        let [a3, b3] = p.to_pdf(r.left_bottom());
                        let [a4, b4] = p.to_pdf(r.right_bottom());
                        ok(FPDFAnnot_AppendAttachmentPoints(
                            a.0,
                            &[a1, b1, a2, b2, a3, b3, a4, b4],
                        ))?;
                    }
                } else {
                    if kind == 15 {
                        let pts: Vec<_> = points.into_iter().map(|v| p.to_pdf(v)).collect();
                        if FPDFAnnot_AddInkStroke(a.0, pts.as_ptr(), pts.len()) < 0 {
                            return Err("Cannot write stroke".into());
                        }
                    }
                    FPDFAnnot_SetBorder(a.0, 0., 0., width);
                }
                paint(a.0, rgb, opacity, &note)?;
                FPDFAnnot_SetFlags(a.0, 4);
                set(a.0, b"T\0", "LUMEN PDF")?;
                set(a.0, b"LumenText\0", &text)?;
                #[cfg(target_os = "linux")]
                set(a.0, b"CreationDate\0", &crate::platform::pdf_date()?)?;
                #[cfg(windows)]
                {
                    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
                    windows_sys::Win32::System::SystemInformation::GetSystemTime(&mut t);
                    set(
                        a.0,
                        b"CreationDate\0",
                        &format!(
                            "D:{:04}{:02}{:02}{:02}{:02}{:02}Z",
                            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
                        ),
                    )?;
                }
            }
            p.appearances()?
        }
        Update(m, rgb, note) => {
            let p = d.page(m.page)?;
            {
                let a = Annot(FPDFPage_GetAnnot(p.0, m.index));
                if a.0.is_null() {
                    return Err("Annotation no longer exists".into());
                }
                if FPDFAnnot_GetStringValue(a.0,b"LumenNib\0".as_ptr(),nil(),0)>2 {
                    for index in 0..FPDFAnnot_GetObjectCount(a.0) {
                        let obj=FPDFAnnot_GetObject(a.0,index);
                        let (mut r,mut g,mut b,mut alpha)=(0,0,0,255);
                        if FPDFPageObj_GetStrokeColor(obj,&mut r,&mut g,&mut b,&mut alpha)!=0 {ok(FPDFPageObj_SetStrokeColor(obj,rgb[0] as _,rgb[1] as _,rgb[2] as _,alpha))?;}
                        if FPDFPageObj_GetFillColor(obj,&mut r,&mut g,&mut b,&mut alpha)!=0 {ok(FPDFPageObj_SetFillColor(obj,rgb[0] as _,rgb[1] as _,rgb[2] as _,alpha))?;}
                        ok(FPDFAnnot_UpdateObject(a.0,obj))?;
                    }
                    set(a.0,b"Contents\0",&note)?;
                } else {
                    FPDFAnnot_SetAP(a.0, 0, nil());
                    paint(a.0, rgb, if m.kind == 9 { 110 } else { 255 }, &note)?;
                }
            }
            p.appearances()?
        }
        Remove(m) => ok(FPDFPage_RemoveAnnot(d.page(m.page)?.0, m.index))?,
        Erase(i, at) => {
            let p = d.page(i)?;
            for j in (0..FPDFPage_GetAnnotCount(p.0)).rev() {
                let a = Annot(FPDFPage_GetAnnot(p.0, j));
                let mut r = [0.; 4];
                if !a.0.is_null()
                    && matches!(FPDFAnnot_GetSubtype(a.0), 1 | 5 | 6 | 9..=12 | 15)
                    && FPDFAnnot_GetRect(a.0, &mut r) != 0
                    && p.rect(r).expand(2.).contains(at)
                {
                    drop(a);
                    return ok(FPDFPage_RemoveAnnot(p.0, j));
                }
            }
            return Err("No mark at this point.".into());
        }
        Text(i, at, s, size, [r, g, b]) => {
            if s.is_empty() || !s.bytes().all(|c| (32..127).contains(&c)) {
                return Err("Added text supports printable ASCII.".into());
            }
            let p = d.page(i)?;
            let o = FPDFPageObj_NewTextObj(h, b"Helvetica\0".as_ptr(), size);
            if o.is_null() {
                return Err("Cannot load the font".into());
            }
            if FPDFText_SetText(o, wide(&s).as_ptr()) == 0 {
                FPDFPageObj_Destroy(o);
                return Err("Cannot insert text".into());
            }
            FPDFPageObj_SetFillColor(o, r as _, g as _, b as _, 255);
            let [x, y] = p.to_pdf(at);
            let [a, b] = p.to_pdf(at + vec2(1., 0.));
            let [c, f] = p.to_pdf(at - vec2(0., 1.));
            FPDFPageObj_Transform(
                o,
                (a - x) as _,
                (b - y) as _,
                (c - x) as _,
                (f - y) as _,
                x as _,
                y as _,
            );
            FPDFPage_InsertObject(p.0, o);
            ok(FPDFPage_GenerateContent(p.0))?
        }
        Replace(i, j, s) => {
            let p = d.page(i)?;
            let o = FPDFPage_GetObject(p.0, j);
            if o.is_null() || FPDFPageObj_GetType(o) != 1 {
                return Err("Select the text again.".into());
            }
            if s.is_empty() {
                ok(FPDFPage_RemoveObject(p.0, o))?;
                FPDFPageObj_Destroy(o)
            } else {
                let f = FPDFTextObj_GetFont(o);
                let mut buf = [0u8; 256];
                FPDFFont_GetBaseFontName(f, buf.as_mut_ptr(), buf.len());
                let standard = FPDFFont_GetIsEmbedded(f) == 0
                    && matches!(
                        String::from_utf8_lossy(&buf).trim_end_matches('\0'),
                        "Helvetica"
                            | "Courier"
                            | "Times-Roman"
                            | "Times-Bold"
                            | "Times-Italic"
                            | "Helvetica-Bold"
                            | "Helvetica-Oblique"
                    );
                let t = p.text()?;
                let mut chars = std::collections::HashSet::new();
                for k in 0..FPDFText_CountChars(t.0) {
                    let obj = FPDFText_GetTextObject(t.0, k);
                    if !obj.is_null() && FPDFTextObj_GetFont(obj) == f {
                        chars.insert(FPDFText_GetUnicode(t.0, k));
                    }
                }
                drop(t);
                if s.chars().any(|c| {
                    c.is_control() || !chars.contains(&(c as u32)) && !(standard && c.is_ascii())
                }) {
                    return Err("Original font lacks a verified character. Use Add text.".into());
                }
                ok(FPDFText_SetText(o, wide(&s).as_ptr()))?
            }
            ok(FPDFPage_GenerateContent(p.0))?
        }
        Image(i, r, mut img) => {
            let p = d.page(i)?;
            let (w, hgt) = img.dimensions();
            for v in img.pixels_mut() {
                v.0.swap(0, 2);
                if v.0[..3].iter().all(|&c| c >= 245) {
                    v.0[3] = 0
                }
            }
            let bm = Bitmap(FPDFBitmap_CreateEx(
                w as _,
                hgt as _,
                4,
                img.as_mut_ptr(),
                w as i32 * 4,
            ));
            if bm.0.is_null() {
                return Err("Image error".into());
            }
            let o = FPDFPageObj_NewImageObj(h);
            if o.is_null() {
                return Err("Image error".into());
            }
            if FPDFImageObj_SetBitmap(nil(), 0, o, bm.0) == 0 {
                FPDFPageObj_Destroy(o);
                return Err("Image insertion failed".into());
            }
            let [x, y] = p.to_pdf(r.left_bottom());
            let [a, b] = p.to_pdf(r.right_bottom());
            let [c, f] = p.to_pdf(r.left_top());
            FPDFPageObj_Transform(
                o,
                (a - x) as _,
                (b - y) as _,
                (c - x) as _,
                (f - y) as _,
                x as _,
                y as _,
            );
            FPDFPage_InsertObject(p.0, o);
            ok(FPDFPage_GenerateContent(p.0))?
        }
        Rotate(v) => {
            for i in v {
                let p = d.page(i)?;
                FPDFPage_SetRotation(p.0, (FPDFPage_GetRotation(p.0) + 1) % 4)
            }
        }
        Delete(mut v) => {
            v.sort_unstable();
            v.dedup();
            if v.len() >= d.count() {
                return Err("Keep at least one page.".into());
            }
            for i in indices(d, &v)?.into_iter().rev() {
                FPDFPage_Delete(h, i)
            }
        }
        Move(v, dest) => {
            let nums = indices(d, &v)?;
            ok(FPDF_MovePages(h, nums.as_ptr(), nums.len() as _, dest as _))?
        }
        Blank(i) => {
            let p = Page(FPDFPage_New(h, i as _, 595., 842.));
            if p.0.is_null() {
                return Err("Cannot add page".into());
            }
            ok(FPDFPage_GenerateContent(p.0))?
        }
        Duplicate(v) => {
            let copy = NativeDoc::open(d.bytes.clone(), "")?;
            let a = indices(d, &v)?;
            ok(FPDF_ImportPagesByIndex(
                h,
                copy.h,
                a.as_ptr(),
                a.len() as _,
                a[a.len() - 1] + 1,
            ))?
        }
        Insert(i, path) => {
            let other = Document::open(path, "")?;
            if other.doc.locked() {
                return Err("Source document is protected".into());
            }
            let a: Vec<_> = (0..other.doc.count() as i32).collect();
            ok(FPDF_ImportPagesByIndex(
                h,
                other.doc.h,
                a.as_ptr(),
                a.len() as _,
                i as _,
            ))?
        }
        Crop(i, r) => {
            let p = d.page(i)?;
            if r.width() < 5. || r.height() < 5. {
                return Err("Select a larger crop".into());
            }
            let [l, t, right, b] = p.bounds(r);
            FPDFPage_SetCropBox(p.0, l, b, right, t)
        }
        Undo | Redo => unreachable!(),
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Page(usize),
    Web(Arc<str>),
}
pub struct PageLink {
    pub rect: Rect,
    pub target: Target,
}
struct WebLinks(H);
impl Drop for WebLinks {
    fn drop(&mut self) {
        unsafe { FPDFLink_CloseWebLinks(self.0) }
    }
}
impl Document {
    fn link_target(&self, link: H) -> Option<Target> {
        unsafe {
            let doc = self.doc.h;
            let mut dest = FPDFLink_GetDest(doc, link);
            if dest.is_null() {
                let action = FPDFLink_GetAction(link);
                if action.is_null() {
                    return None;
                }
                match FPDFAction_GetType(action) {
                    1 => dest = FPDFAction_GetDest(doc, action),
                    3 => {
                        let n = FPDFAction_GetURIPath(doc, action, nil(), 0);
                        if !(2..=8193).contains(&n) {
                            return None;
                        }
                        let mut buf = vec![0u8; n as usize];
                        if FPDFAction_GetURIPath(doc, action, buf.as_mut_ptr(), n) != n {
                            return None;
                        }
                        let value = std::str::from_utf8(&buf).ok()?.trim_end_matches('\0');
                        return Some(Target::Web(
                            crate::web::address(value).ok()?.as_str().into(),
                        ));
                    }
                    _ => return None,
                }
            }
            if dest.is_null() {
                return None;
            }
            let index = FPDFDest_GetDestPageIndex(doc, dest) as usize;
            (index < self.count()).then_some(Target::Page(index))
        }
    }
    pub fn links(&self, page: usize) -> R<Vec<PageLink>> {
        let p = self.doc.page(page)?;
        let mut links = Vec::new();
        // Native annotations take priority over plain URLs in the text layer.
        // Bound both counts and strings on untrusted or unusually dense pages.
        unsafe {
            let mut index = 0;
            let mut link = nil();
            for _ in 0..1024 {
                if FPDFLink_Enumerate(p.0, &mut index, &mut link) == 0 || link.is_null() {
                    break;
                }
                let mut r = [0.; 4];
                if FPDFLink_GetAnnotRect(link, &mut r) == 0 || !r.iter().all(|x| x.is_finite()) {
                    continue;
                }
                let Some(target) = self.link_target(link) else {
                    continue;
                };
                let rect = Rect::from_two_pos(
                    p.screen(r[0] as _, r[1] as _),
                    p.screen(r[2] as _, r[3] as _),
                );
                links.push(PageLink { rect, target });
            }
            let Ok(text) = p.text() else { return Ok(links) };
            if !(1..=100_000).contains(&FPDFText_CountChars(text.0)) {
                return Ok(links);
            }
            let handle = FPDFLink_LoadWebLinks(text.0);
            if handle.is_null() {
                return Ok(links);
            }
            let urls = WebLinks(handle);
            for j in 0..FPDFLink_CountWebLinks(urls.0).min(512) {
                let n = FPDFLink_GetURL(urls.0, j, nil(), 0);
                if !(2..=8193).contains(&n) {
                    continue;
                }
                let mut buf = vec![0u16; n as usize];
                if FPDFLink_GetURL(urls.0, j, buf.as_mut_ptr(), n) != n {
                    continue;
                }
                let Ok(url) =
                    crate::web::address(String::from_utf16_lossy(&buf).trim_end_matches('\0'))
                else {
                    continue;
                };
                let target = Target::Web(url.as_str().into());
                for i in 0..FPDFLink_CountRects(urls.0, j).min(32) {
                    let (mut l, mut t, mut r, mut b) = (0., 0., 0., 0.);
                    if FPDFLink_GetRect(urls.0, j, i, &mut l, &mut t, &mut r, &mut b) != 0 {
                        links.push(PageLink {
                            rect: Rect::from_two_pos(p.screen(l, t), p.screen(r, b)),
                            target: target.clone(),
                        });
                    }
                }
            }
        }
        Ok(links)
    }
}
