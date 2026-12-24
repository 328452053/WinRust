//! rust-settings: the search page. It looks through the rows every page already has in memory (built when the window starts and
//! read again when their page opens), so typing reads nothing from the system. The programs on the Apps page have that page's
//! own field; the rows of the Security sub-pages are read only there, so the search knows those by their titles.

use super::*;

/// The search button (device px), beside the layout button.
fn button(cw: i32, dpi: i32, list: bool, scroll: i32) -> RECT {
    let r = layout_toggle_rect(cw, dpi, list, scroll);
    let by = r.right - r.left + 6 * dpi / 96;
    RECT { left: r.left - by, right: r.right - by, ..r }
}

pub(super) fn over_button(a: &App, cw: i32, list: bool, x: i32, y: i32) -> bool {
    let r = button(cw, a.dpi, list, if list { 0 } else { (a.scroll as f64 * (a.dpi as f64 / 96.0)) as i32 });
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub(super) unsafe fn paint_button(mem: HDC, a: &App, t: &Theme, cw: i32, list: bool, scroll: i32) {
    unsafe {
        let r = button(cw, a.dpi, list, scroll);
        shape(mem, r, if a.find_hover { mix(t.card, t.fg, 0.12) } else { t.card }, if t.square { 0 } else { 16 * a.dpi / 96 });
        text(mem, a.fonts[5], "\u{E721}", r, if a.find_hover { t.fg } else { t.dim }, DT_CENTER);
    }
}

/// The search page is on screen and takes the arrows and Enter.
pub(super) fn active() -> bool {
    APP.with_borrow(|a| !a.home && a.page == SEARCH_PAGE && a.pending == 0)
}

/// What a row is called; None for the pictures (they are found by the header above them).
fn label(row: &Row) -> Option<&str> {
    match row {
        Row::Toggle { label, .. } | Row::Info(label, _) | Row::Progress(label, _) | Row::Cycle(label, ..) | Row::Slider(label, _) | Row::Item(label, ..) | Row::Switch(label, ..) | Row::State(label, ..) | Row::Header(label) => Some(label),
        Row::Adapter(ad, _) => Some(&ad.name),
        Row::Wifi(n, _) => Some(&n.ssid),
        Row::Menu(e) => Some(&e.name),
        Row::Optional(_, title, _) => Some(title),
        Row::Arrange(_) | Row::Styles(_) | Row::Swatches(_) | Row::Preview(_) => None,
    }
}

/// How well a row answers the words: 1 all of them are in its label, 2 the section or the page has the others, None not at all.
fn rank(words: &[&str], label: &str, section: &str, page: &str) -> Option<u8> {
    let (label, around) = (label.to_lowercase(), format!("{section} {page}").to_lowercase());
    let own = words.iter().filter(|w| label.contains(**w)).count();
    if own == words.len() {
        return Some(1);
    }
    (own > 0 && words.iter().all(|w| label.contains(w) || around.contains(w))).then_some(2)
}

/// The rows of the search page for `query` (lowercase): matching pages first, then settings, the closest ones on top.
pub(super) fn results(pages: &[Page], query: &str) -> Vec<Row> {
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return vec![Row::Info(t!("Введите название настройки", "Type the name of a setting", ja: "設定の名前を入力してください", pt: "Digite o nome de uma configuração", zh: "输入设置的名称", es: "Escribe el nombre de un ajuste", de: "Name einer Einstellung eingeben", fr: "Saisissez le nom d’un paramètre", tr: "Bir ayarın adını yazın", tw: "輸入設定的名稱", ko: "설정 이름을 입력하세요", uk: "Введіть назву параметра").into(), String::new())];
    }
    let mut hits: Vec<(u8, Row)> = vec![];
    for (i, pg) in pages.iter().enumerate().take(SEARCH_PAGE) {
        if rank(&words, &pg.title, "", "").is_some() || PAGE_KEYS[i].iter().any(|k| k.starts_with(query)) {
            hits.push((0, Row::Item(pg.title.clone(), String::new(), Cmd::Found(i, String::new(), String::new()))));
        }
        if i == SECURITY_PAGE {
            let views = security::view_titles().into_iter().filter_map(|v| Some((rank(&words, &v, "", &pg.title)?, v)));
            hits.extend(views.map(|(n, v)| (n, Row::Item(v.clone(), pg.title.clone(), Cmd::Found(i, String::new(), v)))));
        }
        if matches!(i, SECURITY_PAGE | APPS_PAGE) {
            continue;
        }
        let mut section = "";
        for row in &pg.rows {
            let Some(l) = label(row) else { continue };
            if matches!(row, Row::Header(_)) {
                section = "";
            }
            if let Some(n) = rank(&words, l, section, &pg.title) {
                let place = if section.is_empty() { pg.title.clone() } else { format!("{}  ·  {section}", pg.title) };
                hits.push((n, Row::Item(l.into(), place, Cmd::Found(i, section.into(), l.into()))));
            }
            if let Row::Header(h) = row {
                section = h;
            }
        }
    }
    hits.sort_by_key(|h| h.0); // stable: the order of the pages stays
    if hits.is_empty() {
        return vec![Row::Info(t!("Ничего не найдено", "Nothing found", ja: "見つかりません", pt: "Nada encontrado", zh: "未找到任何设置", es: "No se encontró nada", de: "Nichts gefunden", fr: "Aucun résultat", tr: "Bir şey bulunamadı", tw: "找不到任何設定", ko: "결과가 없습니다", uk: "Нічого не знайдено").into(), String::new())];
    }
    hits.into_iter().map(|h| h.1).collect()
}

