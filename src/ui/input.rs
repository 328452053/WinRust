use super::{actions::*, lang::*, layout::*, paint::*, state::*};
use crate::*;

/// Clickable thing under the cursor (ID_*). While a panel is up only its buttons count; while a job runs nothing does.
pub(crate) unsafe fn hit(hwnd: HWND, lp: isize) -> Option<usize> {
    let (x, y) = ((lp & 0xFFFF) as i16 as f32, ((lp >> 16) & 0xFFFF) as i16 as f32);
    let mut rc: RECT = zeroed();
    let s = scale();
    GetClientRect(hwnd, &mut rc);
    let w = rc.right as f32 / s;
    let inside = |b: Box4| x >= b[0] * s && x <= b[2] * s && y >= b[1] * s && y <= b[3] * s;
    if SETTINGS.get().is_some() {
        let (_, _, closeb) = settings_boxes(w);
        return if inside(switch_box(w)) { Some(ID_SWITCH) } else if inside(closeb) { Some(ID_CANCEL) } else { None };
    }
    if DIALOG.with_borrow(|d| d.is_some()) {
        let (_, cancel, ok) = dialog_boxes(w);
        return if inside(ok) { Some(ID_OK) } else if inside(cancel) { Some(ID_CANCEL) } else { None };
    }
    if BUSY.load(Relaxed) {
        return None;
    }
    if inside(lang_box(w)) {
        return Some(ID_LANG);
    }
    if update::NEWER.lock().unwrap().is_some() && inside(update_box(w)) {
        return Some(ID_UPDATE);
    }
    let n_inst = rows().any(|i| INSTALLED[i].load(Relaxed));
    match PAGE.get() {
        0 => {
            for (k, &id) in MODE_CARDS.iter().enumerate() {
                if inside(card_box(k)) {
                    return Some(id);
                }
            }
            if n_inst && inside(rollback_box(w)) {
                return Some(ID_ROLLBACK);
            }
            if n_inst && winrust_common::shortcuts::tool_exe().is_some() && inside(shortcuts_box()) {
                return Some(ID_SHORTCUTS);
            }
            if !n_inst && inside(try_box()) {
                return Some(ID_TRY);
            }
            if any_stale() && inside(back_box()) {
                return Some(ID_UPD_PAGE);
            }
            let off = INSTALL_MODE.get() == ID_RECOMMENDED && safe_steps().1;
            (inside(primary_box()) && !off).then_some(ID_MAIN)
        }
        1 => {
            if gear_box().is_some_and(|(_, b)| inside(b)) {
                return Some(ID_GEAR);
            }
            if shortcuts_row_box().is_some_and(|(_, b)| inside(b)) {
                return Some(ID_SHORTCUTS);
            }
            if let Some(i) = lines().into_iter().find_map(|(_, i, r)| i.filter(|&i| inside(r) && (!UPD_ONLY.get() || STALE[i].load(Relaxed)))) {
                return Some(ID_CHECK + i);
            }
            if inside(back_box()) {
                return Some(ID_BACK);
            }
            let off = if UPD_ONLY.get() { picked().is_empty() } else { diff() == (vec![], vec![]) && !any_stale() };
            (inside(primary_box()) && !off).then_some(ID_MAIN)
        }
        3 => {
            if show_default_link() && inside(default_apps_box()) {
                return Some(ID_DEFAULT_APPS);
            }
            if inside(back_box()) {
                return Some(ID_BACK);
            }
            inside(primary_box()).then_some(ID_MAIN)
        }
        _ => None,
    }
}

pub(crate) unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return 1,
        WM_MOUSEMOVE => {
            let h = hit(hwnd, lp);
            if h != HOVER.get() {
                HOVER.set(h);
                InvalidateRect(hwnd, null(), 0);
            }
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
        }
        WM_SETCURSOR if (lp & 0xFFFF) as u32 == HTCLIENT => {
            SetCursor(LoadCursorW(null_mut(), if HOVER.get().is_some() { IDC_HAND } else { IDC_ARROW }));
            return 1;
        }
        WM_MOUSELEAVE => {
            HOVER.set(None);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_LBUTTONUP => {
            if let Some(i) = hit(hwnd, lp) {
                click(hwnd, i);
            }
        }
        WM_KEYDOWN if SETTINGS.get().is_some() && wp as u16 == VK_ESCAPE => {
            SETTINGS.set(None);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_KEYDOWN if DIALOG.with_borrow(|d| d.is_some()) => match wp as u16 {
            VK_ESCAPE => close_dialog(hwnd, false),
            VK_RETURN if DIALOG.with_borrow(|d| d.as_ref().is_some_and(|d| !d.danger)) => close_dialog(hwnd, true), // a dangerous one needs the click

            _ => {}
        },
        WM_LANG_DONE => lang_changed(hwnd, wp != 0),
        WM_DONE => finished(hwnd),
        WM_TIMER if wp == 1 => {
            InvalidateRect(hwnd, null(), 0); // the progress page's animation
        }
        WM_CLOSE if BUSY.load(Relaxed) => {} // closing mid-install would leave the system half-changed
        WM_DESTROY => {
            LANG_OPEN.with(|o| {
                if let Some(h) = o.take() {
                    DestroyWindow(h);
                }
            });
            PostQuitMessage(0)
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}
