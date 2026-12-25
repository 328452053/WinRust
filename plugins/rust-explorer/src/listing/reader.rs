//! rust-explorer: reading folders away from the UI thread. A folder of 20,000 files takes 0.1 to 0.8 s, and a disk that has
//! to spin up takes seconds: the window must not freeze for it.
// shortcut: tabs, the start folder and reloads (F5, after an action) still read on the UI thread, their callers act on the
// new rows at once; move them here when a big folder in a tab is felt

use super::{folder_path, locked};
use super::load::{load_rows, show_folder};
use super::poll::{ScanGuard, View, network_due, network_path, snapshot};
use super::rows::{rows_changed_from, rows_sorted, rows_sorted_complete, rows_sorted_res};
use super::select::{selected, selection_indices};
use crate::*;
use std::cell::Cell;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::time::{Instant, SystemTime};

/// How long the UI thread waits for a folder: most are read by then and open in one step.
const WAIT: std::time::Duration = std::time::Duration::from_millis(60);

/// What the reader sends back in `WM_ROWS`.
pub(crate) enum Answer { Opened(Opened), Changed(Changed), Recent(finding::Recent) }

/// The rows of a folder the user goes to; None = unreadable. `tab`: the closed tab that comes back with them.
pub(crate) struct Opened { request: u32, trail: bool, tab: Option<Closed>, dir: PathBuf, seen: Option<std::time::SystemTime>, sort: (usize, bool), rows: Option<Vec<Row>>, err: Option<i32> }

/// A fresh snapshot of the folder on screen.
pub(crate) struct Changed { view: View, now: Option<SystemTime>, rows: Vec<Row>, network: bool }

/// Hands `v` to the waiting `rx`, or to `late` when nobody waits any more. A channel without room: a value is never left in it.
fn hand_over<T>(tx: SyncSender<T>, v: T, late: impl FnOnce(T)) {
    if let Err(e) = tx.send(v) { late(e.0); }
}

/// The value if it comes within `wait`; after that `hand_over` calls its `late`. Err: the worker ended without one.
fn soon<T>(rx: Receiver<T>, wait: std::time::Duration) -> Result<Option<T>, ()> {
    match rx.recv_timeout(wait) {
        Ok(v) => Ok(Some(v)),
        Err(RecvTimeoutError::Timeout) => Ok(None),
        Err(RecvTimeoutError::Disconnected) => Err(()),
    }
}

/// Goes to `dir` as the user browses. A plain folder is read on a worker; one that takes long leaves the old folder on screen,
/// usable, until its rows are there. Going elsewhere meanwhile drops it.
pub(crate) fn go(h: HWND, dir: PathBuf) {
    let dir = folder_path::normalize(dir);
    if desk() || dir == cur_dir() || this_pc(&dir) || unc_server(&dir).is_some() || sh::is_portable(&dir) { return load(h, dir); }
    if read(h, NAV.load(Relaxed), None, dir.clone()).is_err() { load(h, dir); } // no thread to be had
}

/// Brings a closed tab back once its folder is read, in the same way.
pub(crate) fn reopen(h: HWND, closed: Closed) {
    let dir = folder_path::normalize(closed.tab.dir.clone());
    if this_pc(&dir) || sh::is_portable(&dir) { // read on the UI thread only
        let (request, sort) = (wm::NETWORK_NAV.bump(), folders::for_dir(&dir).0);
        let (rows, err) = match rows_sorted_res(&dir, sort) { Ok(r) => (Some(r), None), Err(e) => (None, e) };
        return opened(h, Opened { request, trail: false, tab: Some(closed), dir, seen: None, sort, rows, err });
    }
    let _ = read(h, false, Some(closed), dir);
}

/// Reads `dir` on a worker for `opened`, now or as WM_ROWS. Err: no worker.
fn read(h: HWND, trail: bool, tab: Option<Closed>, dir: PathBuf) -> Result<(), ()> {
    let (request, hw) = (wm::NETWORK_NAV.bump(), h as isize);
    let (tx, rx) = sync_channel(0);
    let started = std::thread::Builder::new().spawn(move || {
        let (seen, sort) = (changed_at(&dir), folders::for_dir(&dir).0); // the time before the rows: a change in between is not missed
        let (rows, err) = match rows_sorted_res(&dir, sort) { Ok(r) => (Some(r), None), Err(e) => (None, e) };
        hand_over(tx, Opened { request, trail, tab, dir, seen, sort, rows, err }, |o| _ = wm::ROWS.post(hw, Answer::Opened(o)));
    });
    if let Some(o) = started.map_err(|_| ()).and_then(|_| soon(rx, WAIT))? { opened(h, o); }
    Ok(())
}

