//! Where the text goes: over the WinRust bar, beside the tray or at the left end. The bar itself is only looked at.
use std::ptr::null_mut;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;
use winrust_common::style::{self, Pal, Side};

// logical pixels, scaled with the bar
const GAP: i32 = 16; // from the text to the tray or the screen's edge
const DIVIDER: i32 = 5; // the bar's own line, left of the tray: GAP leaves as much air on both sides of it
const WIDTH: i32 = 360; // of the text
const PAD: i32 = 8; // from the text to its frame
const MARGIN: i32 = 3; // from the frame to the bar's edges
const INSET: i32 = 4; // from the edge of View Bar Spotify to its cover, and what a letter itself leaves free

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    fn meets(self, o: Area) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
}

/// The bar's colours, corners and font.
#[derive(Clone, Copy, PartialEq)]
pub struct Look {
    pub bg: u32,
    pub line: u32,
    pub hover: u32,
    pub text: u32,
    pub dim: u32,
    pub square: bool,
    pub face: &'static str,
}

impl Look {
    fn now() -> Look {
        let &Pal { bg, line, hover, text, dim, .. } = style::pal();
        Look { bg, line, hover, text, dim, square: style::style().square(), face: style::ui_face() }
    }
}

/// Our window on the bar, the bar's scale and edge, and which end of it the text is at.
#[derive(Clone, Copy, PartialEq)]
pub struct Spot {
    pub area: Area,
    pub dpi: i32,
    pub left: bool,
    pub top: bool,
    pub look: Look,
}

impl Spot {
    pub fn px(&self, logical: i32) -> i32 {
        logical * self.dpi / 96
    }

    /// How round a corner is: not at all in the styles with square ones.
    pub fn radius(&self, logical: i32) -> i32 {
        if self.look.square { 0 } else { self.px(logical) }
    }

    /// Whether `to` is this spot in another place along the bar, and nothing else is new.
    pub fn slid(&self, to: &Spot) -> bool {
        self != to && Spot { area: Area { x: to.area.x, ..self.area }, ..*self } == *to
    }

    /// From the text to what it disappears into: the tray's divider or the screen's edge.
    pub fn air(&self) -> i32 {
        self.px(GAP) - if self.left { 0 } else { self.px(DIVIDER) }
    }

    /// The room for the text.
    pub fn room(&self) -> i32 {
        (self.area.w - self.air() - self.px(PAD)).max(1)
    }

    /// The frame around a text of this width, inside our window.
    pub fn frame(&self, text: i32) -> Area {
        let (out, w, m) = (self.air() - self.px(PAD), text + 2 * self.px(PAD), self.px(MARGIN));
        Area { x: if self.left { out } else { self.area.w - out - w }, y: m, w, h: self.area.h - 2 * m }
    }
}

/// Our window on this bar: the text, its frame, and the air up to what it disappears into.
fn span(bar: Area, tray: i32, dpi: i32, left: bool) -> Area {
    let px = |v: i32| v * dpi / 96;
    let (room, end) = (px(GAP) + px(WIDTH) + px(PAD), tray - px(DIVIDER));
    let (x, right) = if left { (bar.x, (bar.x + room).min(end)) } else { ((tray - room).max(bar.x), end) };
    Area { x, w: right - x, ..bar }
}

/// Beside the tray there may be the View Bar Spotify widget already: then the text goes to the left of it, as far from its
/// cover as from the tray's divider.
fn beside(bar: Area, tray: i32, widget: Option<Area>, dpi: i32) -> Area {
    let r = span(bar, tray, dpi, false);
    match widget.filter(|v| v.meets(r)) {
        Some(v) => span(bar, v.x + (INSET + DIVIDER) * dpi / 96, dpi, false),
        None => r,
    }
}

fn area(h: HWND) -> Option<Area> {
    let mut r = RECT::default();
    (unsafe { GetWindowRect(h, &mut r) } != 0).then_some(Area { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top })
}

/// The top-level windows of a class.
fn windows(class: *const u16, title: *const u16) -> impl Iterator<Item = HWND> {
    let next = move |last| Some(unsafe { FindWindowExW(null_mut(), last, class, title) }).filter(|h: &HWND| !h.is_null());
    std::iter::successors(next(null_mut()), move |&h| next(h))
}

