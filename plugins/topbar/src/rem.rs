//! Reminders of the calendar flyout: added for a day with "HH:MM text", kept in `%APPDATA%\topbar-reminders.txt`
//! (one `yyyy-mm-dd hh:mm|text` per line), shown in a message box when they fall due.
//! One that fell due hours ago, while the PC was off or asleep, was missed: it stays in the calendar until it is deleted.

use std::sync::{LazyLock, Mutex};

type When = (i32, i32, i32, i32, i32); // y, m, d, hh, mm

/// How many minutes late a reminder is still shown as one that is due now.
const GRACE: i32 = 4 * 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Rem {
    pub at: When,
    pub text: String,
}

static LIST: LazyLock<Mutex<Vec<Rem>>> = LazyLock::new(|| Mutex::new(load()));

fn file() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("topbar-reminders.txt")
}

fn load() -> Vec<Rem> {
    let mut v: Vec<Rem> = std::fs::read_to_string(file()).unwrap_or_default().lines().filter_map(line).collect();
    v.sort_by_key(|r| r.at);
    v
}

fn line(l: &str) -> Option<Rem> {
    let (when, text) = l.split_once('|')?;
    let (date, time) = when.split_once(' ')?;
    let mut d = date.split('-').map(|x| x.parse::<i32>());
    let mut t = time.split(':').map(|x| x.parse::<i32>());
    let at = (d.next()?.ok()?, d.next()?.ok()?, d.next()?.ok()?, t.next()?.ok()?, t.next()?.ok()?);
    Some(Rem { at, text: text.to_string() })
}

fn save(v: &[Rem]) {
    let s: String = v.iter().map(|r| format!("{:04}-{:02}-{:02} {:02}:{:02}|{}\n", r.at.0, r.at.1, r.at.2, r.at.3, r.at.4, r.text)).collect();
    let _ = std::fs::write(file(), s);
}

fn clock(first: &str) -> Option<(i32, i32)> {
    first.split_once(':').and_then(|(h, m)| Some((h.parse::<i32>().ok()?, m.parse::<i32>().ok()?))).filter(|&(h, m)| (0..24).contains(&h) && (0..60).contains(&m))
}

/// Only replace a prefix the reminder parser would read as a time.
pub(crate) fn without_time(draft: &str) -> &str {
    let s = draft.trim_start();
    let (first, rest) = s.split_once(' ').unwrap_or((s, ""));
    if clock(first).is_some() { rest.trim_start() } else { draft }
}

/// "15:30 call mum" → 15:30 on `day`; without a time: 09:00, or an hour from now when the day is today.
pub fn parse(input: &str, day: (i32, i32, i32), now: (i32, i32, i32, i32, i32)) -> Option<Rem> {
    let s: String = input.chars().map(|c| if c == '|' || c.is_control() { ' ' } else { c }).collect();
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let (first, rest) = s.split_once(' ').unwrap_or((s, ""));
    let timed = clock(first);
    let ((h, m), text) = match timed {
        Some(hm) => (hm, if rest.trim().is_empty() { "Reminder" } else { rest.trim() }),
        None => {
            let later = (now.3 * 60 + now.4 + 60).min(23 * 60 + 59);
            (if day == (now.0, now.1, now.2) { (later / 60, later % 60) } else { (9, 0) }, s)
        }
    };
    Some(Rem { at: (day.0, day.1, day.2, h, m), text: text.to_string() })
}

pub fn now() -> (i32, i32, i32, i32, i32) {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    (t.wYear as i32, t.wMonth as i32, t.wDay as i32, t.wHour as i32, t.wMinute as i32)
}

pub fn add(r: Rem) {
    let mut v = LIST.lock().unwrap();
    v.push(r);
    v.sort_by_key(|r| r.at);
    save(&v);
}

pub fn remove(r: &Rem) {
    let mut v = LIST.lock().unwrap();
    if let Some(i) = v.iter().position(|x| x == r) {
        v.remove(i);
        save(&v);
    }
}