pub(crate) fn answered(h: HWND, a: Answer) {
    match a { Answer::Opened(o) => opened(h, o), Answer::Changed(c) => unsafe { changed(h, c) }, Answer::Recent(r) => finding::recent_answered(h, r) }
}

fn opened(h: HWND, o: Opened) {
    let live = wm::NETWORK_NAV.is_live(o.request);
    if let Some(closed) = o.tab {
        match o.rows {
            Some(rows) if live => navigate::tab_put_back(closed, || show_folder(h, o.dir, o.seen, rows, o.sort)),
            Some(_) => tab_insert(h, closed.at, o.dir, false), // the user went on meanwhile: the tab comes back behind
            None if live => tab_reopen(h), // gone: the tab closed before it
            None => {}
        }
        return;
    }
    if !live { return; }
    let Some(rows) = o.rows else { // unreadable: the view stays as it is
        if locked::is_locked(o.err) {
            locked::ask(h, o.dir, o.request);
        } else if o.trail {
            ST.with_borrow_mut(|st| st.hist.skip(&o.dir, &st.dir));
        }
        return;
    };
    let was = NAV.swap(o.trail, Relaxed);
    show_folder(h, o.dir.clone(), o.seen, rows, o.sort);
    NAV.store(was, Relaxed);
    if o.trail { navigate::restore_scroll(&o.dir); } // back / forward: where the folder was left
}

thread_local! { static LAST_NETWORK_SCAN: Cell<Option<Instant>> = const { Cell::new(None) }; }

/// Poll the active folder without keeping an open handle. A slow share has one worker of its own.
pub(crate) unsafe fn refresh_if_changed(h: HWND) { unsafe {
    static LOCAL_BUSY: AtomicBool = AtomicBool::new(false);
    static NETWORK_BUSY: AtomicBool = AtomicBool::new(false);
    // a running copy / move / delete already owns the disks and reloads the list when it posts WM_JOB
    if RENAMING.load(Relaxed) || jobs::busy() { return; }
    let (list, dir) = ST.with_borrow(|st| (st.list, st.dir.clone()));
    if IsIconic(h) == 0 && ui::refresh_capacity() && showing_drives() {
        InvalidateRect(list, ptr::null(), 0); // This PC draws free space from the drive table: no reload, the selection stays
        details::refresh();
    }
    if ui::searching() || this_pc(&dir) || sh::is_portable(&dir) || unc_server(&dir).is_some() { return; }
    let Some(network) = network_path(&dir, ui::known_local_drive) else { return; };
    let now = Instant::now();
    if network && !network_due(LAST_NETWORK_SCAN.get(), now) { return; }
    if !network && in_zip() { return; }
    let Some(guard) = ScanGuard::claim(if network { &NETWORK_BUSY } else { &LOCAL_BUSY }) else { return; };
    if network {
        LAST_NETWORK_SCAN.set(Some(now));
    } else if folder_dates::tick(&dir) {
        ABSORB_POLLS.set(0);
        SEEN_CHANGE.set(None);
    }
    let view = View { era: wm::LISTING.current(), dir, sort: sorted_by() };
    let (hw, seen) = (h as isize, SEEN_CHANGE.get());
    let _ = std::thread::Builder::new().spawn(move || {
        let _guard = guard;
        let read = || if network { rows_sorted_complete(&view.dir, view.sort) } else { rows_sorted(&view.dir, view.sort) };
        if wm::LISTING.is_live(view.era)
            && let Some((now, rows)) = snapshot(network, seen, || changed_at(&view.dir), read)
            && wm::LISTING.is_live(view.era)
        {
            let _ = wm::ROWS.post(hw, Answer::Changed(Changed { view, now, rows, network }));
        }
    });
}}

/// The folder still holds exactly the names on screen (folded groups included): nothing but our own rename happened.
fn same_names(fresh: &[Row]) -> bool {
    let names: std::collections::HashSet<&str> = fresh.iter().map(|r| r.name.as_str()).collect();
    ST.with_borrow(|st| {
        let mut shown = st.rows.iter().filter(|r| !r.hdr).chain(st.hidden.iter().flatten());
        let mut n = 0;
        shown.all(|r| { n += 1; names.contains(r.name.as_str()) }) && n == names.len()
    })
}

