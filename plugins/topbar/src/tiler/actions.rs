//! What the keys and the mouse do to the tiles: trading places, resizing the split, floating one out.
use super::*;

fn swap(a: HWND, b: HWND) {
    STATE.with_borrow_mut(|s| {
        let at = |w| s.order.iter().position(|o| o.w == w);
        if let (Some(i), Some(j)) = (at(a), at(b)) {
            s.order.swap(i, j);
        }
    });
}

/// The end of a drag: a moved tile trades places with the one under the pointer (or joins the monitor it was dropped on);
/// a resize across the main split changes the ratio, any other resize goes back into its tile.
pub(crate) unsafe fn dropped(w: HWND, moved: bool) {
    let mut p: POINT = zeroed();
    if moved && GetCursorPos(&mut p) != 0 {
        let open = open_windows();
        let places = STATE.with_borrow(|s| targets(s, &open));
        if let Some(&(other, _)) = places.iter().find(|&&(o, r)| o != w && p.x >= r[0] && p.x < r[2] && p.y >= r[1] && p.y < r[3]) {
            swap(w, other);
        }
    } else if !moved {
        if let Some((_, work, dpi)) = monitor(w) {
            let now = visible(w);
            STATE.with_borrow_mut(|s| {
                // a tile dragged over from another monitor (its size changes with the DPI) says nothing about the split
                let inside = |r: &Rect| r[0] >= work[0] && r[1] >= work[1] && r[2] <= work[2] && r[3] <= work[3];
                let was = s.order.iter().find(|o| o.w == w).and_then(|o| o.sent).filter(inside);
                if let Some(ratio) = was.and_then(|was| ratio_after(work, s.gap * dpi / 96, s.ratio, was, now)) {
                    s.ratio = ratio;
                }
            });
            save();
        }
    }
    relay();
}

/// Focus or move in a direction, from the window in front.
pub(super) unsafe fn go(dir: Dir, moving: bool) {
    let open = open_windows();
    let places = STATE.with_borrow(|s| targets(s, &open));
    let front = GetForegroundWindow();
    let rects: Vec<Rect> = places.iter().map(|p| p.1).collect();
    let Some(from) = places.iter().position(|p| p.0 == front) else { return };
    let Some(to) = neighbor(&rects, from, dir) else { return };
    let other = places[to].0;
    if !moving {
        bring(other);
        return;
    }
    if IsZoomed(front) != 0 || IsZoomed(other) != 0 {
        return; // a maximized window has no tile to trade
    }
    swap(front, other);
    // moved at once, not asynchronously: the relayout below asks which monitor each one is on now
    put(front, rects[to], 0);
    put(other, rects[from], 0);
    relay();
}

/// The window in front takes the big tile of its monitor; from there it trades with the second one.
pub(super) unsafe fn promote() {
    let open = open_windows();
    let places = STATE.with_borrow(|s| targets(s, &open));
    let front = GetForegroundWindow();
    let Some((screen, ..)) = monitor(front) else { return };
    let here: Vec<HWND> = places.iter().map(|p| p.0).filter(|&w| monitor(w).is_some_and(|m| m.0 == screen)).collect();
    let Some(at) = here.iter().position(|&w| w == front) else { return };
    let Some(&other) = here.get(if at == 0 { 1 } else { 0 }) else { return };
    swap(front, other);
    relay();
}

pub(super) unsafe fn toggle_float() {
    let w = GetForegroundWindow();
    let tiled = STATE.with_borrow_mut(|s| {
        if let Some(i) = s.floating.iter().position(|&f| f == w) {
            s.floating.swap_remove(i);
            return None;
        }
        let i = s.order.iter().position(|o| o.w == w)?;
        s.floating.push(w);
        Some(s.order.remove(i))
    });
    if let Some(win) = tiled {
        give_back(win.w, win.pid, win.before);
        save();
    }
    sync(&open_windows());
}
