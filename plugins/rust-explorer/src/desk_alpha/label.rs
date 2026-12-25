use super::*;
use std::result::Result::Ok;
use super::font::{desktop_logfont, wrap_label, wrap_lines_ranges, WrapLine};
use super::input::{desk_list_sub};
use super::render::{render_core};
use std::{mem::size_of, ptr};
use crate::wm::WM_DESK_RENDER;

/// Draws the wrapped, centred label with GDI (hinted glyphs, grayscale AA) into a white-on-black DIB
/// and returns its coverage as an alpha mask. The label is `max_w` wide, uses the font's own line
/// height, and is limited to `lines` lines with `…` on the last line when the text does not fit.
unsafe fn gdi_text_mask(lf: &LOGFONTW, text: &str, max_w: i32, lines: u8, pad: i32) -> Option<(Vec<u8>, i32, i32, i32)> {
    let hdc = CreateCompatibleDC(ptr::null_mut());
    if hdc.is_null() { return None; }
    let hfont = CreateFontIndirectW(lf);
    if hfont.is_null() { DeleteDC(hdc); return None; }
    let old_font = SelectObject(hdc, hfont as HGDIOBJ);
    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, 0x00FF_FFFF); // COLORREF 0x00BBGGRR: white
    let mut tm: TEXTMETRICW = std::mem::zeroed();
    GetTextMetricsW(hdc, &mut tm);
    let line_h = (tm.tmHeight + tm.tmExternalLeading).max(1);
    let measure = move |s: &str| -> i32 {
        let u: Vec<u16> = s.encode_utf16().collect();
        let mut sz: SIZE = std::mem::zeroed();
        GetTextExtentPoint32W(hdc, u.as_ptr(), u.len() as i32, &mut sz);
        sz.cx
    };
    let wrapped = wrap_label(text, max_w, lines as usize, &measure);
    let measured_h = line_h * wrapped.len() as i32;
    let (bw, bh) = (max_w + pad * 2, measured_h + pad * 2 + 2);
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: bw, biHeight: -bh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
    let mut bits: *mut std::ffi::c_void = ptr::null_mut();
    let bmp = CreateDIBSection(hdc, &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
    if bmp.is_null() || bits.is_null() {
        SelectObject(hdc, old_font); DeleteObject(hfont as HGDIOBJ); DeleteDC(hdc);
        return None;
    }
    let old_bmp = SelectObject(hdc, bmp as HGDIOBJ);
    std::ptr::write_bytes(bits as *mut u8, 0, (bw * bh) as usize * 4);
    for (i, line) in wrapped.iter().enumerate() {
        let u: Vec<u16> = line.encode_utf16().collect();
        if u.is_empty() { continue; }
        let top = pad + i as i32 * line_h;
        let mut dr = RECT { left: pad, top, right: pad + max_w, bottom: top + line_h };
        DrawTextW(hdc, u.as_ptr(), u.len() as i32, &mut dr, DT_CENTER | DT_SINGLELINE | DT_NOPREFIX);
    }
    // White on black. ClearType writes each sub-pixel's coverage into the R, G and B channels of
    // edge pixels; averaging them recovers the pixel's perceived coverage. Taking the largest
    // channel instead inflates the ink by about a third and makes the glyphs look bold.
    let alpha: Vec<u8> = std::slice::from_raw_parts(bits as *const u32, (bw * bh) as usize)
        .iter()
        .map(|&p| (((p & 0xFF) + ((p >> 8) & 0xFF) + ((p >> 16) & 0xFF) + 1) / 3) as u8)
        .collect();
    SelectObject(hdc, old_bmp);
    DeleteObject(bmp as HGDIOBJ);
    SelectObject(hdc, old_font);
    DeleteObject(hfont as HGDIOBJ);
    DeleteDC(hdc);
    Some((alpha, bw, bh, measured_h))
}