fn sorted_by() -> (usize, bool) { (SORT_COL.load(Relaxed), SORT_ASC.load(Relaxed)) }

unsafe fn changed(h: HWND, mut c: Changed) { unsafe {
    // the window went on while the folder was read: the next tick looks again
    let current = ST.with_borrow(|st| c.view.matches(wm::LISTING.current(), &st.dir, sorted_by()));
    if !current || RENAMING.load(Relaxed) || jobs::busy() || ui::searching() { return; }
    if !c.network && c.now == SEEN_CHANGE.get() { return; }
    if !c.network && ABSORB_POLLS.get() > 0 && same_names(&c.rows) { // our own rename's folder time landing late: take it, do not reload
        ABSORB_POLLS.set(ABSORB_POLLS.get() - 1);
        SEEN_CHANGE.set(c.now);
        return;
    }
    // not under a drag, an open menu or a name box: the next tick
    let list = ST.with_borrow(|st| st.list);
    let busy = !windows_sys::Win32::UI::Input::KeyboardAndMouse::GetCapture().is_null()
        || IsWindowVisible(FindWindowW(w("#32768").as_ptr(), ptr::null())) != 0
        || put(list, LVM_GETEDITCONTROL, 0, 0) != 0;
    if busy { return; }
    fill_known_sizes(&c.view.dir, &mut c.rows); // folder sizes that arrived since
    // A folder's write time can move without changing any visible row (hidden/temp files, metadata noise);
    // skipping reload avoids wiping thumbnails and restarting folder-size walks every 1.5 s.
    if !rows_changed_from(&c.view.dir, &c.rows) {
        if !c.network { SEEN_CHANGE.set(c.now); }
        return;
    }
    // Only enumerate selected items when we actually need to replace the rows.
    let paths = selected().2;
    let focused = ST.with_borrow(|st| {
        let i = put(st.list, LVM_GETNEXTITEM, usize::MAX, LVNI_FOCUSED as isize);
        usize::try_from(i).ok().and_then(|i| st.rows.get(i)).filter(|r| !r.hdr).map(|r| r.name.clone())
    });
    let seen = if c.network { SEEN_CHANGE.get() } else { c.now };
    load_rows(h, c.view.dir, seen, c.rows, c.network);
    let (list, again) = ST.with_borrow(|st| (st.list, selection_indices(&st.dir, &st.rows, &paths)));
    for i in again {
        let mut item: LVITEMW = std::mem::zeroed();
        (item.stateMask, item.state) = (LVIS_SELECTED, LVIS_SELECTED);
        put(list, LVM_SETITEMSTATE, i, &item as *const _ as isize);
    }
    // the arrow keys and Shift+click go on from where they were, not from the top
    let at = focused.and_then(|name| ST.with_borrow(|st| st.rows.iter().position(|r| !r.hdr && r.name == name)));
    if let Some(i) = at {
        let mut item: LVITEMW = std::mem::zeroed();
        (item.stateMask, item.state) = (LVIS_FOCUSED, LVIS_FOCUSED);
        put(list, LVM_SETITEMSTATE, i, &item as *const _ as isize);
        put(list, LVM_SETSELECTIONMARK, 0, i as isize);
    }
}}

#[cfg(test)]
#[test]
fn an_answer_reaches_the_waiting_window_or_is_posted_late_never_both_or_none() {
    use std::{sync::mpsc::channel, thread, time::Duration};
    let run = |takes: u64, waits: u64| {
        let ((tx, rx), (post, posted)) = (sync_channel(0), channel());
        let t = thread::spawn(move || {
            thread::sleep(Duration::from_millis(takes));
            hand_over(tx, 7, |v| post.send(v).unwrap());
        });
        let got = soon(rx, Duration::from_millis(waits)).unwrap();
        t.join().unwrap();
        (got, posted.try_recv().ok())
    };
    assert_eq!(run(0, 5000), (Some(7), None));
    assert_eq!(run(200, 1), (None, Some(7)));
    let (tx, rx) = sync_channel::<i32>(0);
    drop(tx);
    assert!(soon(rx, Duration::from_millis(1)).is_err());
}