/// The View Bar Spotify widget on this bar, while it shows. Its window is wider than what it draws, which ends at the
/// window's right end; beside that the window is see-through, for the mouse as well.
fn view_bar(bar: HWND, on: Area) -> Option<Area> {
    static LAST: AtomicI32 = AtomicI32::new(0); // for when something covers the widget
    let shown = windows(w!("ViewBarSpotify"), w!("View Bar Spotify")).filter(|&h| unsafe { IsWindowVisible(h) } != 0);
    let (h, v) = shown.filter_map(|h| Some((h, area(h)?))).find(|(_, v)| v.meets(on))?;
    let end = v.x + v.w;
    let at = |x| unsafe { WindowFromPoint(POINT { x, y: v.y + v.h / 2 }) };
    let drawn = first_in(v.x, end - 1, |x| at(x) == h).filter(|&x| x == v.x || unsafe { GetAncestor(at(x - 1), GA_ROOT) } == bar);
    if let Some(x) = drawn { LAST.store(x, Relaxed); }
    let x = LAST.load(Relaxed).clamp(v.x, end);
    Some(Area { x, w: end - x, ..v })
}

/// The first of from..=to that is in, when all after it are, too. None: not even the last one.
fn first_in(from: i32, to: i32, is_in: impl Fn(i32) -> bool) -> Option<i32> {
    let (mut a, mut b) = (from, to);
    while a < b {
        let mid = a + (b - a) / 2;
        if is_in(mid) { b = mid } else { a = mid + 1 }
    }
    is_in(b).then_some(b)
}

/// Whether the bar goes from end to end. A dock is only as wide as its icons and has no room for a text.
unsafe fn is_full(bar: HWND, b: Area) -> bool {
    unsafe {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST), &mut m) != 0 && b.w * 10 >= (m.rcMonitor.right - m.rcMonitor.left) * 9
    }
}

/// The WinRust bar and where the text goes above it. None: no bar, hidden, standing on a side, or a dock.
pub fn place(left: bool) -> Option<(HWND, Spot)> {
    unsafe {
        let bar = windows(w!("topbar"), std::ptr::null()).next().filter(|&b| IsWindowVisible(b) != 0)?;
        let pid = |h| {
            let mut p = 0;
            GetWindowThreadProcessId(h, &mut p);
            p
        };
        // the bar keeps a hidden "Shell_TrayWnd" with the tray's place in it; Explorer may have one of its own
        let host = windows(w!("Shell_TrayWnd"), std::ptr::null()).find(|&h| pid(h) == pid(bar))?;
        let tray = area(FindWindowExW(host, null_mut(), w!("TrayNotifyWnd"), std::ptr::null()))?.x;
        let (b, dpi) = (area(bar)?, GetDpiForWindow(bar) as i32);
        let area = if left { span(b, tray, dpi, true) } else { beside(b, tray, view_bar(bar, b), dpi) };
        let top = style::tiling_top() || style::side() == Side::Top;
        (b.w > b.h && is_full(bar, b) && area.w > 0 && b.h > 0).then(|| (bar, Spot { area, dpi, left, top, look: Look::now() }))
    }
}

/// Whether the mouse is on this frame and nothing else covers the bar there. Our windows let the mouse through, so what
/// Windows finds under it is the bar: clicks go on to it as if we were not there.
pub fn pointed(bar: HWND, spot: &Spot, f: Area) -> bool {
    let mut p = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut p) != 0
            && (0..f.w).contains(&(p.x - spot.area.x - f.x))
            && (0..spot.area.h).contains(&(p.y - spot.area.y))
            && GetAncestor(WindowFromPoint(p), GA_ROOT) == bar
    }
}

