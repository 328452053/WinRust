use super::{draw::*, state::*};
use crate::*;

pub(crate) const WIN_W: f32 = 800.0;
pub(crate) const WIN_H: f32 = 728.0;
pub(super) const HEAD_H: f32 = 64.0;
pub(super) const SIDE_W: f32 = 210.0;
pub(super) const PAD: f32 = 32.0;
pub(super) const X0: f32 = SIDE_W + PAD; // left edge of the page
pub(super) const X1: f32 = WIN_W - PAD; // right edge of the page
pub(super) const FOOT_Y: f32 = WIN_H - 68.0; // the footer's hairline
pub(crate) const BTN_H: f32 = 34.0;
pub(super) const BTN_Y: f32 = WIN_H - 50.0;
pub(crate) const BTN_W: f32 = 130.0;
/// Rows of the custom page: every component that can be installed.
pub(super) const N_ROWS: usize = {
    let (mut n, mut i) = (0, 0);
    while i < PLUGINS.len() {
        if PLUGINS[i].actions.is_some() {
            n += 1;
        }
        i += 1;
    }
    n
};
pub(super) const N_GROUPS: u8 = CLEANUP + 1;
pub(super) const ROW_H: f32 = 28.0;
pub(super) const GROUP_H: f32 = 28.0; // a section's caption on the custom page
pub(super) const LIST_TOP: f32 = 152.0; // the custom page's first caption
pub(super) const NOTE_Y: f32 = FOOT_Y - 50.0; // status / the hovered component's description
const _: () = assert!(LIST_TOP + N_GROUPS as f32 * GROUP_H + N_ROWS as f32 * ROW_H <= NOTE_Y, "the custom list runs into the note: make WIN_H taller");

// clickable things
pub(crate) const ID_MAIN: usize = 0; // the primary button of the page
pub(crate) const ID_ROLLBACK: usize = 1;
pub(crate) const ID_OK: usize = 2;
pub(crate) const ID_CANCEL: usize = 3;
pub(crate) const ID_SWITCH: usize = 4;
pub(crate) const ID_GEAR: usize = 5;
pub(crate) const ID_LANG: usize = 6;
pub(crate) const ID_UPDATE: usize = 9; // "update available" link at the bottom of the step list
pub(super) const ID_BACK: usize = 10;
pub(super) const ID_RECOMMENDED: usize = 11;
pub(super) const ID_CUSTOM: usize = 12;
pub(super) const ID_TRY: usize = 13; // "try without installing" on the first page, nothing installed yet
pub(super) const ID_UPD_PAGE: usize = 15; // first page: "Update" lists the installed components to update (#539)
pub(super) const ID_SHORTCUTS: usize = 16; // opens rust-shortcuts.exe when installed
pub(super) const ID_DEFAULT_APPS: usize = 17; // done page: opens Default apps for WinRust Notepad
pub(super) const MODE_CARDS: [usize; 2] = [ID_RECOMMENDED, ID_CUSTOM];
pub(crate) const ID_CHECK: usize = 100; // + plugin index: the whole row toggles it
pub(crate) const STARTING: usize = usize::MAX - 1; // JOB before apply() picks its first step

pub(crate) const HEAD: u32 = rgb(16, 16, 16); // header and title bar
pub(super) const SIDE: u32 = rgb(24, 24, 24); // the step list
pub(super) const ON_ACCENT: u32 = rgb(12, 12, 12); // text and ticks on the accent colour

pub(super) fn primary_box() -> Box4 {
    [X1 - BTN_W, BTN_Y, X1, BTN_Y + BTN_H]
}

pub(super) fn back_box() -> Box4 {
    let p = primary_box();
    [p[0] - 10.0 - BTN_W, p[1], p[0] - 10.0, p[3]]
}

/// "Remove WinRust": plain red text at the bottom left of the first page.
pub(crate) fn rollback_box(_w: f32) -> Box4 {
    [X0 - 4.0, BTN_Y, X0 + 170.0, BTN_Y + BTN_H]
}

pub(super) fn shortcuts_box() -> Box4 {
    [X0 + 172.0, BTN_Y, X0 + 254.0, BTN_Y + BTN_H]
}

/// "Try for 15 minutes": where "Remove WinRust" is once something is installed, a bit wider.
pub(super) fn try_box() -> Box4 {
    [X0 - 4.0, BTN_Y, X0 + 330.0, BTN_Y + BTN_H]
}

/// The choice cards of the first page, in MODE_CARDS order.
pub(super) fn card_box(k: usize) -> Box4 {
    let t = 206.0 + k as f32 * 104.0;
    [X0, t, X1, t + 90.0]
}

/// "WinRust Notepad as default…": plain accent text at the bottom left of the done page, like "Remove WinRust" on the first.
pub(super) fn default_apps_box() -> Box4 {
    [X0 - 4.0, BTN_Y, back_box()[0] - 12.0, BTN_Y + BTN_H]
}

thread_local! { pub(super) static SHOW_DEFAULT: Cell<Option<bool>> = const { Cell::new(None) }; } // computed once per job

