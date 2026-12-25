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