/// Where the row `name` under the header `section` is; a header whose text changed meanwhile (a count in it) does not hide the row.
pub(super) fn place(rows: &[Row], section: &str, name: &str) -> Option<usize> {
    let (mut at, mut other) = ("", None);
    for (i, row) in rows.iter().enumerate() {
        if label(row) == Some(name) {
            if at == section {
                return Some(i);
            }
            other = other.or(Some(i));
        }
        if let Row::Header(h) = row {
            at = h;
        }
    }
    other
}

/// Opens the page of a result with its row in view and marked.
pub(super) unsafe fn open(hwnd: HWND, page: usize, section: String, name: String) {
    unsafe {
        goto(hwnd, page); // reads the page's rows: the found one may be at another place now
        if page == SECURITY_PAGE {
            security::open_view(&name);
            refresh_page(hwnd);
            return;
        }
        APP.with_borrow_mut(|a| {
            if let Some(i) = a.pages.get(page).and_then(|p| place(&p.rows, &section, &name)).filter(|_| !name.is_empty()) {
                a.scroll = ROW_H * (i as i32 - 1).max(0); // the row above it, often its header, shows too
                a.found = Some((section, name));
            }
        });
        home::FX.with_borrow_mut(|f| f.jump());
        clamp_scroll(hwnd, 0);
        InvalidateRect(hwnd, null(), 0);
    }
}

/// The mark on the row a result opened: the highlight and an accent line, until another page opens.
pub(super) unsafe fn paint_mark(mem: HDC, t: &Theme, r: RECT, dpi: i32) {
    let p = |v: i32| v * dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    unsafe {
        shape(mem, RECT { left: r.left + p(4), top: r.top + p(4), right: r.right - p(4), bottom: r.bottom - p(4) }, t.hover, rd(18));
        shape(mem, RECT { left: r.left + p(6), top: r.top + p(14), right: r.left + p(9), bottom: r.bottom - p(14) }, t.accent, rd(3));
    }
}

/// The scroll position (logical px) nearest to `scroll` that shows row `i` whole in a client area `ch` px high.
fn scroll_to(i: usize, scroll: i32, ch: i32) -> i32 {
    let top = ROW_H * i as i32;
    scroll.max(ROWS_TOP + top + ROW_H + 24 - ch).min(top)
}

