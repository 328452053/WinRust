//! The notifications under the calendar (#126): Windows keeps them, UserNotificationListener reads and dismisses them.
//! The calls wait, so they run in a thread; the flyout paints the last answer.
use std::collections::{HashSet, VecDeque};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed},
};
use windows::UI::Notifications::{KnownNotificationBindings, Management::UserNotificationListener, Management::UserNotificationListenerAccessStatus, NotificationKinds, UserNotification};

#[derive(Clone, PartialEq)]
pub struct Note {
    pub id: u32,
    pub aumid: String,
    pub app: String,
    pub text: String,
}

/// How many the panel shows.
pub const ROWS: usize = 3;

/// None: not read yet or Windows does not let us.
pub static LIST: Mutex<Option<Vec<Note>>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);

/// One line out of a toast's text elements.
fn one_line(parts: &[String]) -> String {
    parts.iter().flat_map(|p| p.split_whitespace()).collect::<Vec<_>>().join(" ")
}

fn note(n: &UserNotification) -> windows::core::Result<Note> {
    let texts = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?.GetTextElements()?;
    let parts: Vec<String> = texts.into_iter().filter_map(|t| t.Text().ok().map(|s| s.to_string())).collect();
    let app = n.AppInfo().and_then(|a| a.DisplayInfo()).and_then(|d| d.DisplayName()).map(|s| s.to_string()).unwrap_or_default();
    let aumid = n.AppInfo().and_then(|a| a.AppUserModelId()).map(|s| s.to_string()).unwrap_or_default();
    Ok(Note { id: n.Id()?, aumid, app, text: one_line(&parts) })
}

fn read() -> windows::core::Result<Option<Vec<Note>>> {
    let l = UserNotificationListener::Current()?;
    if l.GetAccessStatus()? != UserNotificationListenerAccessStatus::Allowed {
        return Ok(None);
    }
    let all = l.GetNotificationsAsync(NotificationKinds::Toast)?.join()?;
    let mut v: Vec<Note> = all.into_iter().filter_map(|n| note(&n).ok()).collect();
    v.reverse(); // newest first
    Ok(Some(v))
}

/// Runs `f` on the listener (if given), then reads the list again. One thread at a time.
fn run(f: Option<Box<dyn FnOnce(&UserNotificationListener) + Send>>) {
    if BUSY.swap(true, Relaxed) && f.is_none() {
        return;
    }
    let started = crate::shared::spawn(move || {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        if let (Some(f), Ok(l)) = (f, UserNotificationListener::Current()) {
            f(&l);
        }
        *LIST.lock().unwrap() = read().ok().flatten();
        BUSY.store(false, Relaxed);
    });
    if !started {
        BUSY.store(false, Relaxed);
    }
}

pub fn refresh() {
    IDLE.store(0, Relaxed); // the calendar is open or was just used: look again at once (#2027)
    NEXT.store(0, Relaxed);
    run(None);
}

const MAX_SEEN: usize = 1024;

#[derive(Default)]
struct Seen {
    live: HashSet<u32>,
    recent: VecDeque<u32>,
    recent_set: HashSet<u32>,
}

impl Seen {
    fn remember_recent(&mut self, id: u32) {
        if self.live.contains(&id) || !self.recent_set.insert(id) {
            return;
        }
        self.recent.push_back(id);
        while self.recent.len() > MAX_SEEN {
            if let Some(old) = self.recent.pop_front() {
                self.recent_set.remove(&old);
            }
        }
    }

    fn take_recent(&mut self, id: u32) {
        if self.recent_set.remove(&id) {
            self.recent.retain(|&x| x != id);
        }
    }
}

/// Notifications that came since the last look, for the bar's pop-up.
pub static FRESH: Mutex<Vec<Note>> = Mutex::new(Vec::new());
static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

fn record_seen(seen: &mut Option<Seen>, ids: &[u32]) {
    if let Some(s) = seen.as_mut() {
        for &id in ids {
            s.remember_recent(id);
        }
    }
}

/// What is new in `now`; the first look only remembers.
/// Live IDs stay tracked in full, and vanished IDs stay remembered up to `MAX_SEEN`
/// (in last-seen order) so transient gaps or disappear/reappear cycles do not re-toast.
fn fresh(seen: &mut Option<Seen>, now: &[Note]) -> Vec<Note> {
    let new_live: HashSet<u32> = now.iter().map(|n| n.id).collect();
    match seen.as_mut() {
        None => {
            *seen = Some(Seen { live: new_live, ..Seen::default() });
            Vec::new()
        }
        Some(s) => {
            let new: Vec<Note> = now.iter().filter(|n| !s.live.contains(&n.id) && !s.recent_set.contains(&n.id)).cloned().collect();
            for n in now {
                s.take_recent(n.id);
            }
            let old_live = std::mem::replace(&mut s.live, new_live);
            for id in old_live {
                if !s.live.contains(&id) {
                    s.remember_recent(id);
                }
            }
            new
        }
    }
}

