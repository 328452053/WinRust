//! Windows' own popup menus in the light or dark of the style.
use std::sync::LazyLock;
use windows_sys::Win32::{
    System::LibraryLoader::{GetProcAddress, LoadLibraryW},
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW},
    },
};

/// Windows shows a contrast theme: its colours are the user's, not ours.
pub fn high_contrast() -> bool {
    let mut c = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, c.cbSize, (&raw mut c).cast(), 0) != 0 && c.dwFlags & HCF_HIGHCONTRASTON != 0 }
}

/// This program's popup menus follow the style, which Windows leaves light unless a program asks (uxtheme's unnamed
/// exports 135 and 136; missing = they stay light). Call it before a menu opens, or when the style changes.
pub fn menus() {
    type SetMode = extern "system" fn(i32) -> i32; // SetPreferredAppMode
    type Flush = extern "system" fn(); // FlushMenuThemes
    static UXTHEME: LazyLock<Option<(SetMode, Flush)>> = LazyLock::new(|| unsafe {
        let m = LoadLibraryW(windows_sys::w!("uxtheme.dll"));
        if m.is_null() {
            return None;
        }
        let get = |n: usize| GetProcAddress(m, n as *const u8);
        Some((std::mem::transmute::<unsafe extern "system" fn() -> isize, SetMode>(get(135)?), std::mem::transmute::<unsafe extern "system" fn() -> isize, Flush>(get(136)?)))
    });
    if let Some((set, flush)) = *UXTHEME {
        set(if high_contrast() { 0 } else if super::style().light() { 3 } else { 2 }); // Windows' choice, light, dark
        flush();
    }
}
