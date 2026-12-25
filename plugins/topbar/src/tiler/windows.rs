//! What the tiler asks of Windows about one window, and does to it.
use super::*;
use super::layout::Rect;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

const BORDER_COLOR: u32 = 34; // DWMWA_BORDER_COLOR, Windows 11; older Windows refuses it and keeps its own border
pub(super) const DEFAULT_BORDER: u32 = 0xFFFF_FFFF;

pub(super) unsafe fn border(w: HWND, color: u32) {
    DwmSetWindowAttribute(w, BORDER_COLOR, &color as *const u32 as _, 4);
}

/// The monitor `w` is on: its rectangle, its work area and its DPI.
pub(super) unsafe fn monitor(w: HWND) -> Option<(Rect, Rect, i32)> {
    let m = MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST);
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..zeroed() };
    let (mut dpi, mut dy) = (96u32, 96u32);
    if GetMonitorInfoW(m, &mut mi) == 0 {
        return None;
    }
    GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy);
    let r = |r: RECT| [r.left, r.top, r.right, r.bottom];
    Some((r(mi.rcMonitor), r(mi.rcWork), dpi as i32))
}

pub(super) unsafe fn visible(w: HWND) -> Rect {
    let f = frame(w);
    [f.left, f.top, f.right, f.bottom]
}

/// A window of another program that can take any size: not a dialog, an always-on-top overlay or a full screen one.
pub(super) unsafe fn tileable(w: HWND) -> bool {
    let mut class = [0u16; 8];
    let n = GetClassNameW(w, class.as_mut_ptr(), 8).max(0) as usize;
    if IsWindow(w) == 0 || IsWindowVisible(w) == 0 || IsIconic(w) != 0 || IsHungAppWindow(w) != 0
        || GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME == 0
        || GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0
        || String::from_utf16_lossy(&class[..n]) == "#32770"
        || pid_of(w) == std::process::id()
    {
        return false;
    }
    let f = visible(w);
    IsZoomed(w) != 0 || monitor(w).is_some_and(|(s, ..)| f[0] > s[0] || f[1] > s[1] || f[2] < s[2] || f[3] < s[3])
}

pub(super) fn open_windows() -> Vec<HWND> {
    let mut v: Vec<HWND> = Vec::new();
    unsafe { EnumWindows(Some(collect), &mut v as *mut _ as LPARAM) };
    v
}

/// Sends a window so that its visible frame fills `to` (Windows 10/11 windows have invisible borders around it).
pub(super) unsafe fn put(w: HWND, to: Rect, flags: u32) {
    let (mut outer, seen): (RECT, RECT) = (zeroed(), frame(w));
    if GetWindowRect(w, &mut outer) == 0 {
        return;
    }
    let l = to[0] - (seen.left - outer.left);
    let t = to[1] - (seen.top - outer.top);
    let r = to[2] + (outer.right - seen.right);
    let b = to[3] + (outer.bottom - seen.bottom);
    SetWindowPos(w, null_mut(), l, t, r - l, b - t, SWP_NOZORDER | SWP_NOACTIVATE | flags);
}

/// Puts a window back as it was before tiling, without raising or un-minimizing it.
pub(super) unsafe fn give_back(w: HWND, pid: u32, mut place: WINDOWPLACEMENT) {
    if pid_of(w) != pid {
        return;
    }
    border(w, DEFAULT_BORDER);
    if IsIconic(w) != 0 {
        place.showCmd = SW_SHOWMINNOACTIVE as u32;
    } else if IsZoomed(w) != 0 {
        place.showCmd = SW_SHOWMAXIMIZED as u32;
    } else if place.showCmd != SW_SHOWMAXIMIZED as u32 {
        place.showCmd = SW_SHOWNOACTIVATE as u32;
    }
    place.flags |= WPF_ASYNCWINDOWPLACEMENT;
    SetWindowPlacement(w, &place);
}
