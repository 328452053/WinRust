use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::{Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE}, Gdi::{RedrawWindow, RDW_FRAME, RDW_INVALIDATE}},
    System::LibraryLoader::{GetProcAddress, LoadLibraryW},
    UI::{Accessibility::{HIGHCONTRASTW, HCF_HIGHCONTRASTON}, WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW}},
};

/// The viewer keeps a neutral canvas for photos; the native frame follows WinRust.
pub(super) fn apply(hwnd: HWND) {
    let mut contrast = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    let high_contrast = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, contrast.cbSize, (&raw mut contrast).cast(), 0) } != 0
        && contrast.dwFlags & HCF_HIGHCONTRASTON != 0;
    let (dark, caption, text) = if high_contrast {
        // Leave the caption and its buttons to Windows when a contrast theme is active.
        (false, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_DEFAULT)
    } else {
        let p = winrust_common::style::pal();
        (!winrust_common::style::style().light(), p.bg, p.text)
    };
    let set = |attr: i32, value: u32| unsafe { DwmSetWindowAttribute(hwnd, attr as u32, (&raw const value).cast(), size_of::<u32>() as u32) };
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(dark));
    // The immersive flag alone can keep a light caption when Windows uses Light.
    // Older Windows without explicit caption colors retains its own native frame.
    set(DWMWA_CAPTION_COLOR, caption);
    set(DWMWA_TEXT_COLOR, text);
    menus(if high_contrast { 0 } else if dark { 2 } else { 3 });
}

/// The right-click menu follows too (uxtheme's unnamed exports 135 and 136). Missing = it stays as Windows has it.
/// `mode`: 0 = Windows' choice, 2 = dark, 3 = light.
fn menus(mode: i32) {
    unsafe {
        let m = LoadLibraryW(crate::wide("uxtheme.dll").as_ptr());
        if m.is_null() {
            return;
        }
        if let Some(f) = GetProcAddress(m, 135usize as *const u8) {
            std::mem::transmute::<_, extern "system" fn(i32) -> i32>(f)(mode); // SetPreferredAppMode
        }
        if let Some(f) = GetProcAddress(m, 136usize as *const u8) {
            std::mem::transmute::<_, extern "system" fn()>(f)(); // FlushMenuThemes
        }
    }
}

pub(super) fn refresh(hwnd: HWND) {
    winrust_common::style::reload();
    apply(hwnd);
    unsafe { RedrawWindow(hwnd, std::ptr::null(), std::ptr::null_mut(), RDW_FRAME | RDW_INVALIDATE) };
}
