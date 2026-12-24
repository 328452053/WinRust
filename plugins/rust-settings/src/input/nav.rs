//! Page navigation, home tile clicks, layout toggling, and scroll clamping.

use super::*;

/// Reads the rows of the page on screen again (not while a list is open or something is being dragged). The rows are read
/// outside the borrow of the state: the Win32/COM calls that read them can run the window procedure (STA message pumping).
pub(crate) unsafe fn refresh_page(hwnd: HWND) {
    unsafe {
        let (page, busy, mut apps) = APP.with_borrow_mut(|a| (a.page, a.pick.is_some() || a.drag.is_some() || a.arr.is_some(), a.apps.take()));
        let (rows, layout) = if busy { (None, None) } else { (dynamic(page, &mut apps), (page == 0).then(display::layout)) };
        APP.with_borrow_mut(|a| {
            a.apps = apps;
            if let Some(l) = layout {
                a.layout = l;
            }
            if let Some(rows) = rows {
                if let Some(p) = a.pages.get_mut(page) {
                    if page == SECURITY_PAGE {
                        p.title = security::page_title();
                    }
                    p.rows = rows;
                }
                a.hover = a.hover.filter(|&i| a.pages.get(a.page).is_some_and(|p| i < p.rows.len()));
            }
        });
        clamp_scroll(hwnd, 0);
        InvalidateRect(hwnd, null(), 0);
    }
}

/// Opens page `i` (the pages that change by themselves are read fresh).
pub(crate) unsafe fn goto(hwnd: HWND, i: usize) {
    unsafe { show_page(hwnd, i, false) }
}

/// Grows tile `i` into its page.
pub(crate) unsafe fn open_tile(hwnd: HWND, i: usize) {
    unsafe { show_page(hwnd, i, true) }
}

unsafe fn show_page(hwnd: HWND, i: usize, from_tile: bool) {
    unsafe {
        close_prompt(hwnd);
        let search = GetDlgItem(hwnd, APP_SEARCH);
        if !search.is_null() {
            SetFocus(hwnd);
            DestroyWindow(search);
        }
        APP.with_borrow_mut(|a| {
            (a.pick, a.armed, a.focus, a.found) = (None, None, None, None);
            (a.page, a.scroll, a.hover, a.home) = (i, 0, None, false);
            a.app_query.clear();
            if i == APPS_PAGE {
                a.apps = None; // read the programs again
            }
            if i == SECURITY_PAGE {
                security::close_view();
                security::forget();
            }
        });
        // Reads below can pump messages: the first paint of the page must already know its transition.
        home::FX.with_borrow_mut(|f| f.enter(from_tile.then_some((i, true))));
        match i {
            APPS_PAGE | SEARCH_PAGE => open_app_search(hwnd),
            NET_PAGE => {
                wifi::scan();
                hotspot::refresh(ping);
            }
            BT_PAGE => bt::refresh(ping),
            WINRUST_UPDATE_PAGE => maybe_auto_check_winrust(),
            2 => {
                if ext::TEMP_BYTES.load(std::sync::atomic::Ordering::Relaxed) == u64::MAX {
                    ext::measure_temp(ping);
                }
                ext::measure_bin(ping);
            }
            _ => {}
        }
        refresh_page(hwnd);
    }
}

/// The button came up: the tile it went down on opens, unless the pointer left it.
pub(crate) unsafe fn release_tile(hwnd: HWND, lp: LPARAM) {
    unsafe {
        let Some(i) = home::FX.with_borrow_mut(|f| {
            let i = f.pressed;
            f.release();
            i
        }) else { return };
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        if tile_under(rc.right, (lp & 0xFFFF) as i16 as i32, (lp >> 16) as i16 as i32) == Some(i) {
            open_tile(hwnd, i);
        }
        InvalidateRect(hwnd, null(), 0);
    }
}

