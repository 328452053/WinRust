//! Shared with the built-in bar settings and rust-explorer. Keep the existing DWORDs and defaults.
use super::sections::{ch, ch_h, sw};
use crate::*;
use winrust_common::reg;

const KEY: &str = r"HKCU\Software\WinRust\Enhancements";
const SWITCHES: [(&str, bool); 8] = [
    ("BlockF1", false),
    ("DragPreviews", false),
    ("SkipExtensionWarning", false),
    ("MixedBySize", false),
    ("PasteText", false),
    ("PasteImage", false),
    ("DetectFormat", true),
    ("RenamePasted", true),
];

struct Choice {
    key: &'static str,
    values: &'static [u32],
    default: usize,
}

const CHOICES: [Choice; 5] = [
    Choice { key: "IndexSizes", values: &[0, 1], default: 0 },
    Choice { key: "FolderDateMode", values: &[0, 1, 2], default: 0 },
    Choice { key: "IndexDates", values: &[0, 1], default: 0 },
    Choice { key: "FolderLimit", values: &[25, 50, 100, 200], default: 2 },
    Choice { key: "FolderCooldown", values: &[10, 30, 60, 120], default: 1 },
];

pub(crate) fn title() -> &'static str {
    t!("Модификации", "Enhancements", tw: "增強功能")
}

fn save(key: &str, value: u32) {
    if !reg::set_dword(KEY, key, value) {
        let msg = t!("Не удалось сохранить параметр", "Could not save setting", tw: "無法儲存設定");
        unsafe { MessageBoxW(std::ptr::null_mut(), wide(msg).as_ptr(), wide(title()).as_ptr(), MB_ICONERROR); }
    }
}

pub(super) fn flag(id: u8) -> Option<bool> {
    let &(key, default) = SWITCHES.get(id.checked_sub(70)? as usize)?;
    Some(reg::get_dword(KEY, key).map_or(default, |v| v != 0))
}

pub(super) fn toggle(id: u8) {
    if let Some(on) = flag(id) { save(SWITCHES[(id - 70) as usize].0, u32::from(!on)); }
}

fn selected(c: &Choice, value: Option<u32>) -> usize {
    c.values.iter().position(|&n| Some(n) == value).unwrap_or(c.default)
}

fn names(id: u8, c: &Choice) -> Vec<String> {
    match id {
        80 | 82 => vec![t!("Без Everything", "Without Everything", tw: "不使用 Everything").into(),
                        t!("С Everything", "With Everything", tw: "使用 Everything").into()],
        81 => vec![t!("Выключено", "Off", tw: "關閉").into(),
                   t!("Только отображение", "Display only", tw: "僅顯示").into(),
                   t!("Изменение даты", "Write to disk", tw: "寫入磁碟").into()],
        _ => c.values.iter().map(u32::to_string).collect(),
    }
}

pub(super) fn choices(id: u8) -> (Vec<String>, Option<usize>) {
    let c = &CHOICES[(id - 80) as usize];
    (names(id, c), Some(selected(c, reg::get_dword(KEY, c.key))))
}

pub(super) fn choose(id: u8, i: usize) {
    let c = &CHOICES[(id - 80) as usize];
    if let Some(&v) = c.values.get(i) { save(c.key, v); }
}

fn keys() -> impl Iterator<Item = &'static str> {
    SWITCHES.iter().map(|s| s.0).chain(CHOICES.iter().map(|c| c.key))
}

pub(super) fn reset() -> bool {
    let mut ok = true;
    for key in keys() { ok &= reg::delete_value(KEY, key); }
    ok
}