unsafe fn build_cached_label(key: &LabelKey) -> Option<CachedLabel> {
    let max_w = key.max_w.max(24);
    let pad = 4i32; // the 5x5 blur reaches 2 px, the shadow sits 1 px down and right
    let (alpha_mask, bw, bh, measured_h) = gdi_text_mask(&desktop_logfont(), &key.text, max_w, key.lines, pad)?;
    let mut final_px = composite_white_over_shadow(&alpha_mask, bw as usize, bh as usize, 1, 1).into_boxed_slice();
    let mut gp: *mut GpBitmap = ptr::null_mut();
    if GdipCreateBitmapFromScan0(bw, bh, bw * 4, PX_PARGB, final_px.as_mut_ptr() as *mut u8, &mut gp) != 0 || gp.is_null() { return None; }
    Some(CachedLabel { gp, w: bw, h: bh, text_h: measured_h, pad, _buf: final_px })
}

pub(super) unsafe fn ensure_label(text: &str, max_w: i32, font_px: f32, lines: u8) -> Option<(*mut GpBitmap, i32, i32, i32, i32)> {
    let key = LabelKey { text: text.to_string(), max_w: max_w.max(24), px10: (font_px * 10.0).round() as i32, lines };
    if let Some(hit) = LABELS.with_borrow(|m| m.get(&key).map(|c| (c.gp, c.w, c.h, c.text_h, c.pad))) { return Some(hit); }
    let built = build_cached_label(&key)?;
    let info = (built.gp, built.w, built.h, built.text_h, built.pad);
    LABELS.with_borrow_mut(|m| { if m.len() > 512 { m.clear(); } m.insert(key, built); });
    Some(info)
}

pub(super) unsafe fn draw_crisp_marquee(g: *mut GpGraphics, mr: RECT, accent: u32) {
    let (w, h) = (mr.right - mr.left, mr.bottom - mr.top);
    if w <= 1 || h <= 1 { return; }
    GdipSetSmoothingMode(g, SmoothingModeNone);
    GdipSetPixelOffsetMode(g, PixelOffsetModeNone);
    let (mut br, mut pen) = (ptr::null_mut(), ptr::null_mut());
    if GdipCreateSolidFill(argb(66, accent), &mut br) == 0 && !br.is_null() { GdipFillRectangleI(g, br as *mut GpBrush, mr.left, mr.top, w, h); GdipDeleteBrush(br as *mut GpBrush); }
    if GdipCreatePen1(argb(225, accent), 1.0, UnitPixel, &mut pen) == 0 && !pen.is_null() { GdipDrawRectangleI(g, pen, mr.left, mr.top, w - 1, h - 1); GdipDeletePen(pen); }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
}

pub(super) struct EditLayout { pub lines: Vec<WrapLine>, pub widths: Vec<i32>, pub line_h: i32 }

fn utf16_len(s: &str) -> usize { s.encode_utf16().count() }

/// Byte offset in `s` after `units` UTF-16 code units (clamped to the string).
fn byte_at_utf16(s: &str, units: usize) -> usize {
    let mut n = 0usize;
    for (b, c) in s.char_indices() {
        if n >= units { return b; }
        n += c.len_utf16();
    }
    s.len()
}

/// Wraps and measures the rename text with the same GDI font and the same label wrapper the desktop
/// labels use, so the box wraps exactly like the label and its caret/selection sit on the glyph edges.
pub(super) unsafe fn layout_edit_text(text: &str, max_w: i32) -> Option<EditLayout> {
    let hdc = CreateCompatibleDC(ptr::null_mut());
    if hdc.is_null() { return None; }
    let hfont = CreateFontIndirectW(&desktop_logfont());
    if hfont.is_null() { DeleteDC(hdc); return None; }
    let old_font = SelectObject(hdc, hfont as HGDIOBJ);
    let mut tm: TEXTMETRICW = std::mem::zeroed();
    GetTextMetricsW(hdc, &mut tm);
    let line_h = (tm.tmHeight + tm.tmExternalLeading).max(1);
    let measure = |s: &str| -> i32 {
        let u: Vec<u16> = s.encode_utf16().collect();
        let mut sz: SIZE = std::mem::zeroed();
        GetTextExtentPoint32W(hdc, u.as_ptr(), u.len() as i32, &mut sz);
        sz.cx
    };
    let max_w = max_w.max(24);
    let lines = wrap_lines_ranges(text, max_w, &measure);
    let widths: Vec<i32> = lines.iter().map(|l| measure(&l.text)).collect();
    SelectObject(hdc, old_font);
    DeleteObject(hfont as HGDIOBJ);
    DeleteDC(hdc);
    Some(EditLayout { lines, widths, line_h })
}

