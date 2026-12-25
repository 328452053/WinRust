//! Automatic tiling in the manner of Hyprland: while it is on, the open windows fill each monitor without overlapping, and
//! rearrange when one opens, closes or is minimized. No polling: `refresh_buttons` calls `sync` after window events.
//! Everything here runs on the bar's thread; the keyboard hook only reads `on` and posts a `Command`.
use super::*;
use std::collections::HashMap;

mod actions;
mod layout;
mod store;
mod windows;
use layout::{Dir, Mode, Rect, neighbor, ratio_after, tile};
use windows::*;
use actions::*;
pub(crate) use actions::dropped;

static ON: AtomicBool = AtomicBool::new(false);
/// One look, shortly after a window was first placed: some programs move themselves once more while starting.
pub(crate) const SETTLE_TIMER: usize = 61;

#[derive(Clone, Copy)]
pub(crate) enum Command {
    Toggle, Layout, Float, FocusLeft, FocusRight, FocusUp, FocusDown, MoveLeft, MoveRight, MoveUp, MoveDown,
    GapMore, GapLess, Promote, Wider, Narrower,
}

/// `Command` by its number, as the keyboard hook posts it.
const COMMANDS: [Command; 16] = [
    Command::Toggle, Command::Layout, Command::Float, Command::FocusLeft, Command::FocusRight, Command::FocusUp,
    Command::FocusDown, Command::MoveLeft, Command::MoveRight, Command::MoveUp, Command::MoveDown, Command::GapMore,
    Command::GapLess, Command::Promote, Command::Wider, Command::Narrower,
];

struct Win {
    w: HWND,
    pid: u32,
    /// What it was before the tiler first moved it.
    before: WINDOWPLACEMENT,
    /// The place it was last sent to: it is moved again only when that changes, so a window that refuses a size is not fought.
    sent: Option<Rect>,
}

struct State {
    mode: Mode,
    gap: i32,   // at 96 DPI
    ratio: i32, // the first window's share, percent
    /// The order of the tiles; windows on other virtual desktops or minimized keep their turn.
    order: Vec<Win>,
    floating: Vec<HWND>,
    /// The tile with the accent border: the one last in front.
    framed: HWND,
}

thread_local! {
    static STATE: RefCell<State> = const { RefCell::new(State { mode: Mode::Dwindle, gap: 8, ratio: 50, order: Vec::new(), floating: Vec::new(), framed: null_mut() }) };
}

pub(crate) fn on() -> bool {
    ON.load(Relaxed)
}

fn file() -> PathBuf {
    appdata_file("topbar-tiler.txt")
}

fn save() {
    let saved = STATE.with_borrow(|s| store::Saved {
        on: on(),
        mode: s.mode,
        gap: s.gap,
        ratio: s.ratio,
        wins: s.order.iter().map(|o| {
            let r = o.before.rcNormalPosition;
            (o.w as isize, o.pid, o.before.showCmd, [r.left, r.top, r.right, r.bottom])
        }).collect(),
    });
    let _ = std::fs::write(file(), store::format(&saved));
}

/// At the bar's start: the choice from last time, and the places of windows a killed bar left tiled.
pub(crate) fn load() {
    let Ok(text) = std::fs::read_to_string(file()) else { return };
    let saved = store::parse(&text);
    STATE.with_borrow_mut(|s| {
        (s.mode, s.gap, s.ratio) = (saved.mode, saved.gap, saved.ratio);
        s.order = saved.wins.into_iter().map(|(w, pid, show, [left, top, right, bottom])| {
            let mut before: WINDOWPLACEMENT = unsafe { zeroed() };
            before.length = size_of::<WINDOWPLACEMENT>() as u32;
            before.showCmd = show;
            before.rcNormalPosition = RECT { left, top, right, bottom };
            Win { w: w as HWND, pid, before, sent: None }
        }).collect();
    });
    ON.store(saved.on, Relaxed);
}

/// Where every tiled window of `open` belongs now, monitor by monitor. Maximized ones hold their place.
unsafe fn targets(state: &State, open: &[HWND]) -> Vec<(HWND, Rect)> {
    let mut monitors: HashMap<Rect, (Rect, i32, Vec<HWND>)> = HashMap::new();
    for win in &state.order {
        if !open.contains(&win.w) || !tileable(win.w) {
            continue;
        }
        let Some((screen, work, dpi)) = monitor(win.w) else { continue };
        monitors.entry(screen).or_insert_with(|| (work, state.gap * dpi / 96, Vec::new())).2.push(win.w);
    }
    monitors.into_values().flat_map(|(work, gap, wins)| {
        let places = tile(state.mode, work, wins.len(), gap, state.ratio);
        wins.into_iter().zip(places)
    }).collect()
}

