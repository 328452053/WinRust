//! The path above the tree is a field: Enter opens the typed or pasted key, Esc puts the current path back.
use super::{
    BUSY, PATH, current, go_to,
    value::{ROOTS, open},
};
use crate::gui::*;
use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows_sys::Win32::System::Registry::KEY_QUERY_VALUE;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use winrust_common::tf;

const SHORT: [&str; 5] = ["HKCR", "HKCU", "HKLM", "HKU", "HKCC"]; // in the order of ROOTS

fn root(name: &str) -> Option<&'static str> {
    let name = name.strip_suffix(':').unwrap_or(name); // PowerShell's HKCU:
    ROOTS.iter().zip(SHORT).find(|(long, short)| long.0.eq_ignore_ascii_case(name) || short.eq_ignore_ascii_case(name)).map(|(long, _)| long.0)
}

/// The path as the tree writes it. Takes what other programs give: short root names, `Registry::`, quotes,
/// doubled backslashes, the brackets of a .reg file and the "Computer" in front of the root.
fn full(typed: &str) -> Option<String> {
    let s = typed.trim().trim_matches('"');
    let s = s.strip_prefix('[').and_then(|s| s.strip_suffix(']')).unwrap_or(s);
    let mut parts = s.rsplit("::").next()?.split('\\').filter(|p| !p.is_empty());
    let root = root(parts.next()?).or_else(|| root(parts.next()?))?;
    Some(std::iter::once(root).chain(parts).collect::<Vec<_>>().join("\\"))
}

pub(super) fn create(parent: HWND) -> HWND {
    let edit = ctl(parent, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, 1);
    unsafe { SetWindowSubclass(edit, Some(proc), 1, 0) };
    edit
}

/// Ctrl+L, as in Windows.
pub(super) fn focus() {
    let edit = PATH.get() as HWND;
    unsafe { SetFocus(edit) };
    send(edit, EM_SETSEL, 0, -1);
}

/// Esc: gives up what was typed. The text of a running search is not ours.
pub(super) fn restore() {
    let edit = PATH.get() as HWND;
    if !BUSY.get() && unsafe { GetFocus() } == edit {
        set_text(edit, &current().1);
        send(edit, EM_SETSEL, 0, -1);
    }
}

fn enter(edit: HWND) {
    let typed = text(edit);
    if BUSY.get() || typed.trim().is_empty() {
        return;
    }
    let path = full(&typed);
    // a key that may not be read still opens the tree as far as it goes
    match path.filter(|p| !matches!(open(p, KEY_QUERY_VALUE), Err(ERROR_FILE_NOT_FOUND))) {
        Some(path) => go_to(&path, None),
        None => info(unsafe { GetParent(edit) }, &tf!("Такого раздела нет:\n{}", "There is no such key:\n{}", ar: "لا يوجد مفتاح كهذا:\n{}", ja: "このキーはありません:\n{}", pt: "Essa chave não existe:\n{}", zh: "没有此项:\n{}", tw: "沒有此機碼：\n{}", uk: "Такого розділу немає:\n{}", es: "No existe esa clave:\n{}", fr: "Cette clé n’existe pas :\n{}", de: "Diesen Schlüssel gibt es nicht:\n{}", tr: "Böyle bir anahtar yok:\n{}", typed.trim())),
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    const ENTER: usize = VK_RETURN as usize;
    match (msg, wp) {
        (WM_KEYDOWN, ENTER) => enter(h),
        (WM_CHAR, ENTER) => {} // a one-line field beeps at it
        _ => return unsafe { DefSubclassProc(h, msg, wp, lp) },
    }
    0
}

#[cfg(test)]
mod tests {
    use super::full;

    #[test]
    fn a_path_from_elsewhere_is_written_like_the_tree() {
        let run = Some(r"HKEY_CURRENT_USER\Software\Run".to_string());
        for typed in [
            r"HKEY_CURRENT_USER\Software\Run",
            r"  hkcu\Software\Run\ ",
            r"HKCU:\Software\Run",
            r"Computer\HKEY_CURRENT_USER\Software\Run",
            r"Microsoft.PowerShell.Core\Registry::HKEY_CURRENT_USER\Software\Run",
            r"[HKEY_CURRENT_USER\Software\Run]",
            r#""HKCU\\Software\\Run""#,
        ] {
            assert_eq!(full(typed), run, "{typed}");
        }
        assert_eq!(full("HKLM").as_deref(), Some("HKEY_LOCAL_MACHINE"));
        assert_eq!(full(r"HKCR\[x]").as_deref(), Some(r"HKEY_CLASSES_ROOT\[x]"));
        assert_eq!(full(r"C:\Windows"), None);
        assert_eq!(full("Software"), None);
        assert_eq!(full(""), None);
    }
}
