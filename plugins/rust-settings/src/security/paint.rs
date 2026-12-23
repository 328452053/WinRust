//! Painting the Security home card grid.

use super::cards::{card_rect, cards};
use super::icons::draw_card_art;
use super::*;

unsafe fn stroke_round(dc: HDC, r: RECT, color: u32, width: f32, d: i32) {
    use windows_sys::Win32::Graphics::GdiPlus::*;
    let mut g = null_mut();
    unsafe {
        if GdipCreateFromHDC(dc, &mut g) != Ok || g.is_null() {
            return;
        }
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        let (x, y, w, h) = (r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32);
        let d = (d as f32).min(w).min(h).max(0.0);
        let mut path = null_mut();
        GdipCreatePath(FillModeAlternate, &mut path);
        if d > 0.5 {
            GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(path);
        } else {
            GdipAddPathRectangle(path, x, y, w, h);
        }
        let mut pen = null_mut();
        let argb = 0xFF00_0000 | (color & 255) << 16 | (color & 0xFF00) | (color >> 16 & 255);
        if GdipCreatePen1(argb, width, UnitPixel, &mut pen) == Ok && !pen.is_null() {
            GdipDrawPath(g, pen, path);
            GdipDeletePen(pen);
        }
        GdipDeletePath(path);
        GdipDeleteGraphics(g);
    }
}

thread_local! {
    static CARD_TITLE_FONT: std::cell::Cell<(i32, bool, isize)> = const { std::cell::Cell::new((0, false, 0)) };
}

fn card_title_font(dpi: i32, mono: bool) -> isize {
    CARD_TITLE_FONT.with(|cell| {
        let (d, m, f) = cell.get();
        if f != 0 && d == dpi && m == mono {
            return f;
        }
        if f != 0 {
            unsafe { DeleteObject(f as _) };
        }
        let face = winrust_common::style::ui_face();
        let nf = unsafe { CreateFontW(-((13.5 * dpi as f32 / 96.0).round() as i32), 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide(face).as_ptr()) as isize };
        cell.set((dpi, mono, nf));
        nf
    })
}


pub(crate) unsafe fn paint_home(dc: HDC, a: &App, t: &Theme, cw: i32, ch: i32) {
    let p = |v: i32| v * a.dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let [_body, title, _icon, small, _section, icon_s] = a.fonts;
    let card_title = card_title_font(a.dpi, a.mono);
    let (cl, cr) = col(cw, a.dpi);
    let list = is_list_layout();
    let b = home::back_rect(cw, a.dpi);
    unsafe {
        if !list {
            let lit = home::FX.with_borrow_mut(|f| f.back());
            shape(dc, b, mix(t.card, t.fg, 0.12 * lit), rd(40));
            let nudge = (p(3) as f32 * lit) as i32;
            text(dc, icon_s, "\u{E72B}", RECT { left: b.left - nudge, right: b.right - nudge, ..b }, t.fg, DT_CENTER);
            let (ix, iy, is) = title_icon(cw, a.dpi);
            let whole = home::FX.with_borrow_mut(|f| f.morph()).map_or(1.0, |(_, k, _)| ((k - 0.6) / 0.4).max(0.0));
            home::icon(dc, SECURITY_PAGE, ix, iy, is, whole, 0.0, t.square.then_some(t.accent));
            text(dc, title, &page_title(), RECT { left: cl + p(100), top: p(18), right: cr, bottom: p(66) }, t.fg, DT_LEFT);
        } else {
            home::icon(dc, SECURITY_PAGE, (cl + p(19)) as f32, (b.top + b.bottom) as f32 / 2.0, p(34) as f32, 1.0, 0.0, t.square.then_some(t.accent));
            text(dc, title, &page_title(), RECT { left: cl + p(48), top: p(18), right: cr, bottom: p(66) }, t.fg, DT_LEFT);
        }
        let sub = t!("Состояние безопасности и работоспособности устройства.", "See what's happening with the security and health of your device.", ja: "デバイスのセキュリティと正常性の状態を確認できます。", pt: "Veja a segurança e integridade do seu dispositivo.", zh: "查看设备的安全性和运行状况。", es: "Consulta la seguridad y el estado de tu dispositivo.", de: "Sicherheits- und Integritätsstatus Ihres Geräts.", fr: "Consultez la sécurité et l’état de votre appareil.", tr: "Cihazınızın güvenlik ve sağlık durumunu görün.", tw: "查看裝置的安全性與健康情況。", ko: "장치의 보안 및 상태를 확인하세요.", uk: "Стан безпеки та працездатності пристрою.");
        text(dc, small, sub, RECT { left: cl, top: p(78), right: cr, bottom: p(106) }, t.dim, DT_LEFT);

        let saved = SaveDC(dc);
        IntersectClipRect(dc, if list { p(SIDE) + 1 } else { 0 }, p(114), cw, ch);
        let glyph_blue = if winrust_common::style::style().light() { rgb(0, 120, 212) } else { rgb(76, 194, 255) };
        let card_idle = mix(t.card, t.fg, 0.018);
        let card_hot = mix(t.card, t.fg, 0.065);
        let border_idle = mix(t.card, t.fg, 0.095);
        let sub_fg = mix(t.dim, t.fg, 0.12);
        let hint_idle = mix(t.dim, t.fg, 0.48);
        let list = cards();
        for (i, c) in list.iter().enumerate() {
            let r = card_rect(i, cw, a.dpi, a.scroll);
            let hot = a.hover == Some(i);
            let bg = if hot { card_hot } else { card_idle };
            let border = if hot { t.accent } else { border_idle };
            shape(dc, r, bg, rd(22));
            stroke_round(dc, r, border, if hot { 1.5 } else { 1.0 }, rd(22));

            draw_card_art(dc, r, i, c.badge, matches!(c.target, CardTarget::Uri(_)), a.dpi, bg, glyph_blue, if hot { t.accent } else { hint_idle });

            // Title (13.5px Semibold, fixed 2-line slot so every subtitle aligns horizontally across the row)
            let mut tr = RECT { left: r.left + p(16), top: r.top + p(70), right: r.right - p(14), bottom: r.top + p(113) };
            SelectObject(dc, card_title as _);
            SetBkMode(dc, TRANSPARENT as _);
            SetTextColor(dc, t.fg);
            DrawTextW(dc, wide(&c.title).as_ptr(), -1, &mut tr, DT_LEFT | DT_TOP | DT_WORDBREAK | DT_NOPREFIX | DT_END_ELLIPSIS);

            // Subtitle (aligned baseline across row, wrapped cleanly)
            let mut sr = RECT { left: r.left + p(16), top: r.top + p(115), right: r.right - p(28), bottom: r.bottom - p(16) };
            SelectObject(dc, small as _);
            SetTextColor(dc, sub_fg);
            DrawTextW(dc, wide(&c.sub).as_ptr(), -1, &mut sr, DT_LEFT | DT_TOP | DT_WORDBREAK | DT_NOPREFIX | DT_END_ELLIPSIS);
        }
        RestoreDC(dc, saved);
    }
}

