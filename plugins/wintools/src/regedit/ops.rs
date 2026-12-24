use super::value::{Key, kind, open, parse, show, split, units};
use super::{SHOWN, current, list_h, path_of, show_values, tree_h};
use crate::gui::*;
use std::os::windows::process::CommandExt;
use std::ptr::{null, null_mut};
use windows_sys::Win32::System::Registry::*;
use winrust_common::{t, tf};

pub(super) fn reg_exe(args: &[&std::ffi::OsStr]) -> bool {
    std::process::Command::new("reg.exe").args(args).creation_flags(0x0800_0000).output().is_ok_and(|o| o.status.success())
}

pub(super) fn export(h: HWND) {
    let (item, path) = current();
    if item == 0 {
        return;
    }
    let Some(mut file) = save_file(h, "", "*.reg|*.reg|") else { return };
    if file.extension().is_none() {
        file.set_extension("reg");
    }
    if !reg_exe(&["export".as_ref(), path.as_ref(), file.as_os_str(), "/y".as_ref()]) {
        info(h, t!("Не удалось экспортировать", "Export failed", tw: "匯出失敗", uk: "Не вдалося експортувати", es: "Error al exportar"));
    }
}

pub(super) fn import(h: HWND) {
    let Some(file) = open_file(h, "*.reg|*.reg|") else { return };
    let ask = tf!("Добавить в реестр содержимое файла? Он может изменить что угодно.\n{}", "Add this file to the registry? It can change anything.\n{}", tw: "要將此檔案的內容新增至登錄檔嗎？它可能會變更系統中的任何設定。\n{}", uk: "Додати до реєстру вміст файлу? Він може змінити будь-що.\n{}", es: "¿Añadir este archivo al Registro? Puede cambiarlo todo.\n{}", file.display());
    if !confirm(h, &ask) {
        return;
    }
    if reg_exe(&["import".as_ref(), file.as_os_str()]) {
        info(h, t!("Импортировано", "Imported", tw: "已匯入", uk: "Імпортовано", es: "Importado"));
        show_values();
    } else {
        info(h, t!("Не удалось импортировать (для HKLM нужен администратор)", "Import failed (HKLM needs administrator)", tw: "匯入失敗 (HKLM 需要系統管理員權限)", uk: "Не вдалося імпортувати (для HKLM потрібні права адміністратора)", es: "Error al importar (HKLM necesita administrador)"));
    }
}

pub(super) fn rename(h: HWND) {
    let (item, path) = current();
    if item == 0 {
        return;
    }
    if unsafe { GetFocus() } == list_h() {
        let Some((old, ty, data)) = selected(list_h()).and_then(|i| SHOWN.with_borrow(|v| v.get(i).cloned())) else { return };
        let Some(new) = prompt(h, t!("Новое имя значения", "New value name", tw: "新值名稱", uk: "Нова назва значення", es: "Nombre del nuevo valor"), &old).filter(|n| !n.eq_ignore_ascii_case(&old)) else { return };
        if SHOWN.with_borrow(|v| v.iter().any(|v| v.0.eq_ignore_ascii_case(&new))) {
            return info(h, t!("Такое значение уже есть", "That value already exists", tw: "該值已存在", uk: "Таке значення вже існує", es: "Ese valor ya existe"));
        }
        if !backup(h, &path) {
            return;
        }
        // the old one goes only after the new one is written
        let done = open(&path, KEY_SET_VALUE).map(|k| unsafe {
            match RegSetValueExW(k.0, w(&new).as_ptr(), 0, ty, data.as_ptr(), data.len() as u32) {
                0 => RegDeleteValueW(k.0, w(&old).as_ptr()),
                e => e,
            }
        });
        match done {
            Ok(0) => show_values(),
            Ok(e) | Err(e) => os_error(h, &path, e),
        }
        return;
    }
    let Some((parent, old)) = path.rsplit_once('\\').filter(|_| path.matches('\\').count() >= 2) else {
        return info(h, t!("Этот раздел переименовывать нельзя", "This key cannot be renamed", tw: "無法重新命名此機碼", uk: "Цей розділ не можна перейменовувати", es: "Esta clave no se puede cambiar de nombre"));
    };
    let Some(new) = prompt(h, t!("Новое имя раздела", "New key name", tw: "新機碼名稱", uk: "Нова назва розділу", es: "Nuevo nombre de clave"), old).filter(|n| !n.is_empty() && !n.contains('\\') && n != old) else { return };
    if !backup(h, &path) {
        return;
    }
    match open(parent, KEY_WRITE).map(|k| unsafe { RegRenameKey(k.0, w(old).as_ptr(), w(&new).as_ptr()) }) {
        Ok(0) => {
            let mut text = w(&new);
            let mut it: TVITEMW = unsafe { std::mem::zeroed() };
            (it.mask, it.hItem, it.pszText) = (TVIF_TEXT, item, text.as_mut_ptr());
            send(tree_h(), TVM_SETITEMW, 0, &it as *const _ as isize);
            show_values();
        }
        Ok(e) | Err(e) => os_error(h, &path, e),
    }
}