/// Whether a pop-up may show now: not over a game, a presentation, in quiet hours or under "Do not disturb".
pub fn welcome() -> bool {
    let mut quns = 0;
    !crate::quiet::on() && unsafe { windows_sys::Win32::UI::Shell::SHQueryUserNotificationState(&mut quns) < 0 || quns == 5 } // QUNS_ACCEPTS_NOTIFICATIONS
}

/// How long to wait before reading the toast list again while nothing changes (#2027): four seconds for the first
/// idle reads, then doubling up to half a minute. Every read makes Windows write the whole history to the
/// WpnUserService database, so a bar asking every four seconds all day keeps that service busy for nothing. Anything
/// new, or opening the calendar, starts again at four seconds.
pub(crate) const IDLE_CAP_MS: u64 = 30_000;

pub(crate) const fn idle_gap(unchanged: u32) -> u64 {
    let step = if unchanged > 4 { 4 } else { unchanged };
    let gap = 4_000u64 << step;
    if gap > IDLE_CAP_MS {
        IDLE_CAP_MS
    } else {
        gap
    }
}

/// Reads that found nothing new in a row, and when the next one is due (#2027).
static IDLE: AtomicU32 = AtomicU32::new(0);
static NEXT: AtomicU64 = AtomicU64::new(0);

/// Looks for new notifications and, with `pop`, tells the bar; nothing pops up over a game, a presentation, in quiet hours
/// or with "Do not disturb" on: the list has it all the same.
// shortcut: asked every 4 s; Windows gives its own event only to packaged apps
pub fn poll(pop: bool) {
    if unsafe { crate::anim::now_ms() } < NEXT.load(Relaxed) {
        return; // the list has not changed: leave the notification service alone (#2027)
    }
    crate::shared::spawn_one(&BUSY, move || {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        if let Ok(Some(v)) = read() {
            let new = fresh(&mut SEEN.lock().unwrap(), &v); // also without `pop`: what came meanwhile is no news later
            *LIST.lock().unwrap() = Some(v);
            let idle = if new.is_empty() { IDLE.load(Relaxed).saturating_add(1) } else { 0 };
            IDLE.store(idle, Relaxed);
            NEXT.store(unsafe { crate::anim::now_ms() } + idle_gap(idle), Relaxed);
            if pop && !new.is_empty() && welcome() {
                FRESH.lock().unwrap().extend(new.into_iter().take(ROWS));
                unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(super::BAR.load(Relaxed) as _, super::TOAST, 0, 0) };
            }
        }
    });
}

// UserNotificationListener exposes the source app ID, not a toast activation callback.
// Only a confirmed match to an existing taskbar window may take focus.
fn same_app(source: &str, window: &str) -> bool {
    !source.is_empty() && source.eq_ignore_ascii_case(window)
}

pub fn activate(id: u32) -> bool {
    let source = LIST.lock().unwrap().iter().flatten().find(|n| n.id == id).map(|n| n.aumid.clone());
    let Some(source) = source.filter(|s| !s.is_empty()) else { return false };
    let wins: Vec<_> = crate::BTNS.with_borrow(|b| b.iter().flat_map(|b| b.wins.iter().copied()).collect());
    for w in wins {
        unsafe {
            if windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(w) != 0
                && same_app(&source, &crate::buttons::win_meta(w).0) {
                winrust_common::fg::force_restore(w);
                return windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() == w;
            }
        }
    }
    false
}

#[test]
fn only_an_exact_nonempty_app_id_can_route_a_toast() {
    assert!(same_app("Mail!App", "mail!app"));
    assert!(!same_app("", ""));
    assert!(!same_app("Mail", "Mail!App"));
}

pub fn dismiss(id: u32) {
    if let Some(v) = LIST.lock().unwrap().as_mut() {
        v.retain(|n| n.id != id); // the row goes at once; the read after corrects it
    }
    record_seen(&mut SEEN.lock().unwrap(), &[id]);
    run(Some(Box::new(move |l| _ = l.RemoveNotification(id))));
}