fn day_mask(rows: &[Rem], (year, month): (i32, i32)) -> u32 {
    rows.iter().map(|r| r.at).filter(|&(y, m, d, ..)| {
        y == year && m == month && (1..=31).contains(&d)
    }).fold(0, |bits, (_, _, d, ..)| bits | (1 << d))
}

pub fn marked_days(month: (i32, i32)) -> u32 {
    day_mask(&LIST.lock().unwrap(), month)
}
/// The reminders of one day, in time order.
pub fn on_day(d: (i32, i32, i32)) -> Vec<Rem> {
    LIST.lock().unwrap().iter().filter(|r| (r.at.0, r.at.1, r.at.2) == d).cloned().collect()
}

/// Is a reminder for `at` too late at `n` to be shown as due?
pub fn missed(at: When, n: When) -> bool {
    let minutes = |w: When| crate::lunar::days_from_civil(w.0, w.1 as u32, w.2 as u32) * 1440 + w.3 * 60 + w.4;
    at <= n && minutes(n) - minutes(at) > GRACE
}

/// Due at `n` and not too late for it.
fn is_due(at: When, n: When) -> bool {
    at <= n && !missed(at, n)
}

/// The missed ones nobody was told about: they fell due after `told`, the last look before `n`.
fn missed_since(rows: &[Rem], told: When, n: When) -> Vec<String> {
    rows.iter().filter(|r| r.at > told && missed(r.at, n)).map(|r| format!("{:04}-{:02}-{:02} {:02}:{:02}  {}", r.at.0, r.at.1, r.at.2, r.at.3, r.at.4, r.text)).collect()
}

/// Says by the clock, for a few seconds and without taking the keyboard, which reminders were missed: after the start of the
/// bar and after a long sleep.
fn tell_missed(n: When) {
    use std::sync::atomic::Ordering::Relaxed;
    thread_local! { static TOLD: std::cell::Cell<When> = const { std::cell::Cell::new((0, 0, 0, 0, 0)) }; }
    let mut lines = missed_since(&LIST.lock().unwrap(), TOLD.get(), n);
    if !lines.is_empty() {
        // not while nobody would see it: the bar is starting, a panel is open, the screen is locked or a program fills it
        let mut quns = 0;
        let away = unsafe { windows_sys::Win32::UI::Shell::SHQueryUserNotificationState(&mut quns) } >= 0 && matches!(quns, 1..=4); // QUNS_NOT_PRESENT..=QUNS_PRESENTATION_MODE
        if away || crate::BAR.load(Relaxed) == 0 || crate::FULLSCREEN.load(Relaxed) || crate::fly::any_open() {
            return; // asked again the next second
        }
    }
    TOLD.set(n);
    if lines.is_empty() {
        return;
    }
    let more = lines.len().saturating_sub(5);
    if more > 0 {
        lines.drain(..more); // the latest ones
        lines.push(format!("+{more}"));
    }
    let title = t!("Пропущенные напоминания", "Missed reminders", ja: "見逃したリマインダー", pt: "Lembretes perdidos", zh: "错过的提醒", es: "Recordatorios perdidos", de: "Verpasste Erinnerungen", fr: "Rappels manqués", tr: "Kaçırılan anımsatıcılar", tw: "錯過的提醒", ko: "놓친 알림", uk: "Пропущені нагадування");
    crate::notif::FRESH.lock().unwrap().push(crate::notif::Note { id: 0, aumid: String::new(), app: title.into(), text: lines.join("\n") });
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(crate::BAR.load(Relaxed) as _, crate::TOAST, 0, 0) };
}

