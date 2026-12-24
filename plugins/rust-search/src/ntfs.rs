use crate::*;

pub(crate) fn open_volume(drive: char) -> Result<HANDLE, String> {
    let path: Vec<u16> = format!("\\\\.\\{drive}:").encode_utf16().chain([0]).collect();
    let h = unsafe {
        CreateFileW(path.as_ptr(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE, ptr::null(), OPEN_EXISTING, 0, ptr::null_mut())
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(winrust_common::tf!(
            "cannot open {drive}: (error {}). Run from an elevated (admin) shell; volume must be NTFS.",
            "cannot open {drive}: (error {}). Run from an elevated (admin) shell; volume must be NTFS.",
            tw: "無法開啟 {drive}:（錯誤 {}）。請以系統管理員身分執行，並確認磁碟區使用 NTFS。", uk: "не вдалося відкрити {drive}: (помилка {}). Запустіть з оболонки з правами адміністратора; том має бути NTFS.", es: "no se puede abrir {drive}: (error {}). Ejecuta desde una consola con privilegios elevados (administrador); el volumen debe ser NTFS.",
            unsafe { GetLastError() }
        ));
    }
    Ok(h)
}

/// Calls f(frn, parent frn, reason, name) for each USN_RECORD_V2 in an ioctl reply (first 8 bytes = next cursor).
pub(crate) fn records(b: &[u8], mut f: impl FnMut(u64, u64, u32, String)) {
    let mut off = 8;
    while off + 60 <= b.len() {
        let r = &b[off..];
        let len = u32::from_le_bytes(r[0..4].try_into().unwrap()) as usize;
        if len < 60 || len > r.len() || u16::from_le_bytes(r[4..6].try_into().unwrap()) != 2 {
            break; // only valid V2 (NTFS) records within buffer bounds
        }
        let frn = u64::from_le_bytes(r[8..16].try_into().unwrap());
        let parent = u64::from_le_bytes(r[16..24].try_into().unwrap());
        let reason = u32::from_le_bytes(r[40..44].try_into().unwrap());
        let nlen = u16::from_le_bytes(r[56..58].try_into().unwrap()) as usize;
        let noff = u16::from_le_bytes(r[58..60].try_into().unwrap()) as usize;
        if noff.saturating_add(nlen) > len {
            off += len;
            continue;
        }
        let name: Vec<u16> = r[noff..noff + nlen].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        f(frn, parent, reason, String::from_utf16_lossy(&name));
        off += len;
    }
}

pub(crate) fn scan(h: HANDLE) -> Result<Index, String> {
    let mut idx = Index::new();
    let mut med = MFT_ENUM_DATA_V0 { StartFileReferenceNumber: 0, LowUsn: 0, HighUsn: i64::MAX };
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let mut n = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                h,
                FSCTL_ENUM_USN_DATA,
                &med as *const _ as _,
                size_of::<MFT_ENUM_DATA_V0>() as u32,
                buf.as_mut_ptr() as _,
                buf.len() as u32,
                &mut n,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            let e = unsafe { GetLastError() };
            return if e == ERROR_HANDLE_EOF {
                idx.shrink();
                Ok(idx)
            } else { Err(winrust_common::tf!("FSCTL_ENUM_USN_DATA failed (error {e})", "FSCTL_ENUM_USN_DATA failed (error {e})", tw: "FSCTL_ENUM_USN_DATA 失敗（錯誤 {e}）", uk: "Помилка FSCTL_ENUM_USN_DATA (код {e})", es: "FSCTL_ENUM_USN_DATA falló (error {e})")) };
        }
        let b = &buf[..n as usize];
        med.StartFileReferenceNumber = u64::from_le_bytes(b[..8].try_into().unwrap());
        records(b, |frn, parent, _, name| {
            idx.insert(frn, parent, &name);
        });
    }
}