pub(super) fn set_value(h: HWND, path: &str, name: &str, ty: u32, data: &[u8]) {
    let r = open(path, KEY_SET_VALUE).map(|k| unsafe { RegSetValueExW(k.0, w(name).as_ptr(), 0, ty, data.as_ptr(), data.len() as u32) });
    match r {
        Ok(0) => show_values(),
        Ok(e) | Err(e) => os_error(h, path, e),
    }
}

pub(super) fn edit_value(h: HWND) {
    let (_, path) = current();
    let Some((name, ty, data)) = selected(list_h()).and_then(|i| SHOWN.with_borrow(|v| v.get(i).cloned())) else { return };
    let title = format!("{} ({})", if name.is_empty() { "@" } else { &name }, kind(ty));
    // `|` separates the lines in the box: saving a line that holds one would cut it in two
    if ty == 7 && String::from_utf16_lossy(&units(&data)).contains('|') {
        return info(h, t!("В строках есть знак |, здесь это значение не изменить без порчи", "A line holds a | character: editing it here would break the value", tw: "其中一行包含「|」字元：在此編輯會損毀該登錄值", uk: "У рядках є символ |: редагування тут зіпсує значення", es: "Una línea contiene el carácter |: editarla aquí rompería el valor"));
    }
    let Some(s) = prompt(h, &title, &show(ty, &data)) else { return };
    match parse(ty, &s) {
        Some(d) => set_value(h, &path, &name, ty, &d),
        None => info(h, t!("Не похоже на значение этого типа", "That is not a value of this type", tw: "此內容不符合該類型的格式", uk: "Не схоже на значення цього типу", es: "Ese no es un valor de este tipo")),
    }
}

pub(super) fn new_value(h: HWND, ty: u32) {
    let (item, path) = current();
    if item == 0 {
        return;
    }
    let Some(name) = prompt(h, t!("Имя нового значения", "New value name", tw: "新值名稱", uk: "Назва нового значення", es: "Nombre del nuevo valor"), "") else { return };
    // never overwrite by accident
    if SHOWN.with_borrow(|v| v.iter().any(|v| v.0.eq_ignore_ascii_case(&name))) {
        return info(h, t!("Такое значение уже есть", "That value already exists", tw: "該值已存在", uk: "Таке значення вже існує", es: "Ese valor ya existe"));
    }
    let empty = match ty {
        4 => vec![0; 4],
        11 => vec![0; 8],
        3 => vec![],
        _ => vec![0; 2],
    };
    set_value(h, &path, &name, ty, &empty);
}

