use super::{draw::*, lang::*, layout::*, paint_pages, state::*};
use crate::*;

pub(crate) unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rc: RECT = zeroed();
    GetClientRect(hwnd, &mut rc);
    let (cw, ch) = (rc.right, rc.bottom);
    let mem = CreateCompatibleDC(hdc);
    let bmp = CreateCompatibleBitmap(hdc, cw, ch);
    let ob = SelectObject(mem, bmp);
    let s = scale();
    let bgb = CreateSolidBrush(BG);
    FillRect(mem, &rc, bgb);
    DeleteObject(bgb);
    let mut g = null_mut::<GpGraphics>();
    GdipCreateFromHDC(mem, &mut g);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let ui = Ui { dc: mem, g, s };
    let w = cw as f32 / s;
    let hover = HOVER.get();
    let hot = |id: usize| hover == Some(id);
    let icons = winrust_common::style::icon_face();
    let hair = 1.0 / s;
    let page = PAGE.get();
    let mode = INSTALL_MODE.get();

    // header: the name on the left, the language on the right, the accent line under it
    ui.shape([0.0, 0.0, w, HEAD_H], 0.0, argb(HEAD, 255));
    ui.shape([0.0, HEAD_H, w, HEAD_H + 3.0], 0.0, argb(ACCENT, 255));
    let mark = [PAD - 6.0, 19.0, PAD + 20.0, 45.0];
    ui.round(mark, 3.0, ACCENT, ACCENT);
    ui.text("W", mark, 16.0, 800, ON_ACCENT, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    ui.text("WinRust", [PAD + 32.0, 0.0, X1, HEAD_H], 20.0, 700, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    let tw = ui.width("WinRust", 20.0, 700);
    ui.text(t!("Установка", "Setup", ja: "セットアップ", pt: "Instalação", zh: "安装程序", es: "Instalación", fr: "Installation", tr: "Kurulum", tw: "安裝程式", ko: "설치", uk: "Установлення"), [PAD + 40.0 + tw, 0.0, X1 - 140.0, HEAD_H], 16.0, 300, DIM, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    let lb = lang_box(w);
    let open = LANG_OPEN.get().is_some();
    ui.round(lb, 3.0, if hot(ID_LANG) || open { rgb(40, 40, 40) } else { HEAD }, if open { ACCENT } else { rgb(70, 70, 70) });
    ui.text(i18n::lang().name(), [lb[0] + 10.0, lb[1], lb[2] - 26.0, lb[3]], 13.0, 400, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    ui.text_in(if open { "\u{E70E}" } else { "\u{E70D}" }, [lb[2] - 22.0, lb[1], lb[2] - 8.0, lb[3]], 9.0, 400, DIM, DT_RIGHT | DT_SINGLELINE | DT_VCENTER, icons);

    // the steps on the left: the current one lit, the done ones ticked
    ui.shape([0.0, HEAD_H + 3.0, SIDE_W, WIN_H + 1.0], 0.0, argb(SIDE, 255));
    let steps_names = [
        t!("Параметры", "Options", ja: "オプション", pt: "Opções", zh: "选项", es: "Opciones", de: "Optionen", tr: "Seçenekler", tw: "選項", ko: "옵션", uk: "Параметри"),
        t!("Компоненты", "Components", ja: "コンポーネント", pt: "Componentes", zh: "组件", es: "Componentes", de: "Komponenten", fr: "Composants", tr: "Bileşenler", tw: "元件", ko: "구성 요소", uk: "Компоненти"),
        t!("Установка", "Installing", ja: "インストール", pt: "Instalação", zh: "安装", es: "Instalando", de: "Installation", fr: "Installation en cours", tr: "Yükleniyor", tw: "正在安裝", ko: "설치 중", uk: "Установлення"),
        t!("Готово", "Finish", ja: "完了", pt: "Concluir", zh: "完成", es: "Finalizar", de: "Fertig", fr: "Terminé", tr: "Bitti", tw: "完成", ko: "완료", uk: "Готово"),
    ];
    for (k, label) in steps_names.iter().enumerate() {
        let y = 100.0 + k as f32 * 46.0;
        let cur = k as u8 == page;
        // Express picks the components itself: that step counts as done once it is past
        let done = (k as u8) < page;
        if cur {
            ui.shape([0.0, y, 4.0, y + 38.0], 0.0, argb(ACCENT, 255));
            ui.shape([4.0, y, SIDE_W, y + 38.0], 0.0, argb(rgb(34, 34, 34), 255));
        }
        let c = [22.0, y + 8.0, 44.0, y + 30.0];
        if done {
            ui.round(c, 11.0, ACCENT, ACCENT);
            ui.text_in("\u{E73E}", c, 10.0, 700, ON_ACCENT, DT_CENTER | DT_VCENTER | DT_SINGLELINE, icons);
        } else {
            let line = if cur { ACCENT } else { rgb(80, 80, 80) };
            ui.round(c, 11.0, SIDE, line);
            ui.text(&(k + 1).to_string(), c, 11.0, 600, if cur { TEXT } else { DIM }, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        let fg = if cur { TEXT } else if done { lerp(TEXT, DIM, 0.3) } else { DIM };
        ui.text(label, [56.0, y, SIDE_W - 8.0, y + 38.0], 13.5, if cur { 600 } else { 400 }, fg, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    }
    if let Some(v) = update::NEWER.lock().unwrap().clone() {
        let t = tf!("Новая версия {} ›", "New version {} ›", ja: "新しいバージョン {} ›", pt: "Nova versão {} ›", zh: "新版本 {} ›", es: "Nueva versión {} ›", de: "Neue Version {} ›", fr: "Nouvelle version {} ›", tr: "Yeni sürüm {} kapıda ›", tw: "新版本 {} ›", uk: "Нова версія {} ›", v);
        ui.text(&t, update_box(w), 12.0, 600, if hot(ID_UPDATE) { TEXT } else { ACCENT }, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    }
    ui.text(update::current(), [20.0, WIN_H - 48.0, SIDE_W - 12.0, WIN_H - 24.0], 12.0, 400, lerp(DIM, SIDE, 0.25), DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    ui.shape([SIDE_W, FOOT_Y, w, FOOT_Y + hair], 0.0, argb(BORDER, 255));

    paint_pages::paint_page(&ui, w, page, mode, hover, icons, hair);

    // confirmation dialog over the dimmed window
    let dialog = DIALOG.with_borrow(|d| d.as_ref().map(|d| (d.title.clone(), d.text.clone(), d.ok.clone(), d.danger)));
    if let Some((title, text, ok_label, danger)) = dialog {
        ui.shape([0.0, 0.0, w, WIN_H + 1.0], 0.0, argb(0, 160));
        let (d, cancel, okb) = dialog_boxes(w);
        ui.round(d, 4.0, PANEL, BORDER);
        ui.shape([d[0], d[1], d[2], d[1] + 3.0], 0.0, argb(if danger { BAD } else { ACCENT }, 255));
        ui.text(&title, [d[0] + 24.0, d[1] + 22.0, d[2] - 24.0, d[1] + 50.0], 16.0, 600, TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        ui.text(&text, [d[0] + 24.0, d[1] + 60.0, d[2] - 24.0, cancel[1] - 14.0], 12.5, 400, DIM, DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);
        button(&ui, cancel, t!("Отмена", "Cancel", ja: "キャンセル", pt: "Cancelar", zh: "取消", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", tw: "取消", uk: "Скасувати"), 1, hot(ID_CANCEL));
        button(&ui, okb, &ok_label, if danger { 2 } else { 0 }, hot(ID_OK));
    }

    // settings panel of a plugin (topbar: the OneDrive icon)
    if let Some(i) = SETTINGS.get() {
        ui.shape([0.0, 0.0, w, WIN_H + 1.0], 0.0, argb(0, 160));
        let (d, _, closeb) = settings_boxes(w);
        ui.round(d, 4.0, PANEL, BORDER);
        ui.shape([d[0], d[1], d[2], d[1] + 3.0], 0.0, argb(ACCENT, 255));
        ui.text(&tf!("Настройки: {}", "{} settings", ja: "{} の設定", pt: "Configurações de {}", zh: "{} 设置", es: "Configuración de {}", de: "{}-Einstellungen", fr: "Paramètres de {}", tr: "{} ayarları", tw: "{} 設定", uk: "Налаштування: {}", PLUGINS[i].title.get()), [d[0] + 24.0, d[1] + 22.0, d[2] - 24.0, d[1] + 50.0], 16.0, 600, TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        let group = [d[0] + 24.0, d[1] + 72.0, d[2] - 24.0, d[1] + 72.0 + 64.0];
        let inner = rgb(56, 56, 56);
        ui.round(group, 3.0, inner, inner);
        let (sw, t) = (switch_box(w), group[1]);
        ui.text(t!("Скрыть значок OneDrive", "Hide the OneDrive icon", ja: "OneDrive アイコンを隠す", pt: "Ocultar o ícone do OneDrive", zh: "隐藏 OneDrive 图标", es: "Ocultar el ícono de OneDrive", de: "OneDrive-Symbol ausblenden", fr: "Masquer l’icône OneDrive", tr: "OneDrive simgesini gizle", tw: "隱藏 OneDrive 圖示", uk: "Приховати значок OneDrive"), [group[0] + 16.0, t + 12.0, sw[0] - 12.0, t + 32.0], 14.0, 500, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
        ui.text(t!("Синхронизация продолжает работать", "Sync keeps working", ja: "同期は引き続き動作します", pt: "A sincronização continua funcionando", zh: "同步功能仍可正常使用", es: "La sincronización sigue funcionando", de: "Die Synchronisierung läuft weiter", fr: "La synchronisation continue de fonctionner", tr: "Eşitleme çalışmaya devam eder", tw: "同步處理功能仍可正常運作", uk: "Синхронізація продовжує працювати"), [group[0] + 16.0, t + 32.0, sw[0] - 12.0, t + 52.0], 12.0, 400, DIM, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        switch(&ui, sw, od_hidden(), false);
        button(&ui, closeb, t!("Готово", "Done", ja: "完了", pt: "Concluído", zh: "完成", es: "Listo", de: "Fertig", fr: "Terminé", tr: "Tamamlandı", tw: "完成", uk: "Готово"), 0, hot(ID_CANCEL));
    }

    GdipDeleteGraphics(g);
    BitBlt(hdc, 0, 0, cw, ch, mem, 0, 0, SRCCOPY);
    SelectObject(mem, ob);
    DeleteObject(bmp);
    DeleteDC(mem);
    EndPaint(hwnd, &ps);
}