/// Shows our window just above the bar, not simply on top: menus and full screen windows cover the text like they cover
/// the bar. Windows refuses a place under a window of an elevated program (the bar's own popups and helpers), so this
/// goes up from the bar to the first place it allows.
pub fn raise(hwnd: HWND, bar: HWND) {
    const STAY: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    let mut above = bar;
    unsafe {
        if IsWindowVisible(hwnd) == 0 {
            ShowWindow(hwnd, SW_SHOWNA); // this also puts it on top, so it comes first
        }
        loop {
            above = GetWindow(above, GW_HWNDPREV);
            if above.is_null() { break; }
            if above == hwnd || SetWindowPos(hwnd, above, 0, 0, 0, 0, STAY) != 0 { return; }
        }
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, STAY); // the bar is on top of all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: Area = Area { x: 0, y: 2088, w: 3840, h: 72 };

    #[test]
    fn text_goes_beside_the_tray_or_to_the_far_left() {
        assert_eq!(span(BAR, 2994, 144, false), Area { x: 2418, w: 569, ..BAR });
        assert_eq!(span(BAR, 2994, 144, true), Area { x: 0, w: 576, ..BAR });
        // a short bar: never past its left end or over the tray
        let short = Area { x: 100, w: 600, ..BAR };
        assert_eq!(span(short, 400, 96, false), Area { x: 100, w: 295, ..BAR });
        assert_eq!(span(short, 400, 96, true), Area { x: 100, w: 295, ..BAR });
    }

    #[test]
    fn text_makes_room_for_view_bar_only_where_they_meet() {
        let widget = |x| Some(Area { x, w: 330, ..BAR });
        assert_eq!(beside(BAR, 2994, None, 144), span(BAR, 2994, 144, false));
        let r = beside(BAR, 2994, widget(2655), 144);
        assert_eq!(r.x + r.w, 2655 + 6); // so the text ends 16 pixels before the cover
        assert_eq!(beside(BAR, 2994, widget(900), 144), span(BAR, 2994, 144, false)); // the user dragged it away
    }

    #[test]
    fn finds_where_the_widget_begins() {
        for x in [10, 11, 57, 98, 99] {
            assert_eq!(first_in(10, 99, |i| i >= x), Some(x));
        }
        assert_eq!(first_in(10, 99, |_| false), None); // something covers it
    }

    const LOOK: Look = Look { bg: 0, line: 0, hover: 0, text: 0, dim: 0, square: false, face: "" };

    #[test]
    fn a_spot_that_only_slid_is_told_from_one_that_looks_different() {
        let s = Spot { area: BAR, dpi: 96, left: false, top: false, look: LOOK };
        assert!(s.slid(&Spot { area: Area { x: 9, ..BAR }, ..s }));
        for other in [s, Spot { dpi: 144, ..s }, Spot { area: Area { x: 9, w: 99, ..BAR }, ..s }, Spot { look: Look { text: 1, ..LOOK }, ..s }] {
            assert!(!s.slid(&other));
        }
    }

    #[test]
    fn the_frame_leaves_the_same_air_around_the_text_at_both_ends() {
        for (left, dpi) in [(true, 96), (false, 96), (true, 144), (false, 144)] {
            let s = Spot { area: span(BAR, 2994, dpi, left), dpi, left, top: false, look: LOOK };
            assert_eq!(s.room(), s.px(WIDTH));
            for text in [s.room(), 50] {
                let (f, pad) = (s.frame(text), s.px(PAD));
                let from = if left { s.air() } else { s.area.w - s.air() - text };
                assert_eq!((from - f.x, f.x + f.w - from - text), (pad, pad));
                assert!(f.x >= 0 && f.x + f.w <= s.area.w);
            }
        }
    }

    #[test]
    fn text_is_raised_just_above_the_bar_and_stays_under_what_covers_it() {
        let window = || unsafe { CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("STATIC"), std::ptr::null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), null_mut(), std::ptr::null()) };
        let (text, bar, game) = (window(), window(), window()); // each new one is on top
        let above = |h: HWND| {
            let up = |&h: &HWND| Some(unsafe { GetWindow(h, GW_HWNDPREV) }).filter(|h| !h.is_null());
            std::iter::successors(Some(h), up).skip(1).filter(|h| [text, bar, game].contains(h)).collect::<Vec<_>>()
        };
        assert_eq!(above(text), [bar, game]);
        raise(text, bar);
        assert_eq!(above(bar), [text, game]);
        raise(text, bar);
        assert_eq!(above(bar), [text, game]);
        // the bar was put on top of everything, as it is when Start opens
        assert!(unsafe { SetWindowPos(bar, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) } != 0);
        assert_eq!(above(text), [game, bar]);
        raise(text, bar);
        assert_eq!(above(bar), [text]);
    }
}
