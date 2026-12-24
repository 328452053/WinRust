//! Home tile grid and sidebar navigation painting.

use super::*;

/// The grid of pages: tiles rise in one after another, lift under the pointer and sink when pressed.
pub(super) unsafe fn paint_home(mem: HDC, a: &App, t: &Theme, cw: i32, ch: i32) {
    unsafe {
        let p = |v: i32| (v as f64 * (a.dpi as f64 / 96.0)) as i32;
        let [body, title, _, _, _, icon_s] = a.fonts;
        let rd = |v: i32| if t.square { 0 } else { p(v) };
        let scroll = home::FX.with_borrow_mut(|f| f.scroll(p(a.scroll)));
        // the cube being glued back is drawn by the pieces, not by its tile
        let glued = home::FX.with_borrow_mut(|f| f.morph()).filter(|m| !m.2).map(|m| m.0);
        let head = home::FX.with_borrow_mut(|f| f.appear(0, 0.4));
        let top = p(22) - scroll - ((1.0 - home::ease_out(head)) * p(16) as f32) as i32;
        let name = t!("Параметры", "Settings", ja: "設定", pt: "Configurações", zh: "设置", es: "Configuración", de: "Einstellungen", fr: "Paramètres", tr: "Ayarlar", tw: "設定", uk: "Параметри");
        let hr = RECT { left: 0, top, right: cw, bottom: top + p(56) };
        text(mem, title, name, hr, mix(t.bg, t.fg, head), DT_CENTER);
        let tgl = layout_toggle_rect(cw, a.dpi, false, scroll);
        if tgl.bottom > 0 {
            shape(mem, tgl, if a.layout_hover { mix(t.card, t.fg, 0.12) } else { t.card }, rd(18));
            text(mem, icon_s, "\u{E8FD}", tgl, if a.layout_hover { t.fg } else { t.dim }, DT_CENTER);
        }
        find::paint_button(mem, a, t, cw, false, scroll);
        let d = rd(18) * 2;
        let mut items = Vec::with_capacity(a.pages.len());
        for (i, (pg, r)) in a.pages.iter().zip(home::tiles(SEARCH_PAGE, cw, a.dpi)).enumerate() {
            let (ap, (lit, press)) = home::FX.with_borrow_mut(|f| (f.appear(i, 0.42), f.tile(i, a.hover == Some(i) || a.focus == Some(i))));
            let e = home::ease_out(ap);
            let dy = -scroll + ((1.0 - e) * p(40) as f32 - lit * p(6) as f32 + press * p(4) as f32) as i32;
            let grow = (lit * p(3) as f32 - press * p(7) as f32 - (1.0 - e) * p(12) as f32) as i32;
            let c = RECT { left: r.left - grow, top: r.top + dy - grow, right: r.right + grow, bottom: r.bottom + dy + grow };
            let size = p(54) as f32 * (1.0 + 0.13 * lit) * (0.6 + 0.4 * home::ease_back(ap));
            items.push((i, pg.title.as_str(), c, lit, press, e, size));
        }
        home::with_canvas(mem, |g| {
            for &(i, _, c, lit, press, _, size) in &items {
                if lit > 0.0 {
                    // the shadow deepens as the tile lifts
                    for k in [3, 2, 1] {
                        let s = p(4 * k);
                        home::fill_rounded_on(g, RECT { left: c.left - s / 3, top: c.top + s, right: c.right + s / 3, bottom: c.bottom + s }, 0, 0.09 * lit, d + s);
                    }
                }
                if a.focus == Some(i) {
                    home::fill_rounded_on(g, RECT { left: c.left - p(2), top: c.top - p(2), right: c.right + p(2), bottom: c.bottom + p(2) }, t.accent, 1.0, d + p(4));
                }
                home::fill_rounded_on(g, c, mix(t.card, t.fg, 0.055 * lit), 1.0, d);
                if glued != Some(i) {
                    let mx = (c.left + c.right) as f32 / 2.0;
                    home::icon_on(g, i, mx, (c.top + p(48)) as f32 - lit * p(2) as f32, size, 1.0, press, t.square.then_some(mix(t.dim, t.accent, lit)));
                }
            }
        });
        let body_px = (14.5 * a.dpi as f32 / 96.0).round() as i32;
        let labels: Vec<(&str, RECT, i32, u32)> = items
            .iter()
            .map(|&(_, title_s, c, lit, ..)| (title_s, RECT { left: c.left + p(8), top: c.bottom - p(40), right: c.right - p(8), bottom: c.bottom - p(12) }, body_px, mix(mix(t.dim, t.fg, 0.75), t.fg, lit)))
            .collect();
        let bounds = RECT { left: 0, top: 0, right: cw, bottom: ch };
        let flags = DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
        if !winrust_common::dwrite::draw_text_batch(mem, bounds, winrust_common::style::ui_face(), 400, flags, &labels) {
            for &(s, r, _, col) in &labels {
                text(mem, body, s, r, col, DT_CENTER);
            }
        }
        if items.iter().any(|&(_, _, _, _, _, e, _)| 1.0 - e > 0.0) {
            home::with_canvas(mem, |g| {
                for &(_, _, c, _, _, e, _) in &items {
                    home::fill_rounded_on(g, c, t.bg, 1.0 - e, d);
                }
            });
        }
    }
}