/// Which line and UTF-16 column `idx` falls on. For the caret (active end) a position exactly at a
/// soft wrap moves to the start of the next line; for a selection end it stays at the end of the line.
fn locate_in_lines(lines: &[WrapLine], idx: usize, prefer_next: bool) -> (usize, usize) {
    for (i, l) in lines.iter().enumerate() {
        if idx < l.start {
            return (i, 0);
        }
        if idx <= l.end {
            let col = idx.saturating_sub(l.start).min(utf16_len(&l.text));
            if prefer_next && idx == l.end && i + 1 < lines.len() && lines[i + 1].start <= idx {
                return (i + 1, 0);
            }
            return (i, col);
        }
    }
    let last = lines.len().saturating_sub(1);
    (last, lines.get(last).map_or(0, |l| utf16_len(&l.text)))
}

/// The desktop rename box's text: the labels' own GDI layout (same font, wrapping and centring), a
/// selection tint, and a caret placed from the same measurements as the glyphs. The native EDIT child
/// cannot paint on the layered desktop surface, so the compositor draws all of this from its text and
/// EM_GETSEL selection.
pub(super) unsafe fn draw_edit_text(g: *mut GpGraphics, s: &str, r: RECT, sel_start: usize, sel_end: usize, accent: u32, caret_on: bool) {
    let pad_x = crate::ui::sc(8).max(6);
    let pad_y = crate::ui::sc(4).max(2);
    let max_w = (r.right - r.left - pad_x * 2).max(24);
    let Some(layout) = layout_edit_text(s, max_w) else { return };
    let n = utf16_len(s);
    let (a, b) = (sel_start.min(n), sel_end.min(n));
    let (lo, hi) = (a.min(b), a.max(b));
    let text_top = r.top + pad_y;
    // Selection tint behind the glyphs, one rectangle per wrapped line segment.
    if hi > lo {
        let mut sel_br: *mut GpSolidFill = ptr::null_mut();
        if GdipCreateSolidFill(crate::desk_icons::argb(130, accent), &mut sel_br) == 0 && !sel_br.is_null() {
            for (i, line) in layout.lines.iter().enumerate() {
                if hi <= line.start || lo >= line.end { continue; }
                let x_line = r.left + pad_x + (max_w - layout.widths[i]) / 2;
                let y = text_top + i as i32 * layout.line_h;
                let line_len = utf16_len(&line.text);
                let s0 = lo.saturating_sub(line.start).min(line_len);
                let s1 = hi.saturating_sub(line.start).min(line_len);
                if s1 <= s0 { continue; }
                // widths are measured with the same GDI font as the drawn text
                let (x0, x1) = edit_span(&line.text, s0, s1, max_w);
                GdipFillRectangleI(g, sel_br as *mut GpBrush, x_line + x0, y + 1, (x1 - x0).max(1), (layout.line_h - 2).max(1));
            }
            GdipDeleteBrush(sel_br as *mut GpBrush);
        }
    }
    // GDI text as a white alpha mask (hinted grayscale AA, same as the desktop labels).
    let bw = max_w.max(1);
    let bh = (layout.line_h * layout.lines.len() as i32).max(1);
    let hdc = CreateCompatibleDC(ptr::null_mut());
    if hdc.is_null() { return; }
    let hfont = CreateFontIndirectW(&super::font::desktop_logfont());
    if hfont.is_null() { DeleteDC(hdc); return; }
    let old_font = SelectObject(hdc, hfont as HGDIOBJ);
    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, 0x00FF_FFFF);
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: bw, biHeight: -bh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
    let mut bits: *mut std::ffi::c_void = ptr::null_mut();
    let bmp = CreateDIBSection(hdc, &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
    if !bmp.is_null() && !bits.is_null() {
        let old_bmp = SelectObject(hdc, bmp as HGDIOBJ);
        std::ptr::write_bytes(bits as *mut u8, 0, (bw * bh) as usize * 4);
        for (i, line) in layout.lines.iter().enumerate() {
            let u: Vec<u16> = line.text.encode_utf16().collect();
            if u.is_empty() { continue; }
            let top = i as i32 * layout.line_h;
            let mut dr = RECT { left: 0, top, right: bw, bottom: top + layout.line_h };
            DrawTextW(hdc, u.as_ptr(), u.len() as i32, &mut dr, DT_CENTER | DT_SINGLELINE | DT_NOPREFIX);
        }
        let src = std::slice::from_raw_parts(bits as *const u32, (bw * bh) as usize);
        let mut px: Vec<u32> = src.iter().map(|&p| {
            let a = (((p & 0xFF) + ((p >> 8) & 0xFF) + ((p >> 16) & 0xFF) + 1) / 3) as u32;
            (a << 24) | (a << 16) | (a << 8) | a // premultiplied white
        }).collect();
        let mut gp: *mut GpBitmap = ptr::null_mut();
        if GdipCreateBitmapFromScan0(bw, bh, bw * 4, PX_PARGB, px.as_mut_ptr() as *mut u8, &mut gp) == 0 && !gp.is_null() {
            GdipDrawImageRectI(g, gp as *mut GpImage, r.left + pad_x, text_top, bw, bh);
            GdipDisposeImage(gp as *mut GpImage);
        }
        SelectObject(hdc, old_bmp);
        DeleteObject(bmp as HGDIOBJ);
    }
    SelectObject(hdc, old_font);
    DeleteObject(hfont as HGDIOBJ);
    DeleteDC(hdc);
    // Blinking caret at the active end, measured from the same wrapped lines.
    if caret_on {
        let (li, col) = locate_in_lines(&layout.lines, b, true);
        if let Some(line) = layout.lines.get(li) {
            let x_line = r.left + pad_x + (max_w - layout.widths[li]) / 2;
            let (_, pref) = edit_span(&line.text, 0, col, max_w);
            let caret_x = (x_line + pref).min(x_line + layout.widths[li]);
            let bar_w = ((layout.line_h as f32 * 0.09).round() as i32).max(2);
            let y = text_top + li as i32 * layout.line_h;
            let mut caret_br: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(0xFFFF_FFFF, &mut caret_br) == 0 && !caret_br.is_null() {
                GdipFillRectangleI(g, caret_br as *mut GpBrush, caret_x, y + 2, bar_w, (layout.line_h - 4).max(1));
                GdipDeleteBrush(caret_br as *mut GpBrush);
            }
        }
    }
}

