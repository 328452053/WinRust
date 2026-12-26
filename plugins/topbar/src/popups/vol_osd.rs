//! Tooltip fonts and volume/brightness OSD pill layout and painting.

use super::*;

/// Extended styles for the unowned `TIPWND` popup window (topmost, non-activating, hidden from Alt+Tab).
pub(crate) const TIP_EX_STYLE: u32 = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
/// `SetWindowPos` flags for raising the OSD pill above borderless fullscreen windows without taking focus.
pub(super) const OSD_SWP_FLAGS: u32 = SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum OsdKind {
    Volume,
    Brightness(i32),
}

pub(super) fn tip_ex_style_for_osd(ex: u32, osd: bool) -> u32 {
    if osd { ex | WS_EX_TRANSPARENT } else { ex & !WS_EX_TRANSPARENT }
}

pub(super) unsafe fn set_tip_transparent(tw: HWND, on: bool) {
    let ex = GetWindowLongW(tw, GWL_EXSTYLE) as u32;
    let next = tip_ex_style_for_osd(ex, on);
    if next != ex {
        SetWindowLongW(tw, GWL_EXSTYLE, next as i32);
    }
}

pub(super) unsafe fn tip_font() -> HFONT {
    hint_font(sc(12))
}

pub(super) unsafe fn hint_font(height: i32) -> HFONT {
    CreateFontW(-height, 0, 0, 0, if mac() { 500 } else { 400 }, 0, 0, 0, 1, 0, 0, 5, 0, wide(ui_face()).as_ptr())
}

pub(crate) fn request_vol_osd() {
    VOL_OSD_PENDING.store(true, Relaxed);
}

/// Speaker glyph for the volume OSD pill.
pub(super) fn vol_osd_glyph(vol: i32, muted: bool) -> &'static str {
    if muted || vol <= 0 {
        "\u{E74F}"
    } else if vol < 34 {
        "\u{E993}"
    } else if vol < 67 {
        "\u{E994}"
    } else {
        "\u{E995}"
    }
}

/// Filled track width in pixels: 0 when muted or at 0%, otherwise at least a full rounded cap (`track_h`).
pub(super) fn vol_osd_fill_width(track_w: i32, track_h: i32, vol: i32, muted: bool) -> i32 {
    if muted || vol <= 0 || track_w <= 0 {
        return 0;
    }
    let frac = vol.clamp(0, 100) as f32 / 100.0;
    let raw = (track_w as f32 * frac).round() as i32;
    let min_cap = track_h.max(1).min(track_w);
    raw.clamp(min_cap, track_w)
}

/// Bottom-center `(x, y)` for the volume OSD pill: `gap` above a visible bottom bar, or `bottom_margin` above the screen edge.
#[allow(clippy::too_many_arguments)]
pub(super) fn vol_osd_pos(
    screen_w: i32,
    screen_h: i32,
    osd_w: i32,
    osd_h: i32,
    at_bottom_bar: bool,
    bar_visible: bool,
    bar_top_y: i32,
    gap: i32,
    bottom_margin: i32,
) -> (i32, i32) {
    let x = ((screen_w - osd_w) / 2).max(0);
    let max_y = (screen_h - osd_h - gap).max(0);
    let y = if at_bottom_bar && bar_visible {
        (bar_top_y - osd_h - gap).clamp(gap.min(max_y), max_y)
    } else {
        (screen_h - osd_h - bottom_margin).max(0)
    };
    (x, y)
}

/// Positions and shows the bottom-center 204x52 OSD pill for volume or brightness.
pub(super) unsafe fn show_osd_pill(tw: HWND, kind: OsdKind) {
    shot::forget_notice();
    thumb_drop();
    TIP_BTNS.set(Vec::new());
    liquid::forget(tw);
    TIP_OSD.set(Some(kind));
    set_tip_transparent(tw, true);
    let (w, h) = (sc(204), sc(52));
    if mac() {
        SetWindowRgn(tw, null_mut(), 1);
    } else {
        SetWindowRgn(tw, CreateRoundRectRgn(0, 0, w + 1, h + 1, rr(16), rr(16)), 1);
    }
    mac_glass(tw);
    let bar = BAR.load(Relaxed) as HWND;
    let at_bottom_bar = !vert() && !at_top();
    let bar_visible = !FULLSCREEN.load(Relaxed)
        && !bar.is_null()
        && IsWindowVisible(bar) != 0
        && (!mac_dock() || BAR_P.get() > 0.0)
        && bar_off() < bar_h();
    let [left, top, right, bottom] = barmon::rect(); // the bar's monitor, not always the main one
    let (x, y) = vol_osd_pos(
        right - left,
        bottom - top,
        w,
        h,
        at_bottom_bar,
        bar_visible,
        bar_top() + bar_off() - top,
        sc(12),
        sc(48),
    );
    SetWindowPos(tw, HWND_TOPMOST, left + x, top + y, w, h, OSD_SWP_FLAGS);
    InvalidateRect(tw, null(), 0);
}

