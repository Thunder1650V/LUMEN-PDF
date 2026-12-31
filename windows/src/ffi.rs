//! Desktop PDFium bindings. C unsigned long is 32-bit on Windows and 64-bit on Linux x86-64.
#![allow(dead_code, non_snake_case)]
use std::ffi::c_ulong;
pub type H = *mut std::ffi::c_void;
#[repr(C)]
pub struct Writer {
    pub version: i32,
    pub write: unsafe extern "C" fn(*mut Writer, *const u8, c_ulong) -> i32,
    pub bytes: *mut std::ffi::c_void,
}
#[cfg_attr(windows, link(name = "pdfium", kind = "raw-dylib"))]
#[cfg_attr(target_os = "linux", link(name = "pdfium"))]
extern "C" {
    pub fn FPDF_DestroyLibrary();
    pub fn FPDF_GetPageSizeByIndexF(doc: H, i: i32, size: *mut [f32; 2]) -> i32;
    pub fn FPDFBitmap_CreateEx(w: i32, h: i32, format: i32, buf: *mut u8, stride: i32) -> H;
    pub fn FPDF_InitLibrary() -> ();
    pub fn FPDF_SetSandBoxPolicy(policy_: c_ulong, enable_: i32) -> ();
    pub fn FPDF_LoadMemDocument64(data_: H, size_: usize, password_: *const u8) -> H;
    pub fn FPDF_GetLastError() -> c_ulong;
    pub fn FPDF_CloseDocument(doc_: H) -> ();
    pub fn FPDF_GetPageCount(doc_: H) -> i32;
    pub fn FPDF_GetDocPermissions(doc_: H) -> c_ulong;
    pub fn FPDF_GetSecurityHandlerRevision(doc_: H) -> i32;
    pub fn FPDF_GetSignatureCount(doc_: H) -> i32;
    pub fn FPDF_LoadPage(doc_: H, index_: i32) -> H;
    pub fn FPDF_ClosePage(page_: H) -> ();
    pub fn FPDF_GetPageWidthF(page_: H) -> f32;
    pub fn FPDF_GetPageHeightF(page_: H) -> f32;
    pub fn FPDFPage_GetRotation(page_: H) -> i32;
    pub fn FPDFPage_SetRotation(page_: H, rotation_: i32) -> ();
    pub fn FPDF_PageToDevice(
        page_: H,
        sx_: i32,
        sy_: i32,
        w_: i32,
        h_: i32,
        rot_: i32,
        x_: f64,
        y_: f64,
        dx_: *mut i32,
        dy_: *mut i32,
    ) -> i32;
    pub fn FPDF_DeviceToPage(
        page_: H,
        sx_: i32,
        sy_: i32,
        w_: i32,
        h_: i32,
        rot_: i32,
        x_: i32,
        y_: i32,
        px_: *mut f64,
        py_: *mut f64,
    ) -> i32;
    pub fn FPDFBitmap_Create(width_: i32, height_: i32, alpha_: i32) -> H;
    pub fn FPDFBitmap_Destroy(bitmap_: H) -> ();
    pub fn FPDFBitmap_GetBuffer(bitmap_: H) -> H;
    pub fn FPDFBitmap_GetStride(bitmap_: H) -> i32;
    pub fn FPDFBitmap_FillRect(bitmap_: H, l_: i32, t_: i32, w_: i32, h_: i32, color_: c_ulong) -> i32;
    pub fn FPDF_RenderPageBitmap(
        bitmap_: H,
        page_: H,
        sx_: i32,
        sy_: i32,
        w_: i32,
        h_: i32,
        rot_: i32,
        flags_: i32,
    ) -> ();
    pub fn FPDFText_LoadPage(page_: H) -> H;
    pub fn FPDFText_ClosePage(text_: H) -> ();
    pub fn FPDFText_CountChars(text_: H) -> i32;
    pub fn FPDFText_GetUnicode(text_: H, index_: i32) -> u32;
    pub fn FPDFText_GetCharBox(
        text_: H,
        index_: i32,
        l_: *mut f64,
        r_: *mut f64,
        b_: *mut f64,
        t_: *mut f64,
    ) -> i32;
    pub fn FPDFText_GetTextObject(text_: H, index_: i32) -> H;
    pub fn FPDFText_GetCharIndexAtPos(text_: H, x_: f64, y_: f64, xtol_: f64, ytol_: f64) -> i32;
    pub fn FPDFText_GetText(text_: H, start_: i32, count_: i32, buffer_: *mut u8) -> i32;
    pub fn FPDFText_CountRects(text_: H, start_: i32, count_: i32) -> i32;
    pub fn FPDFText_GetRect(
        text_: H,
        rect_: i32,
        l_: *mut f64,
        t_: *mut f64,
        r_: *mut f64,
        b_: *mut f64,
    ) -> i32;
    pub fn FPDFPage_GetAnnotCount(page_: H) -> i32;
    pub fn FPDFPage_GetAnnot(page_: H, index_: i32) -> H;
    pub fn FPDFPage_CreateAnnot(page_: H, subtype_: i32) -> H;
    pub fn FPDFPage_CloseAnnot(annot_: H) -> ();
    pub fn FPDFPage_RemoveAnnot(page_: H, index_: i32) -> i32;
    pub fn FPDFAnnot_GetSubtype(annot_: H) -> i32;
    pub fn FPDFAnnot_SetRect(annot_: H, rect_: *const [f32; 4]) -> i32;
    pub fn FPDFAnnot_GetRect(annot_: H, rect_: *mut [f32; 4]) -> i32;
    pub fn FPDFAnnot_SetColor(annot_: H, type_: i32, r_: u32, g_: u32, b_: u32, a_: u32) -> i32;
    pub fn FPDFAnnot_GetColor(
        annot_: H,
        type_: i32,
        r_: *mut u32,
        g_: *mut u32,
        b_: *mut u32,
        a_: *mut u32,
    ) -> i32;
    pub fn FPDFAnnot_AppendAttachmentPoints(annot_: H, quad_: *const [f32; 8]) -> i32;
    pub fn FPDFAnnot_CountAttachmentPoints(annot_: H) -> usize;
    pub fn FPDFAnnot_GetAttachmentPoints(annot_: H, index_: usize, quad_: *mut [f32; 8]) -> i32;
    pub fn FPDFAnnot_SetAttachmentPoints(annot_: H, index_: usize, quad_: *const [f32; 8]) -> i32;
    pub fn FPDFAnnot_SetStringValue(annot_: H, key_: *const u8, value_: *const u16) -> i32;
    pub fn FPDFAnnot_GetStringValue(
        annot_: H,
        key_: *const u8,
        buffer_: *mut u8,
        length_: c_ulong,
    ) -> c_ulong;
    pub fn FPDFAnnot_SetFlags(annot_: H, flags_: i32) -> i32;
    pub fn FPDFAnnot_SetBorder(annot_: H, h_: f32, v_: f32, width_: f32) -> i32;
    pub fn FPDFAnnot_AddInkStroke(annot_: H, points_: *const [f32; 2], count_: usize) -> i32;
    pub fn FPDFAnnot_SetAP(annot_: H, mode_: i32, value_: *const u16) -> i32;
    pub fn FPDFAnnot_AppendObject(annot: H, object: H) -> i32;
    pub fn FPDFAnnot_GetObjectCount(annot: H) -> i32;
    pub fn FPDFAnnot_GetObject(annot: H, index: i32) -> H;
    pub fn FPDFAnnot_UpdateObject(annot: H, object: H) -> i32;
    pub fn FPDFPageObj_CreateNewPath(x: f32, y: f32) -> H;
    pub fn FPDFPath_MoveTo(object: H, x: f32, y: f32) -> i32;
    pub fn FPDFPath_LineTo(object: H, x: f32, y: f32) -> i32;
    pub fn FPDFPath_Close(object: H) -> i32;
    pub fn FPDFPath_SetDrawMode(object: H, fill: i32, stroke: i32) -> i32;
    pub fn FPDFPageObj_SetStrokeWidth(object: H, width: f32) -> i32;
    pub fn FPDFPageObj_SetLineCap(object: H, cap: i32) -> i32;
    pub fn FPDFPageObj_SetLineJoin(object: H, join: i32) -> i32;
    pub fn FPDFPageObj_SetStrokeColor(object: H, r: u32, g: u32, b: u32, a: u32) -> i32;
    pub fn FPDFPageObj_GetStrokeColor(object: H, r: *mut u32, g: *mut u32, b: *mut u32, a: *mut u32) -> i32;
    pub fn FPDF_SaveAsCopy(doc_: H, writer_: *mut Writer, flags_: c_ulong) -> i32;
    pub fn FPDF_CreateNewDocument() -> H;
    pub fn FPDFPage_New(doc_: H, index_: i32, width_: f64, height_: f64) -> H;
    pub fn FPDFPage_Delete(doc_: H, index_: i32) -> ();
    pub fn FPDF_ImportPagesByIndex(
        dest_: H,
        src_: H,
        indices_: *const i32,
        length_: c_ulong,
        index_: i32,
    ) -> i32;
    pub fn FPDF_MovePages(doc_: H, indices_: *const i32, length_: c_ulong, dest_: i32) -> i32;
    pub fn FPDFPage_GenerateContent(page_: H) -> i32;
    pub fn FPDFPage_SetCropBox(page_: H, l_: f32, b_: f32, r_: f32, t_: f32) -> ();
    pub fn FPDFPage_CountObjects(page_: H) -> i32;
    pub fn FPDFPage_GetObject(page_: H, index_: i32) -> H;
    pub fn FPDFPageObj_GetType(obj_: H) -> i32;
    pub fn FPDFPageObj_GetBounds(
        obj_: H,
        l_: *mut f32,
        b_: *mut f32,
        r_: *mut f32,
        t_: *mut f32,
    ) -> i32;
    pub fn FPDFPageObj_GetMatrix(obj_: H, matrix_: *mut [f32; 6]) -> i32;
    pub fn FPDFPageObj_SetMatrix(obj_: H, matrix_: *const [f32; 6]) -> i32;
    pub fn FPDFTextObj_GetFont(obj_: H) -> H;
    pub fn FPDFTextObj_GetFontSize(obj_: H, size_: *mut f32) -> i32;
    pub fn FPDFTextObj_GetText(obj_: H, textPage_: H, buffer_: *mut u8, length_: c_ulong) -> c_ulong;
    pub fn FPDFFont_GetBaseFontName(font_: H, buffer_: *mut u8, length_: usize) -> usize;
    pub fn FPDFFont_GetIsEmbedded(font_: H) -> i32;
    pub fn FPDFFont_GetWeight(font_: H) -> i32;
    pub fn FPDFText_SetText(obj_: H, text_: *const u16) -> i32;
    pub fn FPDFPage_InsertObject(page_: H, obj_: H) -> ();
    pub fn FPDFPage_RemoveObject(page_: H, obj_: H) -> i32;
    pub fn FPDFPageObj_Destroy(obj_: H) -> ();
    pub fn FPDFPageObj_NewTextObj(doc_: H, font_: *const u8, size_: f32) -> H;
    pub fn FPDFPageObj_NewImageObj(doc_: H) -> H;
    pub fn FPDFText_LoadFont(doc_: H, data_: *mut u8, size_: u32, type_: i32, cid_: i32) -> H;
    pub fn FPDFPageObj_CreateTextObj(doc_: H, font_: H, size_: f32) -> H;
    pub fn FPDFFont_Close(font_: H) -> ();
    pub fn FPDFImageObj_SetBitmap(pages_: *mut H, count_: i32, image_: H, bitmap_: H) -> i32;
    pub fn FPDFPageObj_Transform(
        obj_: H,
        a_: f64,
        b_: f64,
        c_: f64,
        d_: f64,
        e_: f64,
        f_: f64,
    ) -> ();
    pub fn FPDFPageObj_SetFillColor(obj_: H, r_: u32, g_: u32, b_: u32, a_: u32) -> i32;
    pub fn FPDFPageObj_GetFillColor(
        obj_: H,
        r_: *mut u32,
        g_: *mut u32,
        b_: *mut u32,
        a_: *mut u32,
    ) -> i32;
    pub fn FPDFBookmark_GetFirstChild(doc_: H, bookmark_: H) -> H;
    pub fn FPDFBookmark_GetNextSibling(doc_: H, bookmark_: H) -> H;
    pub fn FPDFBookmark_GetTitle(bookmark_: H, buffer_: *mut u8, length_: c_ulong) -> c_ulong;
    pub fn FPDFBookmark_GetDest(doc_: H, bookmark_: H) -> H;
    pub fn FPDFDest_GetDestPageIndex(doc_: H, dest_: H) -> i32;
    pub fn FPDFLink_GetLinkAtPoint(page_: H, x_: f64, y_: f64) -> H;
    pub fn FPDFLink_GetDest(doc_: H, link_: H) -> H;
    pub fn FPDFLink_Enumerate(page: H, pos: *mut i32, link: *mut H) -> i32;
    pub fn FPDFLink_GetAnnotRect(link: H, rect: *mut [f32; 4]) -> i32;
    pub fn FPDFAction_GetDest(doc: H, action: H) -> H;
    pub fn FPDFLink_LoadWebLinks(text: H) -> H;
    pub fn FPDFLink_CloseWebLinks(links: H);
    pub fn FPDFLink_CountWebLinks(links: H) -> i32;
    pub fn FPDFLink_GetURL(links: H, index: i32, buf: *mut u16, len: i32) -> i32;
    pub fn FPDFLink_CountRects(links: H, index: i32) -> i32;
    pub fn FPDFLink_GetRect(
        links: H,
        index: i32,
        rect: i32,
        left: *mut f64,
        top: *mut f64,
        right: *mut f64,
        bottom: *mut f64,
    ) -> i32;
    pub fn FPDFLink_GetAction(link_: H) -> H;
    pub fn FPDFAction_GetType(action_: H) -> c_ulong;
    pub fn FPDFAction_GetURIPath(doc_: H, action_: H, buffer_: *mut u8, length_: c_ulong) -> c_ulong;
}