pub(crate) fn journal(h: HANDLE) -> Result<USN_JOURNAL_DATA_V0, String> {
    let mut j: USN_JOURNAL_DATA_V0 = unsafe { std::mem::zeroed() };
    let mut n = 0u32;
    let query = |j: &mut USN_JOURNAL_DATA_V0, n: &mut u32| unsafe {
        DeviceIoControl(h, FSCTL_QUERY_USN_JOURNAL, ptr::null(), 0, j as *mut _ as _, size_of::<USN_JOURNAL_DATA_V0>() as u32, n, ptr::null_mut()) != 0
    };
    if query(&mut j, &mut n) {
        return Ok(j);
    }
    let err = unsafe { GetLastError() };
    if err != ERROR_JOURNAL_NOT_ACTIVE {
        return Err(winrust_common::tf!("USN journal not available (error {err})", "USN journal not available (error {err})", tw: "無法使用 USN 變更日誌（錯誤 {err}）", uk: "Журнал USN недоступний (помилка {err})", es: "el diario USN no está disponible (error {err})"));
    }
    // A drive nobody asked for one yet (a games or data disk) has none and the search used to give up on it. Made with
    // Windows' own default size (32 MB, grown 8 MB at a time), as its indexer would; nothing else on the drive changes.
    let create = CREATE_USN_JOURNAL_DATA { MaximumSize: 32 << 20, AllocationDelta: 8 << 20 };
    let made = unsafe { DeviceIoControl(h, FSCTL_CREATE_USN_JOURNAL, &create as *const _ as _, size_of::<CREATE_USN_JOURNAL_DATA>() as u32, ptr::null_mut(), 0, &mut n, ptr::null_mut()) != 0 };
    if !made || !query(&mut j, &mut n) {
        return Err(winrust_common::tf!("USN journal not available and could not be made (error {})", "USN journal not available and could not be made (error {})", tw: "無法使用或建立 USN 變更日誌（錯誤 {}）", uk: "Журнал USN недоступний і не вдалося його створити (помилка {})", es: "el diario USN no está disponible y no se pudo crear (error {})", unsafe { GetLastError() }));
    }
    Ok(j)
}

/// The live index plus the journal position it is consistent with. Index and position change together
/// under one lock, so a snapshot taken under that lock can always be resumed from `usn`.
pub(crate) struct Shared {
    pub(crate) idx: Index,
    pub(crate) jid: u64,
    pub(crate) usn: i64,
    pub(crate) saved: Option<i64>, // the journal position of the last snapshot; None: none that fits, write one
}

/// Applies journal changes to the shared index. Returns only when the journal can no longer be followed.
pub(crate) fn tail(drive: char, sh: &Mutex<Shared>) {
    let h = match open_volume(drive) {
        Ok(h) => h,
        Err(e) => return eprintln!("{e}"),
    };
    let mask = USN_REASON_FILE_CREATE | USN_REASON_FILE_DELETE | USN_REASON_RENAME_NEW_NAME;
    let mut buf = vec![0u8; 1 << 16];
    let (jid, mut usn) = {
        let g = sh.lock().unwrap();
        (g.jid, g.usn)
    };
    loop {
        let rd = READ_USN_JOURNAL_DATA_V0 { StartUsn: usn, ReasonMask: mask, ReturnOnlyOnClose: 0, Timeout: 1, BytesToWaitFor: 1, UsnJournalID: jid };
        let mut n = 0u32;
        let ok = unsafe {
            DeviceIoControl(h, FSCTL_READ_USN_JOURNAL, &rd as *const _ as _, size_of::<READ_USN_JOURNAL_DATA_V0>() as u32, buf.as_mut_ptr() as _, buf.len() as u32, &mut n, ptr::null_mut())
        };
        if ok == 0 {
            eprintln!("{}", winrust_common::tf!("journal read failed (error {}); rebuilding the index", "journal read failed (error {}); rebuilding the index", tw: "無法讀取變更日誌（錯誤 {}），正在重建索引", uk: "не вдалося прочитати журнал (помилка {}); перебудова індексу", es: "no se pudo leer el diario (error {}); se reconstruye el índice", unsafe { GetLastError() }));
            unsafe { CloseHandle(h) };
            return;
        }
        let b = &buf[..n as usize];
        usn = i64::from_le_bytes(b[..8].try_into().unwrap());
        let mut g = sh.lock().unwrap();
        if b.len() > 8 {
            records(b, |frn, parent, reason, name| {
                if reason & USN_REASON_FILE_DELETE != 0 {
                    g.idx.remove(frn);
                } else {
                    g.idx.insert(frn, parent, &name);
                }
            });
        }
        g.usn = usn;
    }
}

pub(crate) fn next_backoff(cur_secs: u64, ran: Duration) -> u64 {
    if ran >= Duration::from_secs(60) { 15 } else { (cur_secs * 2).min(120) }
}

