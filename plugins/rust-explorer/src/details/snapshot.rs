use super::*;
use crate::ui::sc;
use std::path::Path;

/// A text field of the pane: (caption, value).
pub(super) struct Field { pub(super) cap: &'static str, pub(super) val: String }

/// What the pane shows right now.
pub(super) struct Info {
    pub(super) path: PathBuf, // for the Properties button
    pub(super) name: String,
    pub(super) fields: Vec<Field>,
    pub(super) icon: i32, // system image-list index; -1 = no icon
    pub(super) can_props: bool,
    pub(super) pic: bool, // a picture or icon file: show its own image (and resolution) instead of the type icon
}

fn type_label() -> &'static str { t!("Тип", "Type", ja: "種類", pt: "Tipo", zh: "类型", es: "Tipo", de: "Typ", fr: "Type", tr: "Tür", tw: "類型", ko: "유형", uk: "Тип") }
fn size_label() -> &'static str { t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小", es: "Tamaño", de: "Größe", fr: "Taille", tr: "Boyut", tw: "大小", ko: "크기", uk: "Розмір") }
fn resolution_label() -> &'static str { t!("Разрешение", "Resolution", ja: "解像度", pt: "Resolução", zh: "分辨率", es: "Resolución", de: "Auflösung", fr: "Résolution", tr: "Çözünürlük", tw: "解析度", ko: "해상도", uk: "Роздільна здатність") }
pub(super) fn location_label() -> &'static str { t!("Расположение", "Location", ja: "場所", pt: "Local", zh: "位置", es: "Ubicación", de: "Speicherort", fr: "Emplacement", tr: "Konum", tw: "位置", ko: "위치", uk: "Розташування") }
fn modified_label() -> &'static str { t!("Дата изменения", "Date modified", ja: "更新日時", pt: "Data de modificação", zh: "修改日期", es: "Fecha de modificación", de: "Änderungsdatum", fr: "Date de modification", tr: "Değiştirilme tarihi", tw: "修改日期", ko: "수정한 날짜", uk: "Дата змінення") }

/// "3 items selected" title when more than one row is selected.
fn selected_title(n: usize) -> String {
    tf!("Выбрано: {}", "{} items selected", ja: "{} 個の項目を選択", pt: "{} itens selecionados", zh: "已选择 {} 项", es: "{} elementos seleccionados", de: "{} Elemente ausgewählt", fr: "{} éléments sélectionnés", tr: "{} öğe seçildi", tw: "已選取 {} 個項目", ko: "{}개 항목 선택됨", uk: "Вибрано елементів: {}", n)
}

/// The folder that holds `path`, or "This PC" for a drive root (there is no parent folder above it).
pub(super) fn location_of(path: &Path) -> String {
    path.parent().filter(|p| !p.as_os_str().is_empty()).map_or_else(|| pc_label().to_string(), |p| p.to_string_lossy().into_owned())
}

/// System image-list index of `path`; an item inside a .zip takes the archive's icon.
fn info_icon(path: &PathBuf, is_dir: bool) -> i32 {
    let idx = icon_of(path, is_dir);
    if idx >= 0 { idx } else { zipx::split_zip(path).map_or(-1, |(arc, _)| icon_of(&arc, false)) }
}

/// Reads the selection and the current folder into what the pane paints. Never call with ST borrowed.
pub(super) fn snapshot() -> Info {
    let (list, dir, drive_view) = ST.with_borrow(|st| (st.list, st.dir.clone(), this_pc(&st.dir) && !ui::searching()));
    let mut sel: Vec<(String, bool, u64, u64, i32)> = vec![];
    let mut i = -1isize;
    loop {
        i = put(list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
        if i < 0 { break; }
        let row = ST.with_borrow(|st| usize::try_from(i).ok().and_then(|k| st.rows.get(k)).filter(|r| !r.hdr).map(|r| (r.name.clone(), r.dir, r.size, r.time, r.icon)));
        if let Some(r) = row { sel.push(r); }
    }
    if drive_view {
        if sel.len() == 1 {
            let root = &sel[0].0;
            let (title, kind, cap) = ui::drive_info(root).unwrap_or_else(|| (root.clone(), "", None));
            let mut fields = vec![];
            if !kind.is_empty() { fields.push(Field { cap: type_label(), val: kind.to_string() }); }
            if let Some((_, total)) = cap { fields.push(Field { cap: size_label(), val: size_text(total) }); }
            fields.push(Field { cap: location_label(), val: pc_label().to_string() });
            return Info { path: PathBuf::from(root), name: title, fields, icon: if sel[0].4 >= 0 { sel[0].4 } else { info_icon(&PathBuf::from(root), true) }, can_props: true, pic: false };
        }
        let name = if sel.is_empty() { pc_label().to_string() } else { selected_title(sel.len()) };
        return Info { path: PathBuf::from(THIS_PC), name, fields: vec![], icon: ui::stock_icon(SIID_DESKTOPPC), can_props: false, pic: false };
    }
    if sel.len() == 1 {
        let (name, is_dir, size, time, icon) = &sel[0];
        let path = dir.join(name);
        let display = shown_name(name, false);
        let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(display);
        // pictures and icons show their own image; never decode virtual (zip / portable) entries
        let pic = !*is_dir && !in_zip() && !sh::is_portable(&dir) && is_picture(&path);
        let mut fields = vec![Field { cap: type_label(), val: type_text(name, *is_dir) }];
        if pic {
            if let Some((w, h)) = preview_dims(&path) { fields.push(Field { cap: resolution_label(), val: format!("{w} × {h}") }); }
        }
        if (!*is_dir || *size > 0) && *size != SIZE_UNKNOWN { fields.push(Field { cap: size_label(), val: size_text(*size) }); }
        fields.push(Field { cap: location_label(), val: location_of(&path) });
        let date = date_text(*time);
        if !date.is_empty() { fields.push(Field { cap: modified_label(), val: date }); }
        return Info {
            path: path.clone(),
            name: file,
            fields,
            icon: if *icon >= 0 { *icon } else { info_icon(&path, *is_dir) },
            can_props: name != BIN && !in_zip() && !sh::is_portable(&dir),
            pic,
        };
    }
    if sel.len() > 1 {
        let total: u64 = sel.iter().filter(|r| !r.1).map(|r| r.2).sum();
        let first = dir.join(&sel[0].0);
        let mut fields = vec![];
        if total > 0 { fields.push(Field { cap: size_label(), val: size_text(total) }); }
        return Info {
            path: dir,
            name: selected_title(sel.len()),
            fields,
            icon: if sel[0].4 >= 0 { sel[0].4 } else { info_icon(&first, sel[0].1) },
            can_props: false,
            pic: false,
        };
    }
    // nothing selected: the current folder itself
    if this_pc(&dir) {
        return Info { path: dir, name: pc_label().to_string(), fields: vec![], icon: ui::stock_icon(SIID_DESKTOPPC), can_props: false, pic: false };
    }
    let name = label(&dir);
    let zip_or_portable = in_zip() || sh::is_portable(&dir);
    let mut fields = vec![Field { cap: type_label(), val: type_text(&dir.to_string_lossy(), true) }];
    fields.push(Field { cap: location_label(), val: location_of(&dir) });
    if !zip_or_portable && !dir.to_string_lossy().starts_with(r"\\") {
        let date = fs::metadata(&dir).map(|m| date_text(m.last_write_time())).unwrap_or_default();
        if !date.is_empty() { fields.push(Field { cap: modified_label(), val: date }); }
    }
    Info { path: dir.clone(), name, fields, icon: info_icon(&dir, true), can_props: !zip_or_portable, pic: false }
}

/// The Properties button: a fixed-width button at the bottom left, whatever the pane width.
pub(super) fn btn_rect(cr: RECT) -> RECT {
    let pad = sc(16);
    let bh = sc(32);
    let top = (cr.bottom - pad - bh).max(pad);
    let right = (pad + sc(BTN_W_DIP)).min(cr.right - pad);
    RECT { left: pad, top, right, bottom: top + bh }
}

/// The built-in HBITMAP of image-list icon `icon` at `px` pixels (cached for the one shown, uncached in desk_icons).
unsafe fn icon_bmp(icon: i32, px: i32) -> HBITMAP {
    if icon < 0 { return ptr::null_mut(); }
    let hit = ICON.with_borrow(|c| c.as_ref().filter(|c| c.0 == icon && c.1 == px).map(|c| c.2));
    if let Some(b) = hit { return b as HBITMAP; }
    let b = desk_icons::icon_hbitmap(icon, px) as isize;
    ICON.with_borrow_mut(|c| {
        if let Some((_, _, old)) = c.take() { if old != 0 { DeleteObject(old as HGDIOBJ); } }
        *c = Some((icon, px, b));
    });
    b as HBITMAP
}

/// Draws the item's type icon into the `px` square at (x, y).
pub(super) unsafe fn paint_icon(dc: HDC, icon: i32, x: i32, y: i32, px: i32) {
    let ib = icon_bmp(icon, px);
    if ib.is_null() { return; }
    let src = CreateCompatibleDC(dc);
    let o = SelectObject(src, ib as _);
    AlphaBlend(dc, x, y, px, px, src, 0, 0, px, px, BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 });
    SelectObject(src, o);
    DeleteDC(src);
}

/// Draws a preview bitmap (the picture's content) fitted and centered in the `bw` × `bh` box at (x, y), scaled down
/// if needed.
pub(super) unsafe fn paint_image(dc: HDC, bmp: HBITMAP, x: i32, y: i32, bw: i32, bh: i32) {
    let mut bm: BITMAP = std::mem::zeroed();
    if GetObjectW(bmp as _, size_of::<BITMAP>() as i32, &mut bm as *mut _ as _) == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 { return; }
    let (w, h) = (bm.bmWidth, bm.bmHeight);
    let s = (bw as f32 / w as f32).min(bh as f32 / h as f32).min(1.0);
    let (dw, dh) = (((w as f32 * s).round() as i32).max(1), ((h as f32 * s).round() as i32).max(1));
    let src = CreateCompatibleDC(dc);
    let o = SelectObject(src, bmp as _);
    AlphaBlend(dc, x + (bw - dw) / 2, y + (bh - dh) / 2, dw, dh, src, 0, 0, w, h, BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 });
    SelectObject(src, o);
    DeleteDC(src);
}

pub(super) fn inside(r: &RECT, x: i32, y: i32) -> bool { x >= r.left && x < r.right && y >= r.top && y < r.bottom }