/// After installing wintools, when the signed-in user's .txt still opens with another program: Windows lets only the user
/// pick the default, so the done page links to Settings > Default apps > WinRust Notepad, where one click sets it.
pub(super) fn show_default_link() -> bool {
    SHOW_DEFAULT.with(|c| {
        c.get().unwrap_or_else(|| {
            let installed = RESULTS.lock().unwrap().iter().any(|(i, install, err)| *install && err.is_none() && PLUGINS[*i].name == "wintools");
            let v = installed && !text_default_is_ours();
            c.set(Some(v));
            v
        })
    })
}

/// The user's handler for .txt is WinRust Notepad (UserChoiceLatest on newer Windows 11, else UserChoice).
pub(super) fn text_default_is_ours() -> bool {
    let base = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.txt";
    let choice = reg_str(&format!(r"{base}\UserChoiceLatest\ProgId"), "ProgId").or_else(|| reg_str(&format!(r"{base}\UserChoice"), "ProgId"));
    choice.is_some_and(|p| p.eq_ignore_ascii_case("WinRustText"))
}

/// The custom page's list, top down: (section, None) is a section's caption, (section, Some(plugin)) a component's row.
/// The update mode lists only what it can update; a section with nothing in it is left out.
pub(super) fn lines() -> Vec<(u8, Option<usize>, Box4)> {
    let shown: Vec<usize> = if UPD_ONLY.get() { updatable().collect() } else { rows().collect() };
    let (mut v, mut y) = (Vec::new(), LIST_TOP);
    for g in 0..N_GROUPS {
        let mine: Vec<usize> = shown.iter().copied().filter(|&i| PLUGINS[i].group == g).collect();
        if mine.is_empty() {
            continue;
        }
        v.push((g, None, [X0, y, X1, y + GROUP_H]));
        y += GROUP_H;
        for i in mine {
            v.push((g, Some(i), [X0, y, X1, y + ROW_H]));
            y += ROW_H;
        }
    }
    v
}

pub(super) const NAME_X: f32 = X0 + 54.0; // the name column of a row
pub(super) const DESC_X: f32 = X0 + 250.0; // the short description column

/// Settings gear on the row of the plugin that has settings (topbar): (plugin index, box).
pub(super) fn gear_box() -> Option<(usize, Box4)> {
    lines().into_iter().find_map(|(_, i, r)| i.filter(|&i| PLUGINS[i].settings).map(|i| (i, [DESC_X - 30.0, r[1] + 5.0, DESC_X - 6.0, r[3] - 5.0])))
}

/// Open-shortcuts button on the row of `rust-shortcuts` when installed.
pub(super) fn shortcuts_row_box() -> Option<(usize, Box4)> {
    lines().into_iter().find_map(|(_, i, r)| i.filter(|&i| PLUGINS[i].name == "rust-shortcuts" && INSTALLED[i].load(Relaxed)).map(|i| (i, [DESC_X - 30.0, r[1] + 5.0, DESC_X - 6.0, r[3] - 5.0])))
}

/// On/off switch inside the settings panel's first row.
pub(crate) fn switch_box(w: f32) -> Box4 {
    let (d, _, _) = settings_boxes(w);
    let mid = d[1] + 72.0 + 32.0;
    [d[2] - 24.0 - 16.0 - 40.0, mid - 12.0, d[2] - 24.0 - 16.0, mid + 12.0]
}

/// "Update available: v0.6.0" at the bottom of the step list.
pub(crate) fn update_box(_w: f32) -> Box4 {
    [20.0, WIN_H - 78.0, SIDE_W - 12.0, WIN_H - 56.0]
}

/// The language drop-down at the right end of the header, and one item of its list.
pub(crate) fn lang_box(_w: f32) -> Box4 {
    [X1 - 132.0, 19.0, X1, 45.0]
}


/// Dialog panel and its (cancel, ok) buttons. Grows with the text: warnings must not end in "...".
pub(crate) fn dialog_boxes(w: f32) -> (Box4, Box4, Box4) {
    // shortcut: lines are estimated from the length (wide scripts count double); measure the text if it still gets cut
    let lines: usize = DIALOG.with_borrow(|d| d.as_ref().map_or(0, |d| d.text.lines().map(|l| l.chars().map(|c| if c >= '\u{2E80}' { 2 } else { 1 }).sum::<usize>().div_ceil(66).max(1)).sum()));
    panel_boxes(w, (lines as f32 * 17.5 + 150.0).clamp(440.0, WIN_H - 16.0))
}

/// The settings panel (one switch) and its (unused, done) buttons: a dialog's, shorter.
pub(super) fn settings_boxes(w: f32) -> (Box4, Box4, Box4) {
    panel_boxes(w, 210.0)
}

pub(super) fn panel_boxes(w: f32, dh: f32) -> (Box4, Box4, Box4) {
    let dw = 520.0;
    let (l, t) = ((w - dw) / 2.0, (WIN_H - dh) / 2.0);
    let (bt, r) = (t + dh - 20.0 - BTN_H, l + dw - 20.0);
    ([l, t, l + dw, t + dh], [r - BTN_W - 8.0 - BTN_W, bt, r - BTN_W - 8.0, bt + BTN_H], [r - BTN_W, bt, r, bt + BTN_H])
}