/// `reg export` of the key before anything in it is deleted. false = no backup, so do not delete.
pub(super) fn backup(h: HWND, path: &str) -> bool {
    let Some(dir) = std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join(r"WinRust\regedit-backups")) else { return false };
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let file = dir.join(format!("{stamp}.reg"));
    let ok = std::fs::create_dir_all(&dir).is_ok()
        && std::process::Command::new("reg.exe")
            .args(["export", path])
            .arg(&file)
            .arg("/y")
            .creation_flags(0x0800_0000)
            .output()
            .is_ok_and(|o| o.status.success());
    if !ok {
        info(h, t!("Не удалось сохранить копию, ничего не удалено", "Could not save a backup, nothing was deleted", tw: "無法儲存備份，未刪除任何項目", uk: "Не вдалося зберегти копію, нічого не видалено", es: "No se pudo guardar una copia de seguridad, no se eliminó nada"));
    }
    ok
}

pub(super) fn delete(h: HWND) {
    let (item, path) = current();
    if item == 0 {
        return;
    }
    if unsafe { GetFocus() } == list_h() {
        let Some(name) = selected(list_h()).and_then(|i| SHOWN.with_borrow(|v| v.get(i).map(|v| v.0.clone()))) else { return };
        if confirm(h, &tf!("Удалить значение «{name}»?", "Delete the value '{name}'?", tw: "要刪除值「{name}」嗎？", uk: "Видалити значення «{name}»?", es: "¿Eliminar el valor «{name}»?")) && backup(h, &path) {
            match open(&path, KEY_SET_VALUE).map(|k| unsafe { RegDeleteValueW(k.0, w(&name).as_ptr()) }) {
                Ok(0) => show_values(),
                Ok(e) | Err(e) => os_error(h, &path, e),
            }
        }
        return;
    }
    // roots and their first level (SOFTWARE, SYSTEM...) are never deleted
    if path.matches('\\').count() < 2 {
        return info(h, t!("Этот раздел удалять нельзя", "This key cannot be deleted", tw: "無法刪除此機碼", uk: "Цей розділ не можна видаляти", es: "Esta clave no se puede eliminar"));
    }
    if confirm(h, &tf!("Удалить раздел со всем содержимым?\n{path}", "Delete the key and everything in it?\n{path}", tw: "要刪除此機碼及其所有內容嗎？\n{path}", uk: "Видалити розділ з усім вмістом?\n{path}", es: "¿Eliminar la clave y todo lo que contiene?\n{path}")) && backup(h, &path) {
        let Some((root, sub)) = split(&path) else { return };
        match unsafe { RegDeleteTreeW(root, sub.as_ptr()) } {
            // RegDeleteTreeW leaves the key itself on some builds
            0 => {
                unsafe { RegDeleteKeyW(root, sub.as_ptr()) };
                send(tree_h(), TVM_DELETEITEM, 0, item);
            }
            e => os_error(h, &path, e),
        }
    }
}

pub(super) fn new_key(h: HWND) {
    let (item, path) = current();
    if item == 0 {
        return;
    }
    let Some(name) = prompt(h, t!("Имя нового раздела", "New key name", tw: "新機碼名稱", uk: "Назва нового розділу", es: "Nuevo nombre de clave"), "") else { return };
    if name.is_empty() || name.contains('\\') {
        return;
    }
    let r = open(&path, KEY_CREATE_SUB_KEY).and_then(|k| {
        let (mut new, mut how) = (null_mut(), 0);
        let e = unsafe { RegCreateKeyExW(k.0, w(&name).as_ptr(), 0, null(), 0, KEY_READ, null(), &mut new, &mut how) };
        if e != 0 {
            return Err(e);
        }
        drop(Key(new));
        Ok(how == REG_CREATED_NEW_KEY)
    });
    match r {
        Ok(true) => {
            expand(tree_h(), item);
            // an unfilled node filled itself with the new key on expand
            let mut c = tree_next(tree_h(), TVGN_CHILD, item);
            while c != 0 && !path_of(c).ends_with(&format!("\\{name}")) {
                c = tree_next(tree_h(), TVGN_NEXT, c);
            }
            if c == 0 {
                node(tree_h(), item, &name, 0, true);
                expand(tree_h(), item);
            }
        }
        Ok(false) => info(h, t!("Такой раздел уже есть", "That key already exists", tw: "該機碼已存在", uk: "Такий розділ уже існує", es: "Esa clave ya existe")),
        Err(e) => os_error(h, &path, e),
    }
}

