//! Video rows of the live wallpaper list: thumbnail, title, a check when playing and, for the user's own videos, a
//! trash button that asks for a second click.

use super::cache::picture;
use super::*;
use winrust_common::live_wallpaper::Live;

/// Paints one `Cmd::Video` row in `inner` (device px); `playing` caches the wallpaper state across the rows.
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn video_row(
    mem: HDC,
    a: &App,
    t: &Theme,
    ink: &mut Ink,
    inner: RECT,
    label: &str,
    v: &live::Video,
    playing: &mut Option<Live>,
) {
    unsafe {
        let p = |v: i32| (v as f64 * (a.dpi as f64 / 96.0)) as i32;
        let rd = |v: i32| if t.square { 0 } else { p(v) };
        let (w, h) = (p(64), p(36));
        let top = (inner.top + inner.bottom - h) / 2;
        picture(mem, RECT { left: inner.left, top, right: inner.left + w, bottom: top + h }, rd(8), (v.preview.as_deref(), None));
        let cur = playing.get_or_insert_with(Live::load);
        let chosen = live::chosen(cur, &v.path);
        let own = live::in_own(&v.path);
        let armed = own && a.armed.as_deref() == Some(v.path.as_str());
        let again = if armed { t!("Нажмите ещё раз", "Click again", ja: "もう一度クリック", pt: "Clique de novo", zh: "再次点击", cs: "Klikněte znovu", es: "Haz clic de nuevo", de: "Erneut klicken", fr: "Cliquez à nouveau", tr: "Tekrar tıkla", tw: "再按一下", ko: "다시 클릭", uk: "Натисніть ще раз") } else { "" };
        let reserve = if own { p(32) } else { 0 };
        let check = if chosen && !armed { p(30) } else { 0 };
        let ask = if armed { text_width(mem, a.fonts[3], again) + p(10) } else { 0 };
        let ink_color = if armed { winrust_common::style::BAD } else if chosen { t.accent } else { t.fg };
        let text_left = inner.left + w + p(14);
        let text_right = (inner.right - reserve - check - ask).max(text_left);
        ink.body(14.5, label, RECT { left: text_left, right: text_right, ..inner }, ink_color, DT_LEFT);
        if chosen && !armed {
            ink.icon(13.0, "\u{E73E}", RECT { right: inner.right - reserve, ..inner }, t.accent, DT_RIGHT);
        }
        if armed {
            ink.body(12.0, again, RECT { right: inner.right - reserve, ..inner }, winrust_common::style::BAD, DT_RIGHT);
        }
        if own {
            // the trash can at the right end: a click arms it, a second click deletes the video
            ink.icon(13.0, "\u{E74D}", inner, if armed { winrust_common::style::BAD } else { t.dim }, DT_RIGHT);
        }
    }
}

/// One of the two rows of a line of wallpaper thumbnails: the line is drawn whole in both, clipped to each.
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn walls_row(mem: HDC, a: &App, t: &Theme, ink: &mut Ink, r: RECT, line: &[live::Video], half: u8, playing: &mut Option<winrust_common::live_wallpaper::Live>) {
    unsafe {
        let p = |v: i32| v * a.dpi / 96;
        let rd = |v: i32| p(v);
        // a line of pictures drawn whole in each of its two rows, clipped to it
        let top = r.top - p(ROW_H * half as i32);
        let sv = SaveDC(mem);
        IntersectClipRect(mem, r.left, r.top, r.right, r.bottom);
        let whole = ink.clip;
        ink.clip = RECT { left: r.left, top: r.top.max(whole.top), right: r.right, bottom: r.bottom.min(whole.bottom) };
        let playing = playing.get_or_insert_with(winrust_common::live_wallpaper::Live::load);
        let w = (r.right - r.left) / live::PER_LINE as i32;
        for (c, v) in line.iter().enumerate() {
            let x = r.left + w * c as i32;
            let view = RECT { left: x + p(8), top: top + p(6), right: x + w - p(8), bottom: top + p(78) };
            let chosen = live::chosen(playing, &v.path);
            if chosen {
                shape(mem, RECT { left: view.left - p(3), top: view.top - p(3), right: view.right + p(3), bottom: view.bottom + p(3) }, t.accent, rd(11));
            }
            picture(mem, view, rd(8), (v.preview.as_deref(), None));
            ink.body(12.0, &v.title, RECT { left: view.left, top: view.bottom + p(3), right: view.right, bottom: top + p(ROW_H * 2) }, if chosen { t.fg } else { t.dim }, DT_CENTER);
        }
        ink.clip = whole;
        RestoreDC(mem, sv);
    }
}