/// The left navigation sidebar used in list layout: page icons, titles, and a button to switch back to the grid.
pub(super) unsafe fn paint_sidebar(mem: HDC, a: &App, t: &Theme, cw: i32, ch: i32) {
    unsafe {
        let p = |v: i32| v * a.dpi / 96;
        let rd = |v: i32| if t.square { 0 } else { p(v) };
        let [body, _, _, _, section, icon_s] = a.fonts;
        let side = p(SIDE);
        shape(mem, RECT { left: 0, top: 0, right: side, bottom: ch }, t.side, 0);
        shape(mem, RECT { left: side, top: 0, right: side + 1, bottom: ch }, t.sep, 0);
        let name = t!("Параметры", "Settings", ja: "設定", pt: "Configurações", zh: "设置", es: "Configuración", de: "Einstellungen", fr: "Paramètres", tr: "Ayarlar", tw: "設定", ko: "설정", uk: "Параметри");
        text(mem, section, name, RECT { left: p(16), top: p(10), right: side - p(92), bottom: p(44) }, t.dim, DT_LEFT);
        let tgl = layout_toggle_rect(cw, a.dpi, true, 0);
        shape(mem, tgl, if a.layout_hover { mix(t.card, t.fg, 0.12) } else { t.card }, rd(16));
        text(mem, icon_s, "\u{F0E2}", tgl, if a.layout_hover { t.fg } else { t.dim }, DT_CENTER);
        find::paint_button(mem, a, t, cw, true, 0);
        let nav_top = p(NAV_TOP);
        if ch <= nav_top {
            return;
        }
        let nav_scroll = p(a.nav_scroll.clamp(0, nav_max_scroll(SEARCH_PAGE, ch * 96 / a.dpi.max(1))));
        let saved = SaveDC(mem);
        IntersectClipRect(mem, 0, nav_top, side, ch);
        let sel_bg = mix(t.side, t.fg, 0.08);
        let hov_bg = mix(t.side, t.fg, 0.045);
        let mut labels = Vec::with_capacity(a.pages.len());
        let body_px = (14.5 * a.dpi as f32 / 96.0).round() as i32;
        home::with_canvas(mem, |g| {
            for (i, pg) in a.pages.iter().enumerate().take(SEARCH_PAGE) {
                let r = RECT {
                    left: p(10),
                    top: p(NAV_TOP + NAV_H * i as i32) - nav_scroll,
                    right: side - p(10),
                    bottom: p(NAV_TOP + NAV_H * (i as i32 + 1) - 2) - nav_scroll,
                };
                if r.bottom <= nav_top {
                    continue;
                }
                if r.top >= ch {
                    break;
                }
                let sel = i == a.page;
                let hot = a.nav_hover == Some(i);
                if sel || hot {
                    home::fill_rounded_on(g, r, if sel { sel_bg } else { hov_bg }, 1.0, rd(16));
                }
                if sel {
                    home::fill_rounded_on(g, RECT { left: r.left, top: r.top + p(8), right: r.left + p(3), bottom: r.bottom - p(8) }, t.accent, 1.0, rd(4));
                }
                let sz = p(22) as f32;
                home::icon_on(g, i, (r.left + p(20)) as f32, (r.top + r.bottom) as f32 / 2.0, sz, 1.0, 0.0, t.square.then_some(if sel { t.accent } else { t.dim }));
                let col = if sel { t.fg } else { mix(t.dim, t.fg, if hot { 0.85 } else { 0.55 }) };
                labels.push((pg.title.as_str(), RECT { left: r.left + p(38), right: r.right - p(8), ..r }, body_px, col));
            }
        });
        let bounds = RECT { left: 0, top: nav_top, right: side, bottom: ch };
        let flags = DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
        if !winrust_common::dwrite::draw_text_batch(mem, bounds, winrust_common::style::ui_face(), 400, flags, &labels) {
            for &(s, r, _, col) in &labels {
                text(mem, body, s, r, col, DT_LEFT);
            }
        }
        RestoreDC(mem, saved);
    }
}