/// Brings the tiles in line with the windows that are open (`open`, front first, as the bar lists them).
pub(crate) unsafe fn sync(open: &[HWND]) {
    if !on() {
        return;
    }
    // no borrow is held across a call that moves a window: that can run a window event, which lands here again
    STATE.with_borrow_mut(|s| {
        s.order.retain(|o| pid_of(o.w) == o.pid);
        s.floating.retain(|&w| IsWindow(w) != 0);
    });
    let new: Vec<Win> = STATE.with_borrow(|s| {
        let fresh = |w: HWND| !s.floating.contains(&w) && !s.order.iter().any(|o| o.w == w) && tileable(w);
        let mut v: Vec<Win> = open.iter().filter(|&&w| fresh(w)).filter_map(|&w| {
            let mut before = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..zeroed() };
            (GetWindowPlacement(w, &mut before) != 0).then_some(Win { w, pid: pid_of(w), before, sent: None })
        }).collect();
        // at the start the window in front leads; later ones go oldest first
        if !s.order.is_empty() {
            v.reverse();
        }
        v
    });
    let added = !new.is_empty();
    let front = GetForegroundWindow();
    let (moves, unframe, frame_now) = STATE.with_borrow_mut(|s| {
        // a new window opens next to the one that was in front
        let at = s.order.iter().position(|o| o.w == s.framed).map_or(s.order.len(), |i| i + 1);
        s.order.splice(at..at, new);
        let places = targets(s, open);
        let moves: Vec<(HWND, Rect)> = places.into_iter().filter(|&(w, to)| {
            let Some(win) = s.order.iter_mut().find(|o| o.w == w) else { return false };
            if IsZoomed(w) != 0 || win.sent == Some(to) {
                return false;
            }
            win.sent = Some(to);
            true
        }).collect();
        let now = if s.order.iter().any(|o| o.w == front) { front } else { null_mut() };
        let old = s.framed;
        if !now.is_null() {
            s.framed = now;
        }
        (moves, (old != front).then_some(old), (!now.is_null()).then_some(now))
    });
    for (w, to) in moves {
        put(w, to, SWP_ASYNCWINDOWPOS);
    }
    if let Some(w) = unframe {
        border(w, DEFAULT_BORDER);
    }
    if let Some(w) = frame_now {
        border(w, pal().accent);
    }
    if added {
        save();
        let bar = BAR.load(Relaxed) as HWND; // not there yet on the very first look
        if !bar.is_null() {
            SetTimer(bar, SETTLE_TIMER, 500, None);
        }
    }
}

/// Sends again, once, the tiles that are not where they were sent.
pub(crate) unsafe fn settle() {
    let sent: Vec<(HWND, Rect)> = STATE.with_borrow(|s| s.order.iter().filter_map(|o| Some((o.w, o.sent?))).collect());
    for (w, to) in sent {
        if tileable(w) && IsZoomed(w) == 0 && visible(w) != to {
            put(w, to, SWP_ASYNCWINDOWPOS);
        }
    }
}

/// Forgets where the windows were sent, so that all are put in place again.
unsafe fn relay() {
    STATE.with_borrow_mut(|s| s.order.iter_mut().for_each(|o| o.sent = None));
    sync(&open_windows());
}

unsafe fn give_all_back() {
    let order = STATE.with_borrow_mut(|s| {
        s.floating.clear();
        s.framed = null_mut();
        std::mem::take(&mut s.order)
    });
    order.iter().for_each(|o| give_back(o.w, o.pid, o.before));
}

/// Turns tiling off and returns every window it moved to where it was.
pub(crate) unsafe fn stop() {
    if ON.swap(false, Relaxed) {
        give_all_back();
        save();
    }
}

/// The bar is closing: the windows go back, the tiler stays switched on for the next start.
pub(crate) unsafe fn close() {
    if on() {
        give_all_back();
        save();
    }
}

/// Is this window one of the tiles? Its drags are handled by `dropped` instead of the edge snap.
pub(crate) fn owns(w: HWND) -> bool {
    on() && STATE.with_borrow(|s| s.order.iter().any(|o| o.w == w))
}

/// Changes a setting, keeps it and lays everything out again.
unsafe fn adjust(f: impl FnOnce(&mut State)) {
    STATE.with_borrow_mut(f);
    save();
    relay();
}

pub(crate) unsafe fn command(c: usize) {
    let Some(&c) = COMMANDS.get(c) else { return };
    if !on() {
        if matches!(c, Command::Toggle) {
            ON.store(true, Relaxed);
            save();
            relay();
        }
        return;
    }
    match c {
        Command::Toggle => stop(),
        Command::Layout => adjust(|s| s.mode = if s.mode == Mode::Dwindle { Mode::Master } else { Mode::Dwindle }),
        Command::Float => toggle_float(),
        Command::FocusLeft => go(Dir::Left, false),
        Command::FocusRight => go(Dir::Right, false),
        Command::FocusUp => go(Dir::Up, false),
        Command::FocusDown => go(Dir::Down, false),
        Command::MoveLeft => go(Dir::Left, true),
        Command::MoveRight => go(Dir::Right, true),
        Command::MoveUp => go(Dir::Up, true),
        Command::MoveDown => go(Dir::Down, true),
        Command::GapMore => adjust(|s| s.gap = (s.gap + 4).min(64)),
        Command::GapLess => adjust(|s| s.gap = (s.gap - 4).max(0)),
        Command::Promote => promote(),
        Command::Wider => adjust(|s| s.ratio = (s.ratio + 5).min(80)),
        Command::Narrower => adjust(|s| s.ratio = (s.ratio - 5).max(20)),
    }
}