/// Up and Down pick a result, Enter opens the picked one, or the first.
pub(super) unsafe fn key(hwnd: HWND, k: VIRTUAL_KEY) {
    unsafe {
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        let cmd = APP.with_borrow_mut(|a| {
            let rows = &a.pages.get(SEARCH_PAGE)?.rows;
            let to = match (k, a.hover) {
                (VK_UP, Some(at)) => at.saturating_sub(1),
                (VK_DOWN, Some(at)) => (at + 1).min(rows.len().saturating_sub(1)),
                (_, at) => at.unwrap_or(0),
            };
            let Row::Item(_, _, cmd) = rows.get(to)? else { return None };
            if k == VK_RETURN {
                return Some(cmd.clone());
            }
            (a.hover, a.scroll) = (Some(to), scroll_to(to, a.scroll, rc.bottom * 96 / a.dpi.max(1)));
            None
        });
        if let Some(cmd) = cmd {
            run_cmd(hwnd, "", cmd);
        }
        clamp_scroll(hwnd, 0);
        InvalidateRect(hwnd, null(), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages() -> Vec<Page> {
        let mut v: Vec<Page> = (0..PAGE_KEYS.len()).map(|i| Page { title: format!("Page{i}"), rows: vec![] }).collect();
        let info = |s: &str| Row::Info(s.into(), "value".into());
        v[0].title = "Display".into();
        v[0].rows = vec![Row::Header("Selected display".into()), info("Refresh rate"), Row::Header("Colour".into()), info("Night light")];
        v[1].rows = vec![Row::Header("Output".into()), info("Volume"), Row::Header("Input".into()), info("Volume"), info("Rate")];
        v[APPS_PAGE].rows = vec![info("Night Player")];
        v[SEARCH_PAGE].rows = vec![info("Night light")];
        v
    }

    /// The results as (label, place, page).
    fn found(q: &str) -> Vec<(String, String, usize)> {
        results(&pages(), q).into_iter().filter_map(|r| match r {
            Row::Item(l, p, Cmd::Found(i, ..)) => Some((l, p, i)),
            _ => None,
        }).collect()
    }

    #[test]
    fn a_setting_is_found_with_its_page_and_section() {
        assert_eq!(found("night"), [("Night light".to_string(), "Display  ·  Colour".to_string(), 0)]); // no programs, not itself
        assert!(found("value").is_empty(), "values are not searched");
        assert!(matches!(&results(&pages(), "nothing like it")[..], [Row::Info(..)]));
        assert!(matches!(&results(&pages(), "  ")[..], [Row::Info(..)]));
    }

    #[test]
    fn pages_come_first_and_the_closest_label_before_a_match_in_the_section() {
        let labels: Vec<_> = found("display").into_iter().map(|h| h.0).collect();
        assert_eq!(labels, ["Display", "Selected display"]);
        assert_eq!(found("wifi")[0].2, NET_PAGE); // a page's own words, whatever the language of its title
        let labels: Vec<_> = found("rate").into_iter().map(|h| h.0).collect();
        assert_eq!(labels, ["Refresh rate", "Rate"]);
        assert_eq!(rank(&["rate", "display"], "Refresh rate", "", "Display"), Some(2));
        assert_eq!(rank(&["colour", "display"], "Refresh rate", "Colour", "Display"), None); // the label has none of the words
    }

    #[test]
    fn equal_labels_are_told_apart_by_their_section() {
        let rows = &pages()[1].rows;
        assert_eq!((place(rows, "Output", "Volume"), place(rows, "Input", "Volume")), (Some(1), Some(3)));
        assert_eq!(place(rows, "Renamed", "Volume"), Some(1));
        assert_eq!((place(rows, "", "Input"), place(rows, "Input", "Gone"), place(rows, "", "")), (Some(2), None, None));
    }

    #[test]
    fn a_picked_result_is_scrolled_into_view_only_when_it_is_outside() {
        assert_eq!(scroll_to(2, 0, 620), 0);
        assert_eq!(scroll_to(20, 0, 620), ROWS_TOP + ROW_H * 21 + 24 - 620);
        assert_eq!(scroll_to(1, 500, 620), ROW_H);
        assert_eq!(scroll_to(3, 0, 50), ROW_H * 3); // a window lower than a row: its top
    }

    #[test]
    fn the_button_stands_beside_the_layout_button() {
        for dpi in [96, 144, 192] {
            for (cw, list) in [(400, false), (940, false), (940, true)] {
                let (b, t) = (button(cw * dpi / 96, dpi, list, 0), layout_toggle_rect(cw * dpi / 96, dpi, list, 0));
                assert!(b.left >= 0 && b.right < t.left && (b.top, b.bottom) == (t.top, t.bottom));
            }
        }
    }
}