pub(crate) unsafe fn show_vol_osd(bar: HWND) -> bool {
    VOL_OSD_PENDING.store(false, Relaxed);
    let tw = TIPWND.get();
    if tw.is_null() || osd_blocked(osd_suppressed(), crate::island::alerting()) {
        return false;
    }
    KillTimer(bar, 2);
    show_osd_pill(tw, OsdKind::Volume);
    SetTimer(bar, 6, 1200, None);
    true
}

pub(super) unsafe fn show_brightness_osd(bar: HWND, level: i32) -> bool {
    let tw = TIPWND.get();
    if tw.is_null() || osd_blocked(osd_suppressed(), crate::island::alerting()) {
        return false;
    }
    KillTimer(bar, 2);
    show_osd_pill(tw, OsdKind::Brightness(level.clamp(0, 100)));
    SetTimer(bar, 6, 1200, None);
    true
}

unsafe fn paint_vol_osd_content(dc: HDC, w: i32, h: i32, kind: OsdKind) {
    let (glyph, icon_color, level, muted) = match kind {
        OsdKind::Volume => {
            let (vol, muted) = VOL.get();
            let vol = vol.max(0);
            (vol_osd_glyph(vol, muted), if muted { pal().dim } else { pal().text }, vol, muted)
        }
        OsdKind::Brightness(level) => ("\u{E706}", pal().text, level.clamp(0, 100), false),
    };
    let f_glyph = CreateFontW(
        -sc(18), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0,
        wide(winrust_common::style::icon_face()).as_ptr(),
    );
    let of = SelectObject(dc, f_glyph);
    SetBkMode(dc, TRANSPARENT as i32);
    let icon_rc = RECT { left: sc(14), top: 0, right: sc(42), bottom: h };
    text(dc, glyph, icon_rc, icon_color, DT_CENTER);
    SelectObject(dc, of);
    DeleteObject(f_glyph);

    let (left, right, mid) = (sc(52), w - sc(22), h / 2);
    let th = sc(2).max(1);
    let track_h = 2 * th;
    let track_rc = RECT { left, top: mid - th, right, bottom: mid + th };
    let track_bg = mix(pal().bg, pal().text, if style().light() { 0.20 } else { 0.22 });
    fill(dc, track_rc, track_bg, track_h);

    let fw = vol_osd_fill_width(right - left, track_h, level, muted);
    if fw > 0 {
        fill(dc, RECT { right: left + fw, ..track_rc }, pal().accent, track_h);
    }
}

pub(super) unsafe fn paint_vol_osd(hwnd: HWND, wdc: HDC, r: RECT, kind: OsdKind) {
    if r.right <= 0 || r.bottom <= 0 {
        return;
    }
    if mac() {
        let (bmp, bits) = mac::dib(wdc, r.right, r.bottom);
        let dc = CreateCompatibleDC(wdc);
        if dc.is_null() || bmp.is_null() || bits.is_null() {
            if !bmp.is_null() { DeleteObject(bmp); }
            if !dc.is_null() { DeleteDC(dc); }
            return;
        }
        let old = SelectObject(dc, bmp);
        let _frame = liquid::frame(dc, bits, r.right, r.bottom);
        liquid::base(hwnd, bits, r.right, r.bottom, sc(16), liquid::Mat::Panel, false);
        paint_vol_osd_content(dc, r.right, r.bottom, kind);
        drop(_frame);
        liquid::present(hwnd, dc, bits, r.right, r.bottom);
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        return;
    }
    let bmp = CreateCompatibleBitmap(wdc, r.right, r.bottom);
    let dc = CreateCompatibleDC(wdc);
    if dc.is_null() || bmp.is_null() {
        if !bmp.is_null() { DeleteObject(bmp); }
        if !dc.is_null() { DeleteDC(dc); }
        return;
    }
    let old = SelectObject(dc, bmp);
    let border = if style().light() { mix(pal().bg, pal().dim, 0.28) } else { mix(pal().bg, pal().text, 0.14) };
    let rad = rr(16);
    fill(dc, r, border, rad);
    fill(dc, RECT { left: 1, top: 1, right: r.right - 1, bottom: r.bottom - 1 }, pal().bg, (rad - 2).max(0));
    paint_vol_osd_content(dc, r.right, r.bottom, kind);
    BitBlt(wdc, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
}