pub(crate) fn rows() -> Vec<Row> {
    vec![
        Row::Header(t!("Клавиатура и окна", "Keyboard and windows", tw: "鍵盤與視窗").into()),
        sw::<70>(t!("Блокировать одиночную F1", "Block F1 pressed alone", tw: "封鎖單獨按下的 F1")),
        sw::<71>(t!("Перетаскивать миниатюры окон в группе", "Drag to reorder window previews", tw: "拖曳以重新排列視窗預覽")),
        Row::Header(t!("Переименование", "Rename", tw: "重新命名").into()),
        sw::<72>(t!("Менять расширение без предупреждения", "Skip the file extension warning", tw: "略過變更副檔名的警告")),
        Row::Header(t!("Размеры папок", "Folder sizes", tw: "資料夾大小").into()),
        ch_h::<80>(t!("Расчёт размеров папок", "Folder size calculation", tw: "資料夾大小計算方式"),
            t!("Если индекс Everything недоступен, используется обычный расчёт.", "Falls back to normal calculation if Everything is unavailable.", tw: "Everything 無法使用時，會採用一般計算方式。")),
        sw::<73>(t!("Сортировать файлы и папки вместе по размеру", "Sort files and folders together by size", tw: "依大小混合排序檔案與資料夾")),
        Row::Header(t!("Даты папок", "Folder dates", tw: "資料夾日期").into()),
        ch_h::<81>(t!("Дата папки по последнему файлу", "Newest file date in subtree", tw: "子目錄中最新檔案的日期"),
            t!("Только «Изменение даты» пишет на диск. Отключение не отменяет запись.", "Only Write to disk changes timestamps. Turning it off cannot undo writes.", tw: "停用不會還原已寫入的日期。")),
        ch_h::<82>(t!("Источник дат папок", "Folder date source", tw: "資料夾日期來源"),
            t!("Для режима «С Everything» нужен доступный индекс.", "With Everything selected, dates require its index.", tw: "選用 Everything 時，日期需要其索引。")),
        ch::<83>(t!("Обрабатывать, если подпапок меньше", "Process fewer than this many folders", tw: "子資料夾數量少於此值時才處理")),
        ch::<84>(t!("Повторная проверка, с", "Recheck interval, s", tw: "重新檢查間隔（秒）")),
        Row::Header(t!("Вставка из буфера", "Paste from clipboard", tw: "從剪貼簿貼上").into()),
        sw::<74>(t!("Вставлять текст как файл UTF-8", "Paste text as a UTF-8 file", tw: "將文字貼上為 UTF-8 檔案")),
        sw::<75>(t!("Вставлять изображения как PNG", "Paste images as PNG", tw: "將圖片貼上為 PNG")),
        sw::<76>(t!("Определять формат вставленного текста", "Detect pasted text format", tw: "偵測貼上文字的格式")),
        sw::<77>(t!("Переименовывать файл сразу после вставки", "Rename after pasting", tw: "貼上後重新命名")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_round_trip_and_unknown_dates_stay_off() {
        for (i, c) in CHOICES.iter().enumerate() {
            assert_eq!(names(80 + i as u8, c).len(), c.values.len());
            assert_eq!(selected(c, None), c.default);
            assert_eq!(selected(c, Some(u32::MAX)), c.default);
            for (j, &v) in c.values.iter().enumerate() { assert_eq!(selected(c, Some(v)), j); }
        }
        assert_eq!(CHOICES.each_ref().map(|c| c.values[c.default]), [0, 0, 0, 100, 30]);
    }

    #[test]
    fn card_covers_each_setting_once() {
        let mut ids = Vec::new();
        for row in rows() {
            let item = if let Row::Hint(inner, _) = row { *inner } else { row };
            match item {
                Row::Switch(_, _, Op::BarFlag(id)) | Row::Cycle(_, _, Op::BarOpt(id)) => ids.push(id),
                Row::Header(_) => {}
                _ => panic!("unexpected row"),
            }
        }
        ids.sort_unstable();
        assert_eq!(ids, (70..=77).chain(80..=84).collect::<Vec<_>>());
        assert_eq!(keys().collect::<std::collections::HashSet<_>>().len(), ids.len());
    }
}
