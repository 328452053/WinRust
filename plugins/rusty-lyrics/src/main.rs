//! Rusty lyrics: two lines of synced Spotify lyrics on the WinRust bar, and more of them while the mouse is there.
//! Both windows are its own and let the mouse through: the bar does not know about them.
//!   rusty-lyrics.exe                 runs if the settings say so (they say no until someone switches it on)
//!   rusty-lyrics.exe --show on|off   switches it on or off
#![windows_subsystem = "windows"]
#[macro_use]
extern crate winrust_common;

mod anim;
mod app;
mod bar;
mod card;
mod draw;
mod lyrics;
mod player;
mod settings;
mod strip;

use app::{App, FRAME, TICK, TICK_MS};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND};
use windows_sys::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;
use winrust_common::style;

/// A see-through window that lets the mouse through to whatever is below.
unsafe fn window(class: *const u16, title: *const u16, instance: HINSTANCE) -> HWND {
    let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    unsafe { CreateWindowExW(style, class, title, WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), instance, null()) }
}

fn main() {
    winrust_common::crash::log_panics("rusty-lyrics");
    let args: Vec<String> = winrust_common::launch::args().skip(1).collect();
    let show = (args.first().map(String::as_str) == Some("--show")).then(|| args.get(1).map(String::as_str) != Some("off"));
    let _ = settings::prepare(show);
    let Some(set) = settings::Settings::read().filter(|s| s.show) else { return }; // one that is running sees the file, too
    unsafe {
        // the search starts its mods again whenever it restarts itself: one of us is enough
        CreateMutexW(null(), 0, w!("rusty-lyrics"));
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(null(), COINIT_MULTITHREADED as u32);
        std::thread::spawn(player::watch);
        let (instance, class) = (GetModuleHandleW(null()), w!("rusty-lyrics"));
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: instance, lpszClassName: class, ..std::mem::zeroed() });
        let strip = window(class, w!("Rusty lyrics"), instance);
        let mut app = App::new(strip, window(class, w!("Rusty lyrics card"), instance), set);
        SetTimer(strip, TICK, TICK_MS, None);
        let mut m = MSG::default();
        while winrust_common::msg::next(&mut m) {
            match (m.message, m.wParam) {
                (WM_TIMER, TICK) => app.tick(),
                (WM_TIMER, FRAME) => app.frame(),
                (msg, _) if msg == style::msg() => style::reload(), // the bar tells everyone when it looks different
                _ => { DispatchMessageW(&m); }
            }
        }
    }
}
