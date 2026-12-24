//! Window state (`App`), thread-local UI state, page indices, layout constants, and custom message IDs.

use crate::{audio, display, ext, sys, types::*};
use std::cell::RefCell;
use winrust_common::style::rgb;

pub(crate) const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
pub(crate) const STORAGE_SENSE: &str = r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy";
pub(crate) const NT: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

pub(crate) const CONFIRM_SECS: u32 = 15;
pub(crate) const WM_MOUSELEAVE: u32 = 0x02A3; // not in windows-sys' enabled modules

pub(crate) const PICK_ROW: i32 = 36;
pub(crate) const PICK_MAX: usize = 8;

#[derive(Default)]
pub(crate) struct App {
    pub(crate) pages: Vec<Page>,
    pub(crate) page: usize,
    pub(crate) home: bool,           // the grid of pages is on screen instead of `page`
    pub(crate) focus: Option<usize>, // the tile picked with the arrow keys
    pub(crate) dpi: i32,
    pub(crate) fonts: [isize; 6], // see refresh_fonts
    pub(crate) mono: bool,        // the fonts are the monospace ones of the terminal/tiling styles
    pub(crate) pending: u32,      // seconds left to confirm a display change; 0 = nothing to confirm
    pub(crate) drag: Option<audio::Src>, // a volume slider is being dragged
    pub(crate) scroll: i32,       // how far the rows are scrolled up, logical px
    pub(crate) nav_scroll: i32,   // how far the list-layout sidebar is scrolled up, logical px
    pub(crate) hover: Option<usize>, // the clickable row under the pointer
    pub(crate) nav_hover: Option<usize>, // the sidebar item under the pointer (list layout)
    pub(crate) layout_hover: bool,       // the grid/list toggle button under the pointer
    pub(crate) prompt: Option<Prompt>, // the bottom bar asks for a Wi-Fi password or a hidden network's name
    pub(crate) edit: isize,            // its text field (HWND), 0 when no prompt
    pub(crate) find_hover: bool,         // the search button under the pointer
    pub(crate) app_query: String,      // lowercase search text on the Apps and Search pages
    pub(crate) found: Option<(String, String)>, // the row (section, label) a search result opened: it is marked
    pub(crate) msg: Option<String>,    // a Wi-Fi status shown in the bottom bar
    pub(crate) connecting: Option<(String, String, bool)>, // (SSID, profile, profile made just now): waiting for the result
    pub(crate) ticks: u32,             // network refreshes since start: every 8th also scans
    pub(crate) pick: Option<Pick>,     // an open drop-down list of values
    pub(crate) arr: Option<ArrDrag>,   // a display of the arrangement picture is being dragged
    pub(crate) layout: Vec<display::Mon>, // the displays as the picture shows them
    pub(crate) armed: Option<String>,  // the row (by label) whose destructive action waits for a second click
    pub(crate) apps: Option<Vec<ext::App>>, // the installed programs, read when the page opens
}

thread_local! { pub(crate) static APP: RefCell<App> = RefCell::new(App::default()) }

/// Words that select each page, in the order of `pages()`.
pub(crate) const PAGE_KEYS: [&[&str]; 15] = [&["display"], &["sound"], &["power", "battery", "storage"], &["network", "wifi", "ethernet"], &["bluetooth", "airplane"], &["apps"], &["defaultapps", "default"], &["update"], &["personal", "color", "theme"], &["contextmenu", "rightclick"], &["security", "defender"], &["shortcut", "hotkey", "keyboard"], &["winrust", "updater"], &["about"], &[]];

pub(crate) const NET_PAGE: usize = 3;
pub(crate) const BT_PAGE: usize = 4;
pub(crate) const APPS_PAGE: usize = 5;
pub(crate) const DEFAULT_APPS_PAGE: usize = 6;
pub(crate) const WU_PAGE: usize = 7;
pub(crate) const MENU_PAGE: usize = 9;
pub(crate) const SECURITY_PAGE: usize = 10;
pub(crate) const SHORTCUTS_PAGE: usize = 11;
pub(crate) const WINRUST_UPDATE_PAGE: usize = 12;
/// The search, after all the others: only the pages before it have a tile and a line in the sidebar.
pub(crate) const SEARCH_PAGE: usize = 14;

thread_local! { pub(crate) static EXPANDED: RefCell<Option<String>> = const { RefCell::new(None) } } // the adapter whose details show
thread_local! { pub(crate) static RADIO: std::cell::Cell<Option<(bool, bool)>> = const { std::cell::Cell::new(None) } }

pub(crate) static BY_DATE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Icon and tile colour of each page, in the order of `pages()` (the coloured squares of macOS' System Settings).
pub(crate) const ICONS: [(&str, u32); 15] = [
    ("\u{E7F4}", rgb(10, 132, 255)),
    ("\u{E767}", rgb(255, 55, 95)),
    ("\u{E7E8}", rgb(48, 209, 88)),
    ("\u{E774}", rgb(50, 173, 230)),
    ("\u{E702}", rgb(0, 122, 255)),
    ("\u{E71D}", rgb(255, 159, 10)),
    ("\u{E8FB}", rgb(88, 86, 214)),
    ("\u{E895}", rgb(52, 199, 89)),
    ("\u{E771}", rgb(191, 90, 242)),
    ("\u{E8FD}", rgb(255, 159, 10)),
    ("\u{E83D}", rgb(48, 176, 199)),
    ("\u{E765}", rgb(50, 173, 230)),
    ("\u{E896}", rgb(118, 185, 0)),
    ("\u{E946}", rgb(142, 142, 147)),
    ("\u{E721}", rgb(10, 132, 255)),
];

pub(crate) const ROW_H: i32 = 52;
pub(crate) const ROWS_TOP: i32 = 84;
pub(crate) const COL_MAX: i32 = 760;

pub(crate) const SETTINGS_KEY: &str = r"Software\WinRust\Settings";
pub(crate) const LIST_LAYOUT_VAL: &str = "ListLayout";
pub(crate) const SIDE: i32 = 228;
pub(crate) const NAV_TOP: i32 = 54;
pub(crate) const NAV_H: i32 = 36;

thread_local! {
    pub(crate) static LIST_LAYOUT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn is_list_layout() -> bool {
    LIST_LAYOUT.get()
}

pub(crate) fn set_list_layout(on: bool) {
    LIST_LAYOUT.set(on);
    sys::set_hkcu_dword(SETTINGS_KEY, LIST_LAYOUT_VAL, u32::from(on));
}

pub(crate) const MSG_TIMER: usize = 5;
pub(crate) const MSG_MS: u32 = 2500;

pub(crate) const WM_NOTE: u32 = 0x8000 + 3; // WM_APP + 3: lParam is a Box<String> for the bottom bar
pub(crate) const WM_REFRESH: u32 = 0x8000 + 4; // WM_APP + 4: a thread finished, read the page again

pub(crate) const WM_EDIT_KEY: u32 = 0x8000 + 2; // WM_APP + 2: Enter or Esc in the prompt's field (wParam = the key)
pub(crate) const APP_SEARCH: i32 = 101;
pub(crate) const EM_LIMITTEXT: u32 = 0xC5;
pub(crate) const EM_SETSEL: u32 = 0xB1;
pub(crate) const EM_SETMARGINS: u32 = 0xD3;