/// GDI advance (pixels) of `s[..utf16 ranges]` in the desktop label font.
fn edit_span(s: &str, from: usize, to: usize, _max_w: i32) -> (i32, i32) {
    unsafe {
        let hdc = CreateCompatibleDC(ptr::null_mut());
        if hdc.is_null() { return (0, 0); }
        let hfont = CreateFontIndirectW(&super::font::desktop_logfont());
        if hfont.is_null() { DeleteDC(hdc); return (0, 0); }
        let old = SelectObject(hdc, hfont as HGDIOBJ);
        let measure = |units: usize| -> i32 {
            let len = byte_at_utf16(s, units);
            let u: Vec<u16> = s[..len].encode_utf16().collect();
            let mut sz: SIZE = std::mem::zeroed();
            GetTextExtentPoint32W(hdc, u.as_ptr(), u.len() as i32, &mut sz);
            sz.cx
        };
        let (a, b) = (measure(from), measure(to));
        SelectObject(hdc, old);
        DeleteObject(hfont as HGDIOBJ);
        DeleteDC(hdc);
        (a, b)
    }
}

// ---------- Public Control API ----------

pub unsafe fn clear_label_cache() {
    LABELS.with_borrow_mut(|m| m.clear());
    SYS_FONT.with_borrow_mut(|f| *f = None);
}

fn rects_eq(a: &[RECT], b: &[RECT]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.left == y.left && x.top == y.top && x.right == y.right && x.bottom == y.bottom)
}

pub(super) fn mark_surface_dirty() {
    SURFACE_DIRTY.set(true);
    SURFACE.with(|s| if let Ok(mut s) = s.try_borrow_mut() { s.ready = false; });
}

#[allow(dead_code)]
pub(super) fn surface_is_ready() -> bool {
    !SURFACE_DIRTY.get() && SURFACE.with(|s| s.try_borrow().is_ok_and(|s| s.ready))
}

