//! Page row list rendering (cards, switches, toggles, sliders, pickers, and previews).

use super::cache::{picture, program_icon};
use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn paint_rows(
    mem: HDC,
    a: &App,
    pg: &Page,
    t: &Theme,
    cw: i32,
    cl: i32,
    cr: i32,
    scroll: i32,
    target: i32,
    band: (i32, i32),
    hover: Option<usize>,
) {
    unsafe {
        let p = |v: i32| (v as f64 * (a.dpi as f64 / 96.0)) as i32;
        let rd = |v: i32| if t.square { 0 } else { p(v) };
        let inset = |r: RECT, n: i32| RECT { left: r.left + n, top: r.top + n, right: r.right - n, bottom: r.bottom - n };
        let [body, title, icon, small, section, icon_s] = a.fonts;
            // a switch at the right end of `inner`: None is drawn disabled
            let switch = |i: usize, inner: RECT, r: RECT, on: Option<bool>| {
                let (w, h) = (p(42), p(24));
                let at = home::FX.with_borrow_mut(|f| f.knob(i, on == Some(true))); // the knob glides
                let (l, tp) = (inner.right - w, r.top + (r.bottom - r.top - h) / 2);
                let track = if on.is_none() { mix(t.card, t.off, 0.5) } else { mix(t.off, t.accent, at) };
                shape(mem, RECT { left: l, top: tp, right: l + w, bottom: tp + h }, track, rd(h));
                let k = h - p(4);
                let kx = l + p(2) + ((w - k - p(4)) as f32 * at) as i32;
                shape(mem, RECT { left: kx, top: tp + p(2), right: kx + k, bottom: tp + p(2) + k }, if on.is_none() { mix(t.fg, t.card, 0.5) } else { rgb(255, 255, 255) }, rd(k));
            };
            let top_row = (target / ROW_H) as usize;
            let n = pg.rows.len();
            let found = a.found.as_ref().and_then(|(section, name)| find::place(&pg.rows, section, name));
            let is_head = |i: usize| matches!(pg.rows.get(i), Some(Row::Header(_)));
            let mut playing: Option<winrust_common::live_wallpaper::Live> = None;
            for (i, row) in pg.rows.iter().enumerate().skip(((scroll - p(8)) / p(ROW_H).max(1)).max(0) as usize) {
                let y = p(ROWS_TOP + ROW_H * i as i32) - scroll;
                if y > band.1 {
                    break;
                }
                // rows slide up and fade in, one after another
                let ap = home::FX.with_borrow_mut(|f| f.appear(i.saturating_sub(top_row), 0.3));
                let y = y + ((1.0 - home::ease_out(ap)) * p(26) as f32) as i32;
                let r = RECT { left: cl, top: y, right: cr, bottom: y + p(ROW_H) };
                if r.bottom <= band.0 {
                    continue;
                }
                if let Row::Header(s) = row {
                    text(mem, section, s, RECT { left: cl + p(16), top: r.bottom - p(30), right: cr, bottom: r.bottom - p(8) }, t.dim, DT_LEFT);
                    home::veil(mem, r, t.bg, 1.0 - ap, 0);
                    continue;
                }
                // grouped card: rounded at the top of a group and at its bottom, hairlines between its rows
                let (first, last) = (i == 0 || is_head(i - 1), i + 1 == n || is_head(i + 1));
                // each row paints only its own slot: a rounded half where the group starts or ends, a square half elsewhere
                let (rad, mid) = (rd(12), (r.top + r.bottom) / 2);
                shape(mem, RECT { bottom: mid + 1, ..r }, t.card, if first { rad * 2 } else { 0 });
                shape(mem, RECT { top: mid, ..r }, t.card, if last { rad * 2 } else { 0 });
                if first {
                    shape(mem, RECT { top: r.top + rad, bottom: mid + 1, ..r }, t.card, 0); // squares the bottom corners of the top half
                }
                if last {
                    shape(mem, RECT { top: mid, bottom: r.bottom - rad, ..r }, t.card, 0);
                }
                if !first && !matches!(row, Row::Styles(_) | Row::Swatches(_) | Row::Preview(1..)) {
                    shape(mem, RECT { left: r.left + p(16), top: r.top, right: r.right - p(16), bottom: r.top + 1 }, t.sep, 0);
                }
                if found == Some(i) { find::paint_mark(mem, t, r, a.dpi); }
                if hover == Some(i) {
                    let k = home::FX.with_borrow_mut(|f| f.row_hover(hover));
                    shape(mem, inset(r, p(4) + ((1.0 - k) * p(6) as f32) as i32), mix(t.card, t.hover, k), rd(9) * 2);
                }
                let inner = RECT { left: r.left + p(16), right: r.right - p(16), ..r };
                match row {
                    Row::Header(_) => {}
                    Row::Menu(e) => {
                        text(mem, body, &e.name, RECT { right: inner.right - p(60), ..inner }, t.fg, DT_LEFT);
                        switch(i, inner, r, Some(e.on));
                    }
                    Row::Optional(_, title, on) => {
                        text(mem, body, title, RECT { right: inner.right - p(60), ..inner }, t.fg, DT_LEFT);
                        switch(i, inner, r, Some(*on));
                    }
                    Row::Toggle { label, key, name, on_when, default } => {
                        text(mem, body, label, inner, t.fg, DT_LEFT);
                        switch(i, inner, r, Some(is_on(sys::dword(HKEY_CURRENT_USER, key, name), *on_when, *default)));
                    }
                    Row::Switch(label, value, _) => {
                        let v = value();
                        text(mem, body, label, inner, if v.is_some() { t.fg } else { t.dim }, DT_LEFT);
                        switch(i, inner, r, v);
                    }
                    Row::Info(label, value) => {
                        // the label keeps what it needs (up to half the row), the value gets the rest
                        let lw = text_width(mem, body, label).min((inner.right - inner.left) / 2);
                        text(mem, body, label, RECT { right: inner.left + lw, ..inner }, t.fg, DT_LEFT);
                        text(mem, body, value, RECT { left: inner.left + lw + p(16), ..inner }, t.dim, DT_RIGHT);
                    }
                    Row::State(label, value, tone) => {
                        let (ink, check) = match tone {
                            Tone::Good => (winrust_common::style::GOOD, true),
                            Tone::Todo => (t.accent, false),
                            Tone::Off => (t.dim, false),
                        };
                        let lw = text_width(mem, body, label).min((inner.right - inner.left) / 2);
                        text(mem, body, label, RECT { right: inner.left + lw, ..inner }, t.fg, DT_LEFT);
                        text(mem, body, value, RECT { left: inner.left + lw + p(16), right: inner.right - if check { p(22) } else { 0 }, ..inner }, ink, DT_RIGHT);
                        if check {
                            text(mem, icon_s, "\u{E73E}", inner, ink, DT_RIGHT);
                        }
                    }
                    Row::Progress(label, pct) => {
                        let pct_s = format!("{pct}%");
                        let pw = text_width(mem, body, &pct_s);
                        let top_r = RECT { top: r.top + p(6), bottom: r.top + p(28), ..inner };
                        text(mem, body, label, RECT { right: top_r.right - pw - p(12), ..top_r }, t.fg, DT_LEFT);
                        text(mem, body, &pct_s, top_r, t.accent, DT_RIGHT);
                        let bar = RECT { left: inner.left, top: r.bottom - p(14), right: inner.right, bottom: r.bottom - p(8) };
                        shape(mem, bar, mix(t.card, t.fg, 0.14), rd(6));
                        if *pct > 0 {
                            let w = (((bar.right - bar.left) as u32 * (*pct).min(100) as u32) / 100) as i32;
                            let fill = RECT { right: (bar.left + w.max(p(6))).min(bar.right), ..bar };
                            shape(mem, fill, t.accent, rd(6));
                        }
                    }
                    Row::Cycle(label, value, op) => {
                        text(mem, body, label, inner, if matches!(op, Op::Hidden) { t.accent } else { t.fg }, DT_LEFT);
                        let chev = !matches!(op, Op::Nop | Op::Hidden) && (listed(*op) || !matches!(op, Op::Topology));
                        let vr = RECT { right: inner.right - if chev { p(22) } else { 0 }, ..inner };
                        let open = a.pick.as_ref().is_some_and(|pk| pk.row == i);
                        text(mem, body, &value(), vr, if open { t.accent } else { t.dim }, DT_RIGHT);
                        if chev {
                            // a list opens (chevron down, up while open); other rows act on a click
                            let g = if !listed(*op) { "\u{E76C}" } else if open { "\u{E70E}" } else { "\u{E70D}" };
                            text(mem, icon_s, g, inner, if open { t.accent } else { t.dim }, DT_RIGHT);
                        }
                    }
                    Row::Adapter(ad, open) => {
                        let lit = ad.up && ad.internet != Some(false);
                        let glyph = if ad.wifi { "\u{E701}" } else { "\u{E839}" };
                        text(mem, icon, glyph, RECT { right: inner.left + p(22), ..inner }, if lit { t.accent } else { t.dim }, DT_CENTER);
                        let tl = inner.left + p(34);
                        let st = ad.status();
                        let sw = text_width(mem, small, &st);
                        let right = inner.right - p(22) - sw - p(18);
                        text(mem, body, &ad.name, RECT { left: tl, top: r.top + p(7), right, bottom: r.top + p(29) }, t.fg, DT_LEFT);
                        text(mem, small, &ad.summary(), RECT { left: tl, top: r.top + p(27), right, bottom: r.bottom - p(7) }, t.dim, DT_LEFT);
                        let sr = RECT { right: inner.right - p(22), ..inner };
                        text(mem, small, &st, sr, t.dim, DT_RIGHT);
                        let dot = p(7);
                        let (dx, cy) = (sr.right - sw - p(8) - dot, (r.top + r.bottom) / 2);
                        let dc = match (ad.up, ad.internet) {
                            (false, _) => t.off,
                            (_, Some(true)) => winrust_common::style::GOOD,
                            (_, Some(false)) => winrust_common::style::WARN,
                            _ => t.accent,
                        };
                        shape(mem, RECT { left: dx, top: cy - dot / 2, right: dx + dot, bottom: cy - dot / 2 + dot }, dc, rd(dot));
                        text(mem, icon_s, if *open { "\u{E70D}" } else { "\u{E76C}" }, inner, t.dim, DT_RIGHT);
                    }
                    Row::Wifi(nw, note) => {
                        let busy = a.connecting.as_ref().is_some_and(|c| c.0 == nw.ssid);
                        // signal: four rising bars, the lit ones in the text colour (accent when connected)
                        let (bw, gap, bh) = (p(3), p(2), p(14));
                        let (bx, by) = (inner.left + p(2), (r.top + r.bottom + bh) / 2);
                        for k in 0..4 {
                            let h = bh * (k + 1) / 4;
                            let lit = (k as u32) < bars(nw.quality);
                            let c = if !lit { t.off } else if nw.connected { t.accent } else { t.fg };
                            let x = bx + k * (bw + gap);
                            shape(mem, RECT { left: x, top: by - h, right: x + bw, bottom: by }, c, rd(2));
                        }
                        let tl = inner.left + p(34);
                        text(mem, body, &nw.ssid, RECT { left: tl, top: r.top + p(7), right: inner.right - p(52), bottom: r.top + p(29) }, t.fg, DT_LEFT);
                        let sub = if busy { t!("Подключение…", "Connecting…", ja: "接続中…", pt: "Conectando…", zh: "正在连接…", es: "Conectando…", de: "Verbindung wird hergestellt …", fr: "Connexion…", tr: "Bağlanıyor…", tw: "正在連線…", uk: "Підключення…").into() } else { note.clone() };
                        text(mem, small, &sub, RECT { left: tl, top: r.top + p(27), right: inner.right - p(52), bottom: r.bottom - p(7) }, if busy || nw.connected { t.accent } else { t.dim }, DT_LEFT);
                        if nw.connected {
                            text(mem, icon_s, "\u{E73E}", inner, t.accent, DT_RIGHT);
                        } else if nw.sec.is_none_or(|s| s.needs_key()) && nw.profile.is_none() {
                            text(mem, icon_s, "\u{E72E}", inner, t.dim, DT_RIGHT);
                        }
                    }
                    Row::Item(label, value, cmd) => {
                        let mut inner = inner;
                        if let Cmd::Uninstall(_, src) = cmd {
                            // the program's icon on the left, as in Windows' list
                            let sz = p(24);
                            let ic = program_icon(src, sz);
                            DrawIconEx(mem, inner.left, (inner.top + inner.bottom - sz) / 2, ic, sz, sz, 0, null_mut(), DI_NORMAL);
                            inner.left += sz + p(12);
                        }
                        if let Cmd::Video(v) = cmd {
                            let (w, h) = (p(64), p(36));
                            let top = (inner.top + inner.bottom - h) / 2;
                            picture(mem, RECT { left: inner.left, top, right: inner.left + w, bottom: top + h }, rd(8), (v.preview.clone(), None));
                            let playing = playing.get_or_insert_with(winrust_common::live_wallpaper::Live::load);
                            let chosen = live::chosen(playing, &v.path);
                            text(mem, body, label, RECT { left: inner.left + w + p(14), right: inner.right - p(30), ..inner }, if chosen { t.accent } else { t.fg }, DT_LEFT);
                            if chosen {
                                text(mem, icon_s, "\u{E73E}", inner, t.accent, DT_RIGHT);
                            }
                        } else {
                        let armed = a.armed.as_deref() == Some(label.as_str());
                        let lw = text_width(mem, body, label).min((inner.right - inner.left) * 3 / 5);
                        text(mem, body, label, RECT { right: inner.left + lw, ..inner }, if armed { winrust_common::style::BAD } else { t.fg }, DT_LEFT);
                        let value = if armed { t!("Нажмите ещё раз", "Click again", ja: "もう一度クリック", pt: "Clique de novo", zh: "再次点击", es: "Haz clic de nuevo", de: "Erneut klicken", fr: "Cliquez à nouveau", tr: "Tekrar tıkla", tw: "再按一下", uk: "Натисніть ще раз").to_string() } else { value.clone() };
                        let default = match cmd {
                            Cmd::DefaultApps(_, done) => Some(*done),
                            _ => None,
                        };
                        let ink = if armed { winrust_common::style::BAD } else if default == Some(true) { winrust_common::style::GOOD } else if default == Some(false) || matches!(cmd, Cmd::Vpn(v) if v.on) || value == t!("Подключено", "Connected", ja: "接続済み", pt: "Conectado", zh: "已连接", es: "Conectado", de: "Verbunden", fr: "Connecté", tr: "Bağlı", tw: "已連線", uk: "Підключено") { t.accent } else { t.dim };
                        text(mem, body, &value, RECT { left: inner.left + lw + p(16), right: inner.right - p(22), ..inner }, ink, DT_RIGHT);
                        // a finished default shows a check; a row that still needs setup keeps the arrow
                        let (glyph, icon_ink) = match default {
                            Some(true) => ("\u{E73E}", ink),
                            Some(false) => ("\u{E76C}", ink),
                            None => ("\u{E76C}", t.dim),
                        };
                        text(mem, icon_s, glyph, inner, icon_ink, DT_RIGHT);
                        }
                    }
                    Row::Preview(k) => {
                        let top = r.top - p(ROW_H * *k as i32);
                        let (h, mid) = (p(ROW_H * 4 - 20), (r.left + r.right) / 2);
                        let w = (h * GetSystemMetrics(SM_CXSCREEN) / GetSystemMetrics(SM_CYSCREEN).max(1)).min(r.right - r.left - p(32));
                        let sv = SaveDC(mem);
                        IntersectClipRect(mem, r.left, r.top, r.right, r.bottom);
                        let playing = playing.get_or_insert_with(winrust_common::live_wallpaper::Live::load);
                        picture(mem, RECT { left: mid - w / 2, top: top + p(10), right: mid - w / 2 + w, bottom: top + p(10) + h }, rd(12), live::shown(playing).unwrap_or_else(winrust_common::wallpaper::stamp));
                        RestoreDC(mem, sv);
                    }
                    Row::Styles(k) | Row::Swatches(k) => {
                        // drawn whole in each of its two rows, clipped to it
                        let top = r.top - p(ROW_H * (*k % 2) as i32);
                        let sv = SaveDC(mem);
                        IntersectClipRect(mem, r.left, r.top, r.right, r.bottom);
                        if matches!(row, Row::Swatches(_)) {
                            look::swatches(mem, RECT { top, ..r }, small, t, a.dpi);
                        } else {
                            let w = (r.right - r.left) / look::GALLERY_COLS as i32;
                            for c in 0..look::GALLERY_COLS {
                                let x = r.left + w * c as i32;
                                look::card(mem, RECT { left: x, top, right: x + w, bottom: top + p(ROW_H * 2) }, *k as usize / 2 * look::GALLERY_COLS + c, small, t, a.dpi);
                            }
                        }
                        RestoreDC(mem, sv);
                    }
                    Row::Arrange(k) => {
                        // the whole picture is drawn in every slot, clipped to it: scrolling shows the right part of it
                        let top = r.top - p(ROW_H * *k as i32);
                        let bx = RECT { left: r.left + p(16), top: top + p(10), right: r.right - p(16), bottom: top + p(ROW_H * 4) - p(10) };
                        let sv = SaveDC(mem);
                        IntersectClipRect(mem, r.left, r.top, r.right, r.bottom);
                        shape(mem, RECT { left: r.left, top, right: r.right, bottom: top + p(ROW_H * 4) }, t.card, 0);
                        let map = arr_map(&a.layout, bx);
                        let sel = display::selected_index();
                        for (j, m) in a.layout.iter().enumerate() {
                            let (x, y) = match &a.arr {
                                Some(d) if d.idx == j => d.cur,
                                _ => (m.x, m.y),
                            };
                            let (x0, y0) = map.dev(x, y);
                            let (x1, y1) = map.dev(x + m.w, y + m.h);
                            let mr = RECT { left: x0, top: y0, right: x1, bottom: y1 };
                            let dragging = a.arr.as_ref().is_some_and(|d| d.idx == j);
                            shape(mem, mr, if j == sel { t.accent } else { t.off }, rd(6));
                            shape(mem, inset(mr, p(2)), if j == sel { mix(t.accent, t.bg, if dragging { 0.0 } else { 0.25 }) } else { mix(t.card, t.fg, 0.1) }, rd(5));
                            text(mem, title, &(j + 1).to_string(), mr, if j == sel { rgb(255, 255, 255) } else { t.fg }, DT_CENTER);
                            if m.primary {
                                shape(mem, RECT { left: x0 + (x1 - x0) / 2 - p(14), top: y1 - p(10), right: x0 + (x1 - x0) / 2 + p(14), bottom: y1 - p(6) }, if j == sel { rgb(255, 255, 255) } else { t.dim }, rd(4));
                            }
                        }
                        RestoreDC(mem, sv);
                    }
                    Row::Slider(label, src) => {
                        text(mem, body, label, inner, t.fg, DT_LEFT);
                        let (l, rt) = track(cw, a.dpi);
                        let v = audio::volume(*src);
                        let (cy, h) = ((r.top + r.bottom) / 2, p(4));
                        shape(mem, RECT { left: l, top: cy - h / 2, right: rt, bottom: cy + h / 2 }, t.off, rd(h));
                        let x = l + ((rt - l) as f32 * v.unwrap_or(0.0)) as i32;
                        shape(mem, RECT { left: l, top: cy - h / 2, right: x, bottom: cy + h / 2 }, t.accent, rd(h));
                        if v.is_some() {
                            shape(mem, RECT { left: x - p(11), top: cy - p(11), right: x + p(11), bottom: cy + p(11) }, t.sep, rd(22));
                            shape(mem, RECT { left: x - p(10), top: cy - p(10), right: x + p(10), bottom: cy + p(10) }, rgb(255, 255, 255), rd(20));
                        }
                        let pct = v.map_or("—".into(), |v| format!("{}%", (v * 100.0).round() as u32));
                        text(mem, body, &pct, RECT { right: l - p(16), ..inner }, t.dim, DT_RIGHT);
                    }
                }
                home::veil(mem, r, t.bg, 1.0 - ap, 0);
            }
    }
}
