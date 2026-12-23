//! One-second cached readers/writers backed by %ProgramData%\WinRust files.
use super::{data_dir, data_file, storage::{read_file_in, write_file_in}};
use std::{
    io,
    path::Path,
    sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed},
};

pub(super) fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}


pub(super) struct Flag {
    file: &'static str,
    val: AtomicU8, // 0 off, 1 on, MAX not read yet
    at: AtomicU64,
}

impl Flag {
    pub(super) const fn new(file: &'static str) -> Flag {
        Flag { file, val: AtomicU8::new(u8::MAX), at: AtomicU64::new(0) }
    }
    pub(super) fn get_in(&self, dir: Option<&Path>, default: impl FnOnce() -> bool) -> bool {
        if self.val.load(Relaxed) == u8::MAX || now_ms().saturating_sub(self.at.load(Relaxed)) > 1000 {
            let on = read_file_in(dir, self.file).map_or_else(default, |s| s.trim() == "1");
            self.val.store(on as u8, Relaxed);
            self.at.store(now_ms().max(1), Relaxed);
        }
        self.val.load(Relaxed) == 1
    }
    pub(super) fn get(&self, default: impl FnOnce() -> bool) -> bool {
        self.get_in(data_dir().as_deref(), default)
    }
    pub(super) fn set_in(&self, dir: Option<&Path>, on: bool) -> io::Result<()> {
        write_file_in(dir, self.file, if on { "1" } else { "0" })?;
        self.val.store(on as u8, Relaxed);
        self.at.store(now_ms().max(1), Relaxed);
        Ok(())
    }
    pub(super) fn set(&self, on: bool) -> io::Result<()> {
        self.set_in(data_dir().as_deref(), on)
    }
    pub(super) fn invalidate(&self) {
        self.val.store(u8::MAX, Relaxed);
        self.at.store(0, Relaxed);
    }
    /// Back to the default: the file goes, the next `get` asks the default again.
    pub(super) fn clear(&self) {
        self.invalidate();
        if let Some(f) = data_file(self.file) {
            let _ = std::fs::remove_file(f);
        }
    }
}

/// A small integer setting in %ProgramData%\WinRust\<file>, read again at most once a second.
pub(super) struct CachedU8 {
    file: &'static str,
    val: AtomicU8,
    at: AtomicU64,
}

impl CachedU8 {
    pub(super) const fn new(file: &'static str, init: u8) -> CachedU8 {
        CachedU8 { file, val: AtomicU8::new(init), at: AtomicU64::new(0) }
    }
    pub(super) fn get_in(&self, dir: Option<&Path>, parse: impl FnOnce(Option<String>) -> u8) -> u8 {
        if self.at.load(Relaxed) == 0 || now_ms().saturating_sub(self.at.load(Relaxed)) > 1000 {
            self.val.store(parse(read_file_in(dir, self.file)), Relaxed);
            self.at.store(now_ms().max(1), Relaxed);
        }
        self.val.load(Relaxed)
    }
    pub(super) fn get(&self, parse: impl FnOnce(Option<String>) -> u8) -> u8 {
        self.get_in(data_dir().as_deref(), parse)
    }
    pub(super) fn set_in(&self, dir: Option<&Path>, val: u8, text: &str) -> io::Result<()> {
        write_file_in(dir, self.file, text)?;
        self.val.store(val, Relaxed);
        self.at.store(now_ms().max(1), Relaxed);
        Ok(())
    }
    pub(super) fn set(&self, val: u8, text: &str) -> io::Result<()> {
        self.set_in(data_dir().as_deref(), val, text)
    }
    pub(super) fn invalidate(&self) {
        self.at.store(0, Relaxed);
    }
}

/// A structured setting in %ProgramData%\WinRust\<file>, read again at most once a second.
pub(super) struct Cached<T> {
    file: &'static str,
    val: std::sync::Mutex<T>,
    at: AtomicU64,
}

impl<T: Clone> Cached<T> {
    pub(super) const fn new(file: &'static str, init: T) -> Cached<T> {
        Cached { file, val: std::sync::Mutex::new(init), at: AtomicU64::new(0) }
    }
    pub(super) fn get_in(&self, dir: Option<&Path>, parse: impl FnOnce(Option<&str>) -> T) -> T {
        let mut slot = self.val.lock().unwrap_or_else(|e| e.into_inner());
        let at = self.at.load(Relaxed);
        if at == 0 || now_ms().saturating_sub(at) > 1000 {
            *slot = parse(read_file_in(dir, self.file).as_deref());
            self.at.store(now_ms().max(1), Relaxed);
        }
        slot.clone()
    }
    pub(super) fn get(&self, parse: impl FnOnce(Option<&str>) -> T) -> T {
        self.get_in(data_dir().as_deref(), parse)
    }
    pub(super) fn store(&self, val: T) {
        *self.val.lock().unwrap_or_else(|e| e.into_inner()) = val;
        self.at.store(now_ms().max(1), Relaxed);
    }
    pub(super) fn invalidate(&self) {
        self.at.store(0, Relaxed);
    }
}