pub fn clear() {
    let ids: Vec<u32> = LIST.lock().unwrap().as_mut().map(|v| v.drain(..).map(|n| n.id).collect()).unwrap_or_default();
    record_seen(&mut SEEN.lock().unwrap(), &ids);
    run(Some(Box::new(move |l| {
        let _ = l.ClearNotifications(); // fails for an unpackaged app like this one: they came back on the next look (#315)
        for id in ids {
            let _ = l.RemoveNotification(id);
        }
    })));
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_what_came_since_the_last_look_is_fresh() {
        let n = |id| super::Note { id, aumid: String::new(), app: String::new(), text: String::new() };
        let ids = |v: Vec<super::Note>| v.iter().map(|n| n.id).collect::<Vec<_>>();
        let mut seen = None;
        assert!(super::fresh(&mut seen, &[n(1), n(2)]).is_empty()); // the bar just started
        assert_eq!(ids(super::fresh(&mut seen, &[n(3), n(2)])), [3]);
        assert!(super::fresh(&mut seen, &[n(2)]).is_empty());
    }

    #[test]
    fn transient_empty_poll_and_reappearance_do_not_retoast() {
        let n = |id| super::Note { id, aumid: String::new(), app: String::new(), text: String::new() };
        let ids = |v: Vec<super::Note>| v.iter().map(|n| n.id).collect::<Vec<_>>();
        let mut seen = None;
        assert!(super::fresh(&mut seen, &[n(1), n(2)]).is_empty());
        assert!(super::fresh(&mut seen, &[]).is_empty());
        assert!(super::fresh(&mut seen, &[n(1), n(2)]).is_empty());
        assert!(super::fresh(&mut seen, &[n(2)]).is_empty());
        assert_eq!(ids(super::fresh(&mut seen, &[n(1), n(3)])), [3]);
    }

    #[test]
    fn dismiss_and_clear_record_ids_only_after_initial_poll() {
        let n = |id| super::Note { id, aumid: String::new(), app: String::new(), text: String::new() };
        let mut seen = None;
        super::record_seen(&mut seen, &[10]);
        assert!(seen.is_none());
        assert!(super::fresh(&mut seen, &[n(1)]).is_empty());
        super::record_seen(&mut seen, &[10, 11]);
        assert!(super::fresh(&mut seen, &[n(1), n(10), n(11)]).is_empty());
    }

    #[test]
    fn seen_history_is_bounded_and_preserves_live_ids() {
        let n = |id| super::Note { id, aumid: String::new(), app: String::new(), text: String::new() };
        let mut seen = None;
        assert!(super::fresh(&mut seen, &[n(1)]).is_empty());
        // Long-lived id 1 stays live across > MAX_SEEN vanished notifications and a 1-poll gap.
        for id in 2..=super::MAX_SEEN as u32 + 50 {
            let _ = super::fresh(&mut seen, &[n(1), n(id)]);
        }
        let _ = super::fresh(&mut seen, &[n(9999)]);
        assert!(super::fresh(&mut seen, &[n(1)]).is_empty());
        // Dismissing at capacity never evicts a live id.
        super::record_seen(&mut seen, &[5000]);
        assert!(super::fresh(&mut seen, &[n(1), n(5000)]).is_empty());
        // Vanished history stays strictly bounded and coherent.
        let state = seen.as_ref().unwrap();
        assert!(state.recent.len() <= super::MAX_SEEN);
        assert_eq!(state.recent.len(), state.recent_set.len());
        assert!(state.recent.iter().all(|id| state.recent_set.contains(id) && !state.live.contains(id)));
        // More than MAX_SEEN simultaneous live IDs never evict each other or re-toast.
        let big: Vec<_> = (20_000..20_000 + super::MAX_SEEN as u32 + 20).map(n).collect();
        let _ = super::fresh(&mut seen, &big);
        assert!(super::fresh(&mut seen, &big).is_empty());
    }

    #[test]
    fn toast_lines_become_one() {
        assert_eq!(super::one_line(&["Title".into(), "two\r\n lines".into(), String::new()]), "Title two lines");
    }

    #[test]
    fn an_idle_notification_list_is_read_less_and_less_often() {
        // #2027: every read makes Windows write the whole toast history, so a list that never changes must not be
        // asked for every four seconds all day. The first idle read still costs four seconds, then it doubles ...
        assert_eq!(super::idle_gap(0), 4_000);
        assert_eq!(super::idle_gap(1), 8_000);
        assert_eq!(super::idle_gap(2), 16_000);
        // ...and stops growing, so a toast that turns up later is still picked up within half a minute.
        assert_eq!(super::idle_gap(3), 30_000);
        assert_eq!(super::idle_gap(4), 30_000);
        assert_eq!(super::idle_gap(500), 30_000);
        let mut gaps: Vec<u64> = (0..8).map(super::idle_gap).collect();
        let before = gaps.clone();
        gaps.sort_unstable();
        assert_eq!(gaps, before, "the wait only ever grows");
    }
}