pub unsafe fn set_live(h: HWND, list: HWND, active: bool, cutouts: Vec<RECT>) {
    let was = LIVE_MODE.get();
    let changed = STATE.with_borrow_mut(|s| { let ch = was != active || !rects_eq(&s.cutouts, &cutouts); s.cutouts = cutouts; s.pending = false; ch });
    LIVE_MODE.set(active);
    if !changed { return; }
    mark_surface_dirty();
    let ex = GetWindowLongPtrW(list, GWL_EXSTYLE);
    if active {
        if !was {
            if (ex & WS_EX_LAYERED as isize) != 0 { SetWindowLongPtrW(list, GWL_EXSTYLE, ex & !(WS_EX_LAYERED as isize)); }
            SetWindowLongPtrW(list, GWL_EXSTYLE, ex | WS_EX_LAYERED as isize);
        }
        render_core(list, None, None);
    } else {
        SetWindowLongPtrW(list, GWL_EXSTYLE, ex & !(WS_EX_LAYERED as isize));
        render_core(list, None, None);
        RedrawWindow(h, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
}

pub unsafe fn invalidate_wallpaper(list: HWND) { mark_surface_dirty(); request_render(list); }

pub unsafe fn request_render(list: HWND) {
    if list.is_null() || !ATTACHED.get() || SUPPRESS_POST.get() { return; }
    let post = STATE.with_borrow_mut(|s| if s.pending { false } else { s.pending = true; true });
    if post && PostMessageW(list, WM_DESK_RENDER, 0, 0) == 0 {
        // Message queue full or window gone: never leave `pending` stuck true (that swallowed every later render until a
        // hover happened to paint the tile directly). Clear the flag and render synchronously if we can.
        STATE.with_borrow_mut(|s| s.pending = false);
        render_core(list, None, None);
    }
}

pub(super) fn drag_ghost_bounds(g: &DragGhost, px: i32) -> Option<RECT> {
    let mut bounds = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    for icon in &g.icons {
        let r = RECT { left: icon.x - 2, top: icon.y - 2, right: icon.x + px + 2, bottom: icon.y + px + 2 };
        bounds = rect_union(bounds, r);
    }
    (!rect_empty(bounds)).then_some(bounds)
}

pub unsafe fn set_drag_ghost(list: HWND, ghost: Option<DragGhost>) {
    let px = STATE.with_borrow(|s| s.icon_px.max(1));
    let same = STATE.with_borrow(|s| s.drag_ghost == ghost);
    if same { return; }
    let new_rect = ghost.as_ref().and_then(|g| drag_ghost_bounds(g, px));
    let old = STATE.with_borrow_mut(|s| std::mem::replace(&mut s.drag_ghost, ghost));
    let mut dirty = new_rect.unwrap_or(RECT { left: 0, top: 0, right: 0, bottom: 0 });
    if let Some(g) = old {
        if let Some(r) = drag_ghost_bounds(&g, px) { dirty = rect_union(dirty, r); }
    }
    if !rect_empty(dirty) { render_core(list, Some(dirty), None); }
}

pub unsafe fn attach(list: HWND) {
    ATTACHED.set(true);
    SetWindowSubclass(list, Some(desk_list_sub), 2, 0);
    let st = GetWindowLongPtrW(list, GWL_STYLE);
    if (st & (WS_HSCROLL | WS_VSCROLL) as isize) != 0 {
        SetWindowLongPtrW(list, GWL_STYLE, st & !(WS_HSCROLL | WS_VSCROLL) as isize);
    }
}

/// Returns the surface size for `list`. In layered live-wallpaper mode `UpdateLayeredWindow` resizes the window rect
/// to `psize`, so we must use `GetWindowRect` rather than `GetClientRect` (otherwise any non-client inset such as
/// scrollbars creates a `UpdateLayeredWindow -> WM_SIZE -> shrink` loop that collapses the desktop to a tiny speck).
pub(super) unsafe fn surface_extent(list: HWND, live: bool) -> (i32, i32) {
    if live {
        let mut wr: RECT = std::mem::zeroed();
        if GetWindowRect(list, &mut wr) == 0 { return (0, 0); }
        (wr.right - wr.left, wr.bottom - wr.top)
    } else {
        let mut cr: RECT = std::mem::zeroed();
        if GetClientRect(list, &mut cr) == 0 { return (0, 0); }
        (cr.right, cr.bottom)
    }
}