/// Called every second: the ones that fell due are shown (one box for all) and dropped; the missed ones stay.
pub fn check() {
    let n = now();
    tell_missed(n);
    let due: Vec<Rem> = {
        let mut v = LIST.lock().unwrap();
        if !v.iter().any(|r| is_due(r.at, n)) {
            return;
        }
        let (due, keep): (Vec<_>, Vec<_>) = v.drain(..).partition(|r| is_due(r.at, n));
        *v = keep;
        save(&v);
        due
    };
    for r in &due {
        crate::island::remind(&r.text); // the island shows it too, without taking the keyboard
    }
    crate::shared::spawn(move || {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_SETFOREGROUND, MB_TOPMOST, MessageBoxW};
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let body: String = due.iter().map(|r| format!("{:02}:{:02}  {}", r.at.3, r.at.4, r.text)).collect::<Vec<_>>().join("\n");
        unsafe { MessageBoxW(std::ptr::null_mut(), wide(&body).as_ptr(), wide("Reminder").as_ptr(), MB_TOPMOST | MB_SETFOREGROUND | MB_ICONINFORMATION) };
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: (i32, i32, i32, i32, i32) = (2026, 12, 9, 14, 30);

    #[test]
    fn timed_untimed_and_junk() {
        assert_eq!(parse("15:30 call mum", (2026, 12, 10), NOW).unwrap().at, (2026, 12, 10, 15, 30));
        assert_eq!(parse("buy milk", (2026, 12, 10), NOW).unwrap().at, (2026, 12, 10, 9, 0)); // other day: 09:00
        assert_eq!(parse("buy milk", (2026, 12, 9), NOW).unwrap().at, (2026, 12, 9, 15, 30)); // today: in an hour
        assert_eq!(parse("25:00 x", (2026, 12, 10), NOW).unwrap().text, "25:00 x"); // not a time: all text
        assert!(parse("   ", (2026, 12, 10), NOW).is_none());
        assert_eq!(parse("9:05 a|b", (2026, 12, 10), NOW).unwrap().text, "a b");
    }

    #[test]
    fn file_line_round_trip() {
        let r = Rem { at: (2026, 1, 2, 3, 4), text: "x y".into() };
        assert_eq!(line("2026-01-02 03:04|x y"), Some(r));
    }

    #[test]
    fn hours_late_is_missed_and_a_little_late_is_due() {
        assert!(is_due((2026, 12, 9, 14, 30), NOW)); // this very minute
        assert!(is_due((2026, 12, 9, 10, 30), NOW)); // the last minute of the grace period
        assert!(missed((2026, 12, 9, 10, 29), NOW) && !is_due((2026, 12, 9, 10, 29), NOW));
        assert!(!missed((2026, 12, 9, 14, 31), NOW) && !is_due((2026, 12, 9, 14, 31), NOW)); // still to come
        assert!(is_due((2025, 12, 31, 23, 0), (2026, 1, 1, 1, 0))); // over the new year
        assert!(missed((2024, 2, 28, 23, 0), (2024, 3, 1, 1, 0))); // February 29 lies between
        assert!(is_due((2026, 2, 28, 23, 0), (2026, 3, 1, 1, 0)));
    }

    #[test]
    fn missed_reminders_are_told_once() {
        let at = |d, h, text: &str| Rem { at: (2026, 12, d, h, 0), text: text.into() };
        let rows = [at(7, 9, "a"), at(8, 9, "b"), at(9, 14, "due"), at(10, 9, "later")];
        assert_eq!(missed_since(&rows, (0, 0, 0, 0, 0), NOW), ["2026-12-07 09:00  a", "2026-12-08 09:00  b"]); // at the start
        assert_eq!(missed_since(&rows, (2026, 12, 7, 20, 0), NOW), ["2026-12-08 09:00  b"]); // asleep since the 7th
        assert!(missed_since(&rows, NOW, NOW).is_empty());
    }
}

#[test]
fn month_marks_ignore_other_months_and_combine_duplicates() {
    let at = |y, m, d| Rem { at: (y, m, d, 8, 30), text: String::new() };
    let rows = [at(2026, 1, 1), at(2026, 1, 31), at(2026, 1, 1), at(2026, 2, 9), at(2025, 1, 2)];
    assert_eq!(day_mask(&rows, (2026, 1)), 2 | (1 << 31));
    assert_eq!(day_mask(&rows, (2026, 3)), 0);
}
