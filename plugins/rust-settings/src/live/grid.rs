//! rust-settings: the wallpapers as a grid of pictures.
use super::Video;
use crate::*;

/// Thumbnails in a line, and how many are shown before "show all".
pub(crate) const PER_LINE: usize = 4;
const FIRST: usize = PER_LINE * 2;
static ALL_WALLS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn toggle_all() {
    ALL_WALLS.fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
}

/// Wallpapers as a grid of pictures: two lines of them, the rest behind one row.
pub(super) fn grid(rows: &mut Vec<Row>, list: Vec<Video>) {
    let (total, all) = (list.len(), ALL_WALLS.load(std::sync::atomic::Ordering::Relaxed));
    for line in list.chunks(PER_LINE).take(if all { usize::MAX } else { FIRST / PER_LINE }) {
        rows.extend([Row::Walls(line.to_vec(), 0), Row::Walls(line.to_vec(), 1)]);
    }
    if total > FIRST {
        let text = if all {
            t!("Свернуть", "Show less", ja: "折りたたむ", pt: "Mostrar menos", zh: "收起", es: "Mostrar menos", de: "Weniger anzeigen", fr: "Réduire", tr: "Daha az göster", tw: "收合", ko: "간략히 보기", uk: "Згорнути").to_string()
        } else {
            tf!("Показать все ({})", "Show all ({})", ja: "すべて表示 ({})", pt: "Mostrar todos ({})", zh: "全部显示（{}）", es: "Mostrar todos ({})", de: "Alle anzeigen ({})", fr: "Tout afficher ({})", tr: "Tümünü göster ({})", tw: "顯示全部（{}）", ko: "모두 보기 ({})", uk: "Показати всі ({})", total)
        };
        rows.push(Row::Item(text, String::new(), Cmd::MoreWalls));
    }
}