pub(crate) fn tile_under(cw: i32, x: i32, y: i32) -> Option<usize> {
    if is_list_layout() {
        return None;
    }
    APP.with_borrow(|a| if a.home { home::tile_at(SEARCH_PAGE, cw, a.dpi, a.scroll, x, y) } else { None })
}

/// Switches between the home-grid layout and the left-sidebar list layout, persisting the choice.
pub(crate) unsafe fn toggle_layout(hwnd: HWND, go_home_on_grid: bool) {
    let next = !is_list_layout();
    set_list_layout(next);
    unsafe {
        close_prompt(hwnd);
        let page = APP.with_borrow_mut(|a| {
            (a.pick, a.armed, a.hover, a.nav_hover, a.layout_hover, a.focus) = (None, None, None, None, false, None);
            a.page
        });
        if next {
            goto(hwnd, page);
        } else if go_home_on_grid {
            let search = GetDlgItem(hwnd, APP_SEARCH);
            if !search.is_null() {
                SetFocus(hwnd);
                DestroyWindow(search);
            }
            APP.with_borrow_mut(|a| {
                a.scroll = 0;
                a.home = true;
                a.app_query.clear();
            });
            clamp_scroll(hwnd, 0);
            home::FX.with_borrow_mut(|f| f.enter(None));
        } else {
            let search = GetDlgItem(hwnd, APP_SEARCH);
            if !search.is_null() {
                let mut rc: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rc);
                let dpi = APP.with_borrow(|a| a.dpi);
                let (_, e) = search_rect(rc.right, dpi);
                MoveWindow(search, e.left, e.top, e.right - e.left, e.bottom - e.top, 1);
            }
            clamp_scroll(hwnd, 0);
        }
        InvalidateRect(hwnd, null(), 0);
    }
}

/// The page shrinks back into its tile (or returns from a Security sub-page to the card grid).
pub(crate) unsafe fn go_home(hwnd: HWND) {
    unsafe {
        if APP.with_borrow(|a| !a.home && a.page == SECURITY_PAGE) && !security::is_home() {
            security::close_view();
            APP.with_borrow_mut(|a| { (a.scroll, a.hover, a.armed) = (0, None, None); });
            refresh_page(hwnd);
            InvalidateRect(hwnd, null(), 0);
            return;
        }
        if is_list_layout() {
            return;
        }
        close_prompt(hwnd);
        let search = GetDlgItem(hwnd, APP_SEARCH);
        if !search.is_null() {
            SetFocus(hwnd);
            DestroyWindow(search);
        }
        let from = APP.with_borrow_mut(|a| {
            (a.pick, a.armed) = (None, None);
            (a.scroll, a.hover, a.home) = (0, None, true);
            a.app_query.clear();
            a.page
        });
        home::FX.with_borrow_mut(|f| f.enter(Some((from, false))));
        InvalidateRect(hwnd, null(), 0);
    }
}


/// The most the view on screen (the home grid, the Security cards or the rows of a page) can be scrolled (logical px) in a
/// client area `cw` x `ch` (device px).
pub(crate) fn view_max(a: &App, cw: i32, ch: i32) -> i32 {
    if a.home {
        home::home_max_scroll(SEARCH_PAGE, cw, ch, a.dpi.max(1))
    } else if a.page == SECURITY_PAGE && security::is_home() {
        security::home_max_scroll(cw, ch, a.dpi.max(1))
    } else {
        max_scroll(a.pages.get(a.page).map_or(0, |p| p.rows.len()), ch * 96 / a.dpi.max(1))
    }
}

pub(crate) unsafe fn clamp_scroll(hwnd: HWND, by: i32) {
    unsafe {
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        APP.with_borrow_mut(|a| {
            a.scroll = (a.scroll + by).clamp(0, view_max(a, rc.right, rc.bottom));
            a.nav_scroll = a.nav_scroll.clamp(0, nav_max_scroll(SEARCH_PAGE, rc.bottom * 96 / a.dpi.max(1)));
        });
    }
}