/// Keeps the index current for as long as the process lives: follow the journal, and when that is no
/// longer possible (journal wrapped past us, recreated, volume remounted) index from scratch and go on.
pub(crate) fn maintain(drive: char, sh: Arc<Mutex<Shared>>) {
    let mut backoff = 15u64;
    loop {
        let t0 = Instant::now();
        tail(drive, &sh);
        backoff = next_backoff(backoff, t0.elapsed());
        thread::sleep(Duration::from_secs(backoff)); // never spin or hammer a resetting disk
        loop {
            match open_volume(drive).and_then(|h| {
                // cursor first, then scan: nothing is missed
                let r = journal(h).and_then(|j| scan(h).map(|idx| (idx, j)));
                unsafe { CloseHandle(h) };
                r
            }) {
                Ok((idx, j)) => {
                    *sh.lock().unwrap() = Shared { idx, jid: j.UsnJournalID, usn: j.NextUsn, saved: None };
                    eprintln!("{}", winrust_common::t!("index rebuilt", "index rebuilt", tw: "已重建索引", uk: "індекс перебудовано", es: "índice reconstruido"));
                    break;
                }
                Err(e) => {
                    backoff = (backoff * 2).min(120);
                    eprintln!("{}", winrust_common::tf!("rebuild failed: {e}; retrying in {backoff}s", "rebuild failed: {e}; retrying in {backoff}s", tw: "重建失敗：{e}。將於 {backoff} 秒後重試。", uk: "не вдалося перебудувати: {e}; повтор через {backoff}с", es: "error al reconstruir: {e}; reintentando en {backoff}s"));
                    thread::sleep(Duration::from_secs(backoff));
                }
            }
        }
    }
}

/// Per-drive snapshot path. Under the account's own LOCALAPPDATA: for the SYSTEM service that is its private
/// profile, so other users cannot read a listing of every file name on the disk.
pub(crate) fn index_path(drive: char) -> Option<PathBuf> {
    Some(PathBuf::from(env::var_os("LOCALAPPDATA")?).join("rs-search").join(format!("index-{drive}.bin")))
}

/// The saved index and the journal position to resume from, if it still fits this volume's journal.
pub(crate) fn load_saved(drive: char, j: &USN_JOURNAL_DATA_V0) -> Option<(Index, i64)> {
    let (idx, jid, usn) = Index::read_from(&fs::read(index_path(drive)?).ok()?)?;
    (jid == j.UsnJournalID && usn >= j.FirstUsn && usn <= j.NextUsn).then_some((idx, usn))
}

/// Only the periodic writer calls this. The position is noted while it and the names are consistent, so journal events
/// that come during the write count towards the next snapshot. A failed write leaves `saved` at None: tried again.
pub(crate) fn save_with(sh: &Mutex<Shared>, persist: impl FnOnce(&[u8]) -> io::Result<()>) -> io::Result<()> {
    let mut bytes = Vec::new();
    {
        let mut g = sh.lock().unwrap();
        if g.saved.is_some_and(|at| g.usn - at < SAVE_STEP) {
            return Ok(());
        }
        // Reserve exactly one snapshot, transiently. A failed allocation leaves `saved` as it was.
        bytes.try_reserve_exact(48 + 12 * g.idx.ents.len() + g.idx.arena.len()).map_err(io::Error::other)?;
        g.idx.write_to(&mut bytes, g.jid, g.usn)?;
        g.saved = Some(g.usn);
    }
    persist(&bytes).inspect_err(|_| sh.lock().unwrap().saved = None)
}

/// Queries and journal updates can run while the filesystem writes and renames the snapshot.
pub(crate) fn save(drive: char, sh: &Mutex<Shared>) {
    let Some(path) = index_path(drive) else { return };
    let r = save_with(sh, |bytes| {
        let tmp = path.with_extension("tmp");
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, &path)
    });
    if let Err(e) = r {
        eprintln!("{}", winrust_common::tf!("cannot save index to {}: {e}", "cannot save index to {}: {e}", tw: "無法將索引儲存至 {}：{e}", uk: "не вдалося зберегти індекс до {}: {e}", es: "no se puede guardar el índice en {}: {e}", path.display()));
    }
}

pub(crate) const SAVE_EVERY: Duration = Duration::from_secs(600); // how often the writer looks whether a snapshot is due
/// How far the journal (its positions are bytes) runs on before the whole index, some 80 MB, is written again: a start
/// replays that much in a moment. Half of Windows' default journal of 32 MB: further back, the snapshot's position could
/// already be overwritten, and the start would have to scan the drive.
pub(crate) const SAVE_STEP: i64 = 16 << 20;

