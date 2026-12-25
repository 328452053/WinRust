//! topbar: widgets: the network speed, read away from the bar's thread.
use super::{busy, cpu_times, mem_load, rate};
use std::sync::Mutex;

pub(super) type Octets = (std::time::Instant, u64, u64); // when, bytes in, bytes out
pub(super) type Rates = Option<(Octets, Option<(u64, u64)>)>; // a reader's last octets and the rates (in, out) it showed with them

/// The last octets. Windows takes 20 to 35 ms to list the adapters: a worker does it, and this asks it for the next ones.
pub(super) fn net_octets() -> Option<Octets> {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static LAST: Mutex<Option<Octets>> = Mutex::new(None);
    crate::shared::spawn_one(&BUSY, || {
        let (rx, tx) = read_octets();
        *LAST.lock().unwrap() = Some((std::time::Instant::now(), rx, tx));
    });
    *LAST.lock().unwrap()
}

/// Bytes a second since the reader's last look; None until there were two. No newer octets yet: the same rates again.
pub(super) fn rates(last: &mut Rates, now: Option<Octets>) -> Option<(u64, u64)> {
    let (t, rx, tx) = now?;
    match *last {
        Some(((t0, r0, x0), _)) if t > t0 => {
            let per_s = |b: u64, a: u64| (b.saturating_sub(a) as f64 / (t - t0).as_secs_f64()) as u64;
            *last = Some(((t, rx, tx), Some((per_s(rx, r0), per_s(tx, x0)))));
        }
        None => *last = Some(((t, rx, tx), None)),
        _ => {}
    }
    last.and_then(|l| l.1)
}

/// Bytes received and sent by the physical adapters that are up (virtual ones would count the same traffic twice).
fn read_octets() -> (u64, u64) {
    use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
    let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    let (mut rx, mut tx) = (0u64, 0u64);
    unsafe {
        if GetIfTable2(&mut t) != 0 || t.is_null() {
            return (0, 0);
        }
        let rows = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
        for r in rows.iter().filter(|r| r.OperStatus == 1 && r.InterfaceAndOperStatusFlags._bitfield & 1 != 0) {
            rx += r.InOctets;
            tx += r.OutOctets;
        }
        FreeMibTable(t as _);
    }
    (rx, tx)
}

#[test]
fn rates_need_two_readings_and_stay_until_the_next() {
    let t = std::time::Instant::now();
    let at = |s, rx, tx| Some((t + std::time::Duration::from_secs(s), rx, tx));
    let mut last = None;
    assert_eq!(rates(&mut last, None), None); // the worker has not answered yet
    assert_eq!(rates(&mut last, at(0, 1000, 500)), None);
    assert_eq!(rates(&mut last, at(2, 5000, 700)), Some((2000, 100)));
    assert_eq!(rates(&mut last, at(2, 5000, 700)), Some((2000, 100))); // the same octets: not a sudden zero
    assert_eq!(rates(&mut last, at(3, 0, 700)), Some((0, 0))); // an adapter went away
}

/// The island's line, "CPU 12%  RAM 40%  ↓2K ↑15K", read at most once a second. It keeps its own last readings: the
/// bar's pills keep theirs, and two readers of one pair would each measure only part of the interval.
pub(crate) fn island_stats() -> String {
    type Last = (std::time::Instant, (u64, u64), String);
    static NET: Mutex<Rates> = Mutex::new(None);
    static LAST: Mutex<Option<Last>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap();
    let now = std::time::Instant::now();
    if let Some(l) = last.as_ref().filter(|l| now.duration_since(l.0).as_millis() < 1000) {
        return l.2.clone();
    }
    let (cpu, net, mem) = (cpu_times(), rates(&mut NET.lock().unwrap(), net_octets()), mem_load());
    // a rate needs two readings
    let load = last.as_ref().map_or("–".into(), |l| format!("{}%", busy(l.1, cpu)));
    let (down, up) = net.map_or(("–".into(), "–".into()), |(d, u)| (rate(d), rate(u)));
    let text = format!("CPU {load}   RAM {mem}%   ↓{down} ↑{up}");
    *last = Some((now, cpu, text.clone()));
    text
}
