//! The right-click menu of a key or a value: the commands of the Edit and File menus that fit it.
use super::{PATH, current, list_h, tree_h};
use crate::gui::*;
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};

/// Command ids of the window's menu; 0 = separator. The roots and their first level are never deleted or renamed.
fn commands(in_list: bool, value: bool, path: &str) -> &'static [usize] {
    match (in_list, value) {
        (true, true) => &[10, 0, 11, 19],
        (true, false) => &[12, 0, 13, 14, 15, 16, 17, 18],
        _ if path.matches('\\').count() < 2 => &[12, 0, 21, 0, 4, 20, 0, 25],
        _ => &[12, 0, 21, 0, 11, 19, 0, 4, 20, 0, 25],
    }
}

/// `from`: the tree or the list. `lp`: the screen point, or -1 from the keyboard (the selected row then).
pub(super) fn open(h: HWND, from: HWND, lp: LPARAM) {
    let in_list = from == list_h();
    let keyboard = lp as i32 == -1;
    let (x, y) = crate::draw::point(lp);
    let mut pt = POINT { x, y };
    if keyboard {
        pt = below_selected(in_list);
        unsafe { ClientToScreen(from, &mut pt) };
    } else if !in_list {
        let mut hit: TVHITTESTINFO = unsafe { std::mem::zeroed() };
        hit.pt = pt;
        unsafe { ScreenToClient(from, &mut hit.pt) };
        let item = send(from, TVM_HITTEST, 0, &mut hit as *mut _ as isize);
        if item == 0 || hit.flags & TVHT_ONITEM == 0 {
            return;
        }
        send(from, TVM_SELECTITEM, TVGN_CARET as usize, item);
    }
    let (item, path) = current();
    if item == 0 {
        return;
    }
    unsafe { SetFocus(from) }; // "Delete" and "Rename" act on the side that has the focus
    let cmd = popup(h, commands(in_list, selected(list_h()).is_some(), &path), pt);
    if cmd != 0 {
        send(h, WM_COMMAND, cmd, 0);
    }
}

/// The lower left corner of the selected row, in the control's own coordinates; its top left corner without one.
fn below_selected(in_list: bool) -> POINT {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    let found = if in_list {
        r.left = LVIR_LABEL as i32;
        selected(list_h()).is_some_and(|i| {
            send(list_h(), LVM_ENSUREVISIBLE, i, 0);
            send(list_h(), LVM_GETITEMRECT, i, &mut r as *mut _ as isize) != 0
        })
    } else {
        let item = current().0;
        send(tree_h(), TVM_ENSUREVISIBLE, 0, item);
        unsafe { (&raw mut r).cast::<HTREEITEM>().write_unaligned(item) }; // the message takes the item in the rectangle's place
        item != 0 && send(tree_h(), TVM_GETITEMRECT, 1, &mut r as *mut _ as isize) != 0
    };
    if found { POINT { x: r.left, y: r.bottom } } else { POINT { x: 0, y: 0 } }
}

/// Puts the full path of the selected key on the clipboard, through the path field.
pub(super) fn copy_name() {
    let (item, path) = current();
    if item != 0 {
        let field = PATH.get() as HWND;
        set_text(field, &path); // a search shows its progress there
        send(field, EM_SETSEL, 0, -1);
        send(field, WM_COPY, 0, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::commands;

    #[test]
    fn the_menu_fits_what_was_clicked() {
        let key = commands(false, false, r"HKEY_CURRENT_USER\Software\WinRust");
        assert!([11, 12, 19, 25].iter().all(|id| key.contains(id)) && !key.contains(&10));
        for top in ["HKEY_CURRENT_USER", r"HKEY_CURRENT_USER\Software"] {
            let top = commands(false, true, top);
            assert!(top.contains(&12) && !top.contains(&11) && !top.contains(&19));
        }
        assert_eq!(commands(true, true, "HKEY_CURRENT_USER"), [10, 0, 11, 19]);
        assert!(commands(true, false, "HKEY_CURRENT_USER").contains(&13) && !commands(true, false, "HKEY_CURRENT_USER").contains(&11));
    }
}
