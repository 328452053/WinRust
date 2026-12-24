use super::{draw::*, layout::*, state::*};
use crate::*;

pub(super) unsafe fn paint_page(ui: &Ui, w: f32, page: u8, mode: usize, hover: Option<usize>, icons: &str, hair: f32) {
    let hot = |id: usize| hover == Some(id);
    let n = PLUGINS.len();
    let n_inst = rows().filter(|&i| INSTALLED[i].load(Relaxed)).count();
    match page {
        0 => {
            let sub = if n_inst == 0 {
                t!("Выберите, как установить WinRust.", "Choose how to install WinRust.", ja: "WinRust のインストール方法を選んでください。", pt: "Escolha como instalar a WinRust.", zh: "请选择 WinRust 的安装方式。", es: "Elige cómo instalar WinRust.", de: "Wählen Sie, wie WinRust installiert werden soll.", fr: "Choisissez comment installer WinRust.", tr: "WinRust'u nasıl kuralım? Direksiyon sende.", tw: "請選擇 WinRust 的安裝方式。", ko: "WinRust 설치 방법을 선택하세요.", uk: "Виберіть, як установити WinRust.").to_string()
            } else {
                tf!("Установлено компонентов: {}. Выберите, что сделать.", "{} components installed. Choose what to do.", ja: "インストール済みのコンポーネント: {} 個。操作を選んでください。", pt: "{} componentes instalados. Escolha o que fazer.", zh: "已安装 {} 个组件。请选择要执行的操作。", es: "{} componentes instalados. Elige qué hacer.", de: "{} Komponenten installiert. Wählen Sie, was Sie tun möchten.", fr: "{} composants installés. Choisissez l’action à effectuer.", tr: "{} bileşen yüklü. Şimdi ne yapalım?", tw: "已安裝 {} 個元件。請選擇要執行的動作。", uk: "Установлено компонентів: {}. Виберіть, що робити.", n_inst)
            };
            title(ui, t!("Параметры установки", "Installation options", ja: "インストール オプション", pt: "Opções de instalação", zh: "安装选项", es: "Opciones de instalación", de: "Installationsoptionen", fr: "Options d’installation", tr: "Kurulum seçenekleri", tw: "安裝選項", ko: "설치 옵션", uk: "Параметри встановлення"), &sub);
            // the system check
            let admin = winrust_common::proc::elevated();
            let checks = [
                (admin, if admin { t!("Права администратора есть", "Running as administrator", ja: "管理者として実行中", pt: "Executando como administrador", zh: "正以管理员身份运行", es: "Ejecutándose como administrador", de: "Als Administrator ausgeführt", fr: "Exécution en tant qu’administrateur", tr: "Yönetici olarak çalışıyor", tw: "正以系統管理員身分執行", ko: "관리자 권한으로 실행 중", uk: "Права адміністратора є") } else { t!("Нет прав администратора: запустите от имени администратора", "Not an administrator: run the installer as administrator", ja: "管理者ではありません: 管理者として実行してください", pt: "Sem direitos de administrador: execute como administrador", zh: "没有管理员权限：请以管理员身份运行", es: "Sin permisos de administrador: ejecuta el instalador como administrador", de: "Kein Administrator: Starten Sie das Setup als Administrator", fr: "Vous n’êtes pas administrateur : relancez l’installeur en tant qu’administrateur", tr: "Yönetici izni yok: kurucuyu yönetici olarak aç", tw: "沒有系統管理員權限：請以系統管理員身分執行安裝程式", ko: "관리자 권한이 없습니다. 설치 프로그램을 관리자 권한으로 실행하세요.", uk: "Немає прав адміністратора: запустіть від імені адміністратора") }),
                (true, t!("Точка восстановления создаётся, если включена защита системы", "A restore point is made if System Protection is on", ja: "システムの保護が有効なら復元ポイントを作成します", pt: "Um ponto de restauração é criado se a Proteção do Sistema estiver ativa", zh: "如果已开启系统保护，将创建还原点", es: "Se crea un punto de restauración si la Protección del sistema está activada", de: "Ein Wiederherstellungspunkt wird erstellt, wenn der Systemschutz aktiviert ist", fr: "Un point de restauration sera créé si la protection du système est activée", tr: "Sistem Koruması açıksa geri yükleme noktası oluşturulur", tw: "如果已開啟系統保護，將會建立還原點", ko: "시스템 보호가 켜져 있으면 복원 지점을 만듭니다.", uk: "Точка відновлення створюється, якщо ввімкнено захист системи")),
            ];
            for (k, (ok, text)) in checks.iter().enumerate() {
                let y = 156.0 + k as f32 * 22.0;
                ui.text_in(if *ok { "\u{E73E}" } else { "\u{E711}" }, [X0, y, X0 + 16.0, y + 20.0], 11.0, 700, if *ok { ACCENT } else { BAD }, DT_LEFT | DT_SINGLELINE | DT_VCENTER, icons);
                ui.text(text, [X0 + 22.0, y, X1, y + 20.0], 12.5, 400, DIM, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
            }
            let (adds, all_there) = safe_steps();
            let cards = [
                (
                    t!("Рекомендуемая", "Recommended", ja: "推奨", pt: "Recomendada", zh: "推荐", es: "Recomendado", tw: "建議", uk: "Рекомендована"),
                    if all_there {
                        t!("Анализ диска, просмотр фото и параметры уже стоят. Остальное выбирается ниже.", "Disk analysis, the photo viewer and Settings are already installed. Pick anything else below.", ja: "ディスク分析、フォト ビューアー、設定はインストール済みです。ほかのものは下で選べます。", pt: "Análise de disco, visualizador de fotos e Configurações já estão instalados. Escolha o resto abaixo.", zh: "磁盘分析、图片查看器和设置都已安装。其他组件请在下方选择。", es: "El análisis de disco, el visor de fotos y Configuración ya están instalados. Elija cualquier otra cosa abajo.", tw: "磁碟分析、相片檢視器與設定均已安裝。其他元件請在下方選擇。", uk: "Аналіз диска, перегляд фото й параметри вже встановлено. Решту вибирайте нижче.").to_string()
                    } else {
                        tf!("Установит: {}. Ничего в Windows не заменяется и не удаляется.", "Installs {}. Nothing in Windows is replaced or removed.", ja: "インストールするもの: {}。Windows のものは何も置き換えず、削除もしません。", pt: "Instala: {}. Nada no Windows é substituído ou removido.", zh: "将安装：{}。不替换也不删除 Windows 的任何东西。", es: "Instala {}. No se reemplaza ni se quita nada de Windows.", tw: "將安裝：{}。不會取代或移除 Windows 的任何項目。", uk: "Установить: {}. Нічого у Windows не замінюється й не видаляється.", names(&adds))
                    },
                ),
                (
                    t!("Выбрать самому", "Choose yourself", ja: "自分で選ぶ", pt: "Escolher você mesmo", zh: "自己选择", es: "Elija usted mismo", tw: "自行選擇", uk: "Вибрати самостійно"),
                    t!("Панель задач, замена Проводника, поиск, диспетчер задач, очистка Windows. Здесь же удаляется установленное.", "The taskbar, the Explorer replacement, search, Task Manager, the Windows clean-up. Installed components are removed here too.", ja: "タスクバー、エクスプローラーの置き換え、検索、タスク マネージャー、Windows のクリーンアップ。インストール済みのものの削除もここで行います。", pt: "Barra de tarefas, substituição do Explorer, pesquisa, Gerenciador de Tarefas, limpeza do Windows. Os componentes instalados também são removidos aqui.", zh: "任务栏、替换资源管理器、搜索、任务管理器、Windows 清理。已安装的组件也在这里移除。", es: "La barra de tareas, el reemplazo del Explorador, la búsqueda, el Administrador de tareas y la limpieza de Windows. Los componentes instalados también se quitan aquí.", tw: "工作列、取代檔案總管、搜尋、工作管理員、Windows 清理。已安裝的元件也可在此移除。", uk: "Панель завдань, заміна Провідника, пошук, диспетчер завдань, очищення Windows. Тут також видаляється встановлене.").to_string(),
                ),
            ];
            for (k, (&id, (head, text))) in MODE_CARDS.iter().zip(&cards).enumerate() {
                let b = card_box(k);
                let sel = mode == id;
                let h = hot(id);
                ui.round(b, 3.0, if sel { lerp(BG, ACCENT, 0.07) } else if h { rgb(44, 44, 44) } else { PANEL }, if sel { ACCENT } else { BORDER });
                radio(ui, b[0] + 24.0, b[1] + 26.0, sel);
                ui.text(head, [b[0] + 46.0, b[1] + 14.0, b[2] - 16.0, b[1] + 38.0], 15.0, 600, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
                ui.text(text, [b[0] + 46.0, b[1] + 40.0, b[2] - 16.0, b[3] - 8.0], 12.5, 400, DIM, DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);
            }
            note(ui, "");
            if n_inst == 0 {
                ui.text(t!("Попробовать 15 минут без установки", "Try for 15 minutes without installing", ja: "インストールせずに 15 分間試す", pt: "Testar por 15 minutos sem instalar", zh: "免安装试用 15 分钟", es: "Probar 15 minutos sin instalar", de: "15 Minuten ohne Installation testen", fr: "Essayer pendant 15 minutes sans installer", tr: "Yüklemeden 15 dakika dene", tw: "免安裝試用 15 分鐘", ko: "설치 없이 15분 동안 사용해 보기", uk: "Спробувати 15 хвилин без встановлення"), try_box(), 13.0, 600, if hot(ID_TRY) { TEXT } else { ACCENT }, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
            }
            if n_inst > 0 {
                let rb = rollback_box(w);
                ui.text(t!("Удалить WinRust", "Remove WinRust", ja: "WinRust を削除", pt: "Remover a WinRust", zh: "移除 WinRust", es: "Quitar WinRust", de: "WinRust entfernen", fr: "Désinstaller WinRust", tr: "WinRust'u kaldır", tw: "移除 WinRust", ko: "WinRust 제거", uk: "Видалити WinRust"), rb, 13.0, 400, if hot(ID_ROLLBACK) { lerp(BAD, TEXT, 0.3) } else { BAD }, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
                if winrust_common::shortcuts::tool_exe().is_some() {
                    ui.text(t!("Горячие клавиши…", "Shortcuts…", ja: "ショートカット…", pt: "Atalhos…", zh: "快捷键设置…", es: "Accesos directos.", tw: "快速鍵…", uk: "Гарячі клавіші…"), shortcuts_box(), 13.0, 600, if hot(ID_SHORTCUTS) { TEXT } else { ACCENT }, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
                }
            }
            if any_stale() {
                button(ui, back_box(), t!("Обновить…", "Update…", ja: "更新…", pt: "Atualizar…", zh: "更新…", es: "Actualización.", tw: "更新…", uk: "Оновити…"), 1, hot(ID_UPD_PAGE));
            }
            let label = if mode == ID_CUSTOM {
                t!("Далее", "Next", ja: "次へ", pt: "Avançar", zh: "下一步", es: "Siguiente", de: "Weiter", fr: "Suivant", tr: "İleri", tw: "下一步", ko: "다음", uk: "Далі")
            } else {
                t!("Установить", "Install", ja: "インストール", pt: "Instalar", zh: "安装", es: "Instalar", de: "Installieren", fr: "Installer", tr: "Yükle", tw: "安裝", ko: "설치", uk: "Установити")
            };
            let off = mode == ID_RECOMMENDED && all_there;
            button(ui, primary_box(), label, if off { 3 } else { 0 }, hot(ID_MAIN));
        }
        1 => {
            let upd = UPD_ONLY.get();
            if upd {
                title(ui, t!("Обновление", "Update", ja: "更新", pt: "Atualização", zh: "更新", es: "Actualizar", tw: "更新", uk: "Оновлення"), t!("Отмеченное обновится из этой версии установщика. Настройки сохраняются.", "The ticked components are updated from this installer. Settings are kept.", ja: "チェックしたものをこのインストーラーから更新します。設定は保持されます。", pt: "Os marcados são atualizados a partir deste instalador. As configurações são mantidas.", zh: "勾选的组件将用此安装程序更新，设置会保留。", es: "Los componentes marcados se actualizan desde este instalador. La configuración se conserva.", tw: "已勾選的元件將由此安裝程式進行更新，設定將會保留。", uk: "Позначені компоненти оновляться з цієї версії інсталятора. Параметри зберігаються."));
            } else {
                title(ui, t!("Выборочная установка", "Custom installation", ja: "カスタム インストール", pt: "Instalação personalizada", zh: "自定义安装", es: "Instalación personalizada", de: "Benutzerdefinierte Installation", fr: "Installation personnalisée", tr: "Özel kurulum", tw: "自訂安裝", ko: "사용자 지정 설치", uk: "Вибіркове встановлення"), t!("Отметьте, что должно стоять. Снятая галочка у установленного компонента удалит его.", "Tick what should be installed. Unticking an installed component removes it.", ja: "インストールするものにチェックを入れてください。インストール済みのもののチェックを外すと削除されます。", pt: "Marque o que deve ficar instalado. Desmarcar um componente instalado o remove.", zh: "勾选要安装的组件。取消勾选已安装的组件会将其移除。", es: "Marca lo que se debe instalar. Desmarcar un componente instalado lo quita.", de: "Haken Sie an, was installiert werden soll. Wenn Sie den Haken bei einer installierten Komponente entfernen, wird sie entfernt.", fr: "Cochez les composants à installer. Décocher un composant installé le supprimera.", tr: "Yüklemek istediklerini işaretle. Kurulu bir bileşenin işaretini kaldırırsan o bileşen silinir.", tw: "勾選要安裝的元件。取消勾選已安裝的元件將會移除它。", ko: "설치할 구성 요소를 선택하세요. 이미 설치된 항목의 선택을 해제하면 제거됩니다.", uk: "Позначте, що має бути встановлено. Зняття позначки з установленого компонента видалить його."));
            }
            let (to_rm, to_add) = diff();
            let gear = gear_box();
            for (g, row, r) in lines() {
                let Some(i) = row else {
                    ui.text(group_name(g), [X0, r[1] + 6.0, X1, r[3]], 12.0, 700, DIM, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
                    continue;
                };
                let p = &PLUGINS[i];
                let mid = (r[1] + r[3]) / 2.0;
                if hot(ID_CHECK + i) {
                    ui.shape(r, 0.0, argb(rgb(44, 44, 44), 255));
                }
                ui.shape([r[0], r[3] - hair, r[2], r[3]], 0.0, argb(rgb(48, 48, 48), 255));
                let on = if upd { PICK[i].load(Relaxed) } else { SELECTED[i].load(Relaxed) };
                let stale = STALE[i].load(Relaxed);
                check(ui, [X0 + 8.0, mid - 9.0, X0 + 26.0, mid + 9.0], on, if upd { !stale } else { locked(i) });
                ui.text_in(p.glyph, [X0 + 32.0, mid - 10.0, X0 + 50.0, mid + 10.0], 14.0, 400, tile_color(p.name), DT_CENTER | DT_VCENTER | DT_SINGLELINE, icons);
                let gb = gear.filter(|&(gi, _)| gi == i).map(|(_, gb)| gb);
                let sb = shortcuts_row_box().filter(|&(si, _)| si == i).map(|(_, sb)| sb);
                ui.text(p.title.get(), [NAME_X, r[1], gb.or(sb).map_or(DESC_X - 8.0, |b| b[0] - 4.0), r[3]], 13.5, 600, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
                if let Some(gb) = gb {
                    ui.text_in("\u{E713}", gb, 14.0, 400, if hot(ID_GEAR) { TEXT } else { DIM }, DT_CENTER | DT_VCENTER | DT_SINGLELINE, icons);
                } else if let Some(sb) = sb {
                    ui.text_in("\u{E8A7}", sb, 13.0, 400, if hot(ID_SHORTCUTS) { TEXT } else { ACCENT }, DT_CENTER | DT_VCENTER | DT_SINGLELINE, icons);
                }
                let installed = INSTALLED[i].load(Relaxed);
                let status = if upd {
                    Some(if !stale {
                        (t!("Актуально", "Up to date", ja: "最新です", pt: "Atualizado", zh: "已是最新", es: "Al día", de: "Aktuell", fr: "À jour", tr: "Güncel", tw: "已是最新版本", ko: "최신 상태입니다", uk: "Актуально"), DIM)
                    } else if on {
                        (t!("Будет обновлён", "Will be updated", ja: "更新されます", pt: "Será atualizado", zh: "将被更新", es: "Se actualizarán", tw: "將會更新", uk: "Буде оновлено"), ACCENT)
                    } else {
                        (t!("Не меняется", "Left as it is", ja: "変更なし", pt: "Fica como está", zh: "保持不变", es: "Se deja como está", tw: "保持不變", uk: "Не змінюється"), DIM)
                    })
                } else if to_rm.contains(&i) {
                    Some((t!("Будет удалён", "Will be removed", ja: "削除されます", pt: "Será removido", zh: "将被移除", es: "Se quitará", de: "Wird entfernt", fr: "Sera supprimé", tr: "Kaldırılacak", tw: "將會移除", uk: "Буде видалено"), BAD))
                } else if to_add.contains(&i) {
                    Some((t!("Будет установлен", "Will be installed", ja: "インストールされます", pt: "Será instalado", zh: "将被安装", es: "Se instalará", de: "Wird installiert", fr: "Sera installé", tr: "Yüklenecek", tw: "將會安裝", uk: "Буде встановлено"), ACCENT))
                } else if installed {
                    Some((if p.group != CLEANUP { t!("Установлен", "Installed", ja: "インストール済み", pt: "Instalado", zh: "已安装", es: "Instalado", de: "Installiert", fr: "Installé", tr: "Yüklü", tw: "已安裝", uk: "Установлено") } else { t!("Применён", "Applied", ja: "適用済み", pt: "Aplicado", zh: "已应用", es: "Aplicado", de: "Angewendet", fr: "Appliqué", tr: "Uygulandı", tw: "已套用", uk: "Застосовано") }, DIM))
                } else {
                    None
                };
                let mut right = r[2] - 8.0;
                if let Some((st, c)) = status {
                    let sw = ui.width(st, 12.0, 400);
                    ui.text(st, [right - sw - 2.0, r[1], right, r[3]], 12.0, 400, c, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
                    right -= sw + 14.0;
                }
                let desc = p.desc.get();
                let short = desc.split(". ").next().unwrap_or(desc).trim_end_matches('.');
                ui.text(short, [DESC_X, r[1], right, r[3]], 12.0, 400, DIM, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
            }
            // the hovered component's full description, else the status line
            match hover.filter(|&h| h >= ID_CHECK).map(|h| h - ID_CHECK) {
                Some(i) => ui.text(PLUGINS[i].desc.get(), [X0, NOTE_Y, X1, FOOT_Y - 8.0], 12.0, 400, DIM, DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS),
                None => note(ui, t!("Наведите на компонент, чтобы прочитать, что он меняет.", "Point at a component to read what it changes.", ja: "コンポーネントにポインターを合わせると、何が変わるかが表示されます。", pt: "Aponte para um componente para ler o que ele altera.", zh: "将指针移到组件上，即可查看它会更改什么。", es: "Pasa el puntero por un componente para leer qué cambia.", de: "Zeigen Sie auf eine Komponente, um zu lesen, was sie ändert.", fr: "Survolez un composant pour voir les modifications qu’il apporte.", tr: "Neyi değiştirdiğini görmek için bileşenin üzerine gel.", tw: "將滑鼠游標移至元件上方，即可檢視其變更內容。", uk: "Наведіть на компонент, щоб прочитати, що він змінює.")),
            }
            button(ui, back_box(), t!("Назад", "Back", ja: "戻る", pt: "Voltar", zh: "上一步", es: "Atrás", de: "Zurück", fr: "Retour", tr: "Geri", tw: "上一步", ko: "뒤로", uk: "Назад"), 1, hot(ID_BACK));
            let n_pick = picked().len();
            let (label, kind) = if upd {
                if n_pick == 0 { (t!("Ничего не выбрано", "Nothing selected", ja: "未選択", pt: "Nada selecionado", zh: "未选择", es: "No hay nada seleccionado", tw: "未選取任何項目", uk: "Нічого не вибрано").to_string(), 3) } else { (tf!("Обновить ({n_pick})", "Update ({n_pick})", ja: "更新 ({n_pick})", pt: "Atualizar ({n_pick})", zh: "更新（{n_pick}）", es: "Actualizar ({n_pick})", tw: "更新（{n_pick}）", uk: "Оновити ({n_pick})"), 0) }
            } else { match (to_rm.len(), to_add.len()) {
                (0, 0) if n_inst == 0 => (t!("Ничего не выбрано", "Nothing selected", ja: "未選択", pt: "Nada selecionado", zh: "未选择", es: "No hay nada seleccionado", de: "Nichts ausgewählt", fr: "Aucun composant sélectionné", tr: "Hiçbir şey seçilmedi", tw: "未選取任何項目", uk: "Нічого не вибрано").to_string(), 3),
                (0, 0) if any_stale() => (t!("Обновить…", "Update…", ja: "更新…", pt: "Atualizar…", zh: "更新…", es: "Actualización.", tw: "更新…", uk: "Оновити…").to_string(), 0), // not a dead button on an installed set (#932)
                (0, 0) => (t!("Всё актуально", "Up to date", ja: "最新です", pt: "Atualizado", zh: "已是最新", es: "Al día", de: "Aktuell", fr: "À jour", tr: "Güncel", tw: "已是最新版本", ko: "최신 상태입니다", uk: "Усе актуально").to_string(), 3),
                (0, a) => (tf!("Установить ({a})", "Install ({a})", ja: "インストール ({a})", pt: "Instalar ({a})", zh: "安装（{a}）", es: "Instalar ({a})", de: "Installieren ({a})", fr: "Installer ({a})", tr: "Yükle ({a})", tw: "安裝（{a}）", uk: "Установити ({a})"), 0),
                (r, 0) => (tf!("Удалить ({r})", "Remove ({r})", ja: "削除 ({r})", pt: "Remover ({r})", zh: "移除（{r}）", es: "Quitar ({r})", de: "Entfernen ({r})", fr: "Supprimer ({r})", tr: "Kaldır ({r})", tw: "移除（{r}）", uk: "Видалити ({r})"), 2),
                (r, a) => (tf!("Применить +{a} −{r}", "Apply +{a} −{r}", ja: "適用 +{a} −{r}", pt: "Aplicar +{a} −{r}", zh: "应用 +{a} −{r}", es: "Aplicar +{a} −{r}", de: "Anwenden +{a} −{r}", fr: "Appliquer +{a} −{r}", tr: "Uygula +{a} -{r}", tw: "套用 +{a} −{r}", uk: "Застосувати +{a} −{r}"), 0),
            }
            };
            button(ui, primary_box(), &label, kind, hot(ID_MAIN) && kind != 3);
        }
        2 => {
            let all = REMOVING_ALL.get();
            title(
                ui,
                if all { t!("Удаление WinRust", "Removing WinRust", ja: "WinRust を削除しています", pt: "Removendo a WinRust", zh: "正在移除 WinRust", es: "Quitando WinRust", de: "WinRust wird entfernt", fr: "Désinstallation de WinRust", tr: "WinRust kaldırılıyor", tw: "正在移除 WinRust", uk: "Видалення WinRust") } else { t!("Установка WinRust", "Installing WinRust", ja: "WinRust をインストールしています", pt: "Instalando a WinRust", zh: "正在安装 WinRust", es: "Instalando WinRust", de: "WinRust wird installiert", fr: "Installation de WinRust", tr: "WinRust yükleniyor", tw: "正在安裝 WinRust", uk: "Установлення WinRust") },
                t!("Не закрывайте окно до конца. Экран может мигнуть, пока меняются части Windows.", "Keep the window open until it finishes. The screen may flicker while Windows parts are swapped.", ja: "完了するまでウィンドウを閉じないでください。Windows の部品を入れ替える間、画面がちらつくことがあります。", pt: "Mantenha a janela aberta até terminar. A tela pode piscar enquanto partes do Windows são trocadas.", zh: "完成之前请不要关闭窗口。替换 Windows 部件时屏幕可能会闪烁。", es: "Deja la ventana abierta hasta que termine. La pantalla puede parpadear mientras se cambian partes de Windows.", de: "Lassen Sie das Fenster geöffnet, bis der Vorgang abgeschlossen ist. Der Bildschirm kann flackern, während Windows-Teile ausgetauscht werden.", fr: "Gardez cette fenêtre ouverte jusqu’à la fin. L’écran peut clignoter pendant le remplacement des composants Windows.", tr: "İşlem bitene kadar pencereyi açık tut. Windows bileşenleri değişirken ekran titreyebilir.", tw: "完成前請勿關閉此視窗。取代 Windows 元件時，螢幕可能會閃爍。", uk: "Не закривайте вікно до завершення. Екран може блимнути, поки замінюються компоненти Windows."),
            );
            let steps = STEPS.lock().unwrap().clone();
            let job = JOB.load(Relaxed);
            let pos = steps.iter().position(|&(i, _)| i == job);
            let total = steps.len().max(1);
            let bar = [X0, 186.0, X1, 194.0];
            ui.round(bar, 1.0, rgb(58, 58, 58), rgb(58, 58, 58));
            let (now_text, frac) = if all || pos.is_none() {
                // no steps to count: a segment sweeps along the track
                let t = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) % 1400) as f32 / 1400.0;
                let (a, b) = ((-0.3 + 1.3 * t).max(0.0), (1.3 * t).min(1.0));
                let bw = bar[2] - bar[0];
                ui.round([bar[0] + bw * a, bar[1], bar[0] + bw * b, bar[3]], 1.0, ACCENT, ACCENT);
                (if all { t!("Возвращаются стандартные части Windows…", "Bringing the stock Windows parts back…", ja: "Windows 標準の部品を戻しています…", pt: "Trazendo de volta as partes originais do Windows…", zh: "正在恢复系统自带的 Windows 部件…", es: "Devolviendo las partes originales de Windows…", de: "Die Standardteile von Windows werden wiederhergestellt …", fr: "Restauration des composants Windows d’origine…", tr: "Windows'un kendi bileşenleri geri getiriliyor…", tw: "正在還原 Windows 原廠元件…", uk: "Повертаються стандартні компоненти Windows…").to_string() } else { t!("Подготовка и точка восстановления…", "Preparing and making a restore point…", ja: "準備と復元ポイントの作成中…", pt: "Preparando e criando um ponto de restauração…", zh: "正在准备并创建还原点…", es: "Preparando y creando un punto de restauración…", de: "Vorbereitung und Erstellen eines Wiederherstellungspunkts …", fr: "Préparation et création d’un point de restauration…", tr: "Hazırlanıyor ve geri yükleme noktası oluşturuluyor…", tw: "正在準備並建立還原點…", uk: "Підготовка й створення точки відновлення…").to_string() }, None)
            } else {
                let q = pos.unwrap_or(0);
                let f = (q as f32 + 0.5) / total as f32;
                ui.round([bar[0], bar[1], bar[0] + (bar[2] - bar[0]) * f, bar[3]], 1.0, ACCENT, ACCENT);
                let (i, install) = steps[q];
                let verb = if install { t!("Устанавливается", "Installing", ja: "インストール中", pt: "Instalando", zh: "正在安装", es: "Instalando", de: "Wird installiert", fr: "Installation en cours", tr: "Yükleniyor", tw: "正在安裝", uk: "Встановлюється") } else { t!("Удаляется", "Removing", ja: "削除中", pt: "Removendo", zh: "正在移除", es: "Quitando", de: "Wird entfernt", fr: "Suppression", tr: "Kaldırılıyor", tw: "正在移除", uk: "Видаляється") };
                (format!("{verb}: {}  ({} / {total})", PLUGINS[i].title.get(), q + 1), Some(f))
            };
            ui.text(&now_text, [X0, 160.0, X1 - 60.0, 182.0], 13.0, 400, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
            if let Some(f) = frac {
                ui.text(&format!("{}%", (f * 100.0) as u32), [X1 - 60.0, 160.0, X1, 182.0], 13.0, 600, ACCENT, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
            }
            for (k, &(i, install)) in steps.iter().enumerate() {
                let y = 216.0 + k as f32 * 30.0;
                let (glyph, gc, word) = match pos {
                    Some(q) if k < q => ("\u{E73E}", ACCENT, if install { t!("Готово", "Done", ja: "完了", pt: "Pronto", zh: "完成", es: "Listo", de: "Fertig", fr: "Terminé", tr: "Tamamlandı", tw: "完成", uk: "Готово") } else { t!("Удалён", "Removed", ja: "削除済み", pt: "Removido", zh: "已移除", es: "Quitado", de: "Entfernt", fr: "Supprimé", tr: "Kaldırıldı", tw: "已移除", uk: "Видалено") }),
                    Some(q) if k == q => ("\u{E768}", ACCENT, if install { t!("Установка…", "Installing…", ja: "インストール中…", pt: "Instalando…", zh: "正在安装…", es: "Instalando…", de: "Installation läuft …", fr: "Installation…", tr: "Yükleniyor…", tw: "正在安裝…", uk: "Установлення…") } else { t!("Удаление…", "Removing…", ja: "削除中…", pt: "Removendo…", zh: "正在移除…", es: "Quitando…", de: "Wird entfernt …", fr: "Suppression…", tr: "Kaldırılıyor…", tw: "正在移除…", uk: "Видалення…") }),
                    _ => ("\u{E915}", rgb(90, 90, 90), t!("В очереди", "Queued", ja: "待機中", pt: "Na fila", zh: "已排队", es: "En cola", de: "In der Warteschlange", fr: "En attente", tr: "Sırada", tw: "已排入佇列", uk: "У черзі")),
                };
                ui.text_in(glyph, [X0, y, X0 + 18.0, y + 24.0], 11.0, 700, gc, DT_LEFT | DT_SINGLELINE | DT_VCENTER, icons);
                ui.text(PLUGINS[i].title.get(), [X0 + 26.0, y, X0 + 260.0, y + 24.0], 13.0, 400, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
                ui.text(word, [X0 + 260.0, y, X1, y + 24.0], 12.5, 400, DIM, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
            }
            let _ = n;
        }
        _ => {
            let (msg, ok) = MSG.lock().unwrap().clone();
            let all = REMOVING_ALL.get();
            let results = RESULTS.lock().unwrap().clone();
            let c = [X0, 92.0, X0 + 44.0, 136.0];
            let col = if ok { ACCENT } else { BAD };
            ui.round(c, 22.0, col, col);
            ui.text_in(if ok { "\u{E73E}" } else { "\u{E711}" }, c, 18.0, 700, ON_ACCENT, DT_CENTER | DT_VCENTER | DT_SINGLELINE, icons);
            let head = match (ok, all) {
                (true, true) => t!("WinRust удалён", "WinRust has been removed", ja: "WinRust を削除しました", pt: "A WinRust foi removida", zh: "WinRust 已移除", es: "WinRust se ha quitado", de: "WinRust wurde entfernt", fr: "WinRust a été désinstallé", tr: "WinRust kaldırıldı", tw: "WinRust 已移除", uk: "WinRust видалено"),
                (true, false) => t!("Установка WinRust завершена", "WinRust setup has finished", ja: "WinRust のセットアップが完了しました", pt: "A instalação da WinRust terminou", zh: "WinRust 安装已完成", es: "La instalación de WinRust ha terminado", de: "Das WinRust-Setup ist abgeschlossen", fr: "L’installation de WinRust est terminée", tr: "WinRust kurulumu tamamlandı", tw: "WinRust 安裝已完成", uk: "Установлення WinRust завершено"),
                (false, _) => t!("Готово, но не всё получилось", "Finished, but not everything worked", ja: "完了しましたが、一部失敗しました", pt: "Concluído, mas nem tudo funcionou", zh: "已完成，但有部分失败", es: "Terminó, pero no todo funcionó", de: "Abgeschlossen, aber nicht alles hat funktioniert", fr: "Terminé, mais certaines opérations ont échoué", tr: "Bitti ama bazı şeyler yolunda gitmedi", tw: "已完成，但部分項目發生問題", uk: "Завершено, але не все вдалося"),
            };
            ui.text(head, [c[2] + 16.0, 92.0, X1, 118.0], 21.0, 600, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
            let sub = if !ok {
                t!("Ошибка указана ниже. Остальное установлено; можно вернуться к параметрам и повторить.", "The error is shown below. The rest is installed; go back to the options to try again.", ja: "エラーは下に表示されています。それ以外はインストール済みです。オプションに戻って再試行できます。", pt: "O erro aparece abaixo. O resto foi instalado; volte às opções para tentar de novo.", zh: "错误显示在下方。其余部分已安装；可以返回选项重试。", es: "El error se muestra abajo. El resto está instalado; vuelve a las opciones para intentarlo de nuevo.", de: "Der Fehler wird unten angezeigt. Der Rest ist installiert; gehen Sie zurück zu den Optionen, um es erneut zu versuchen.", fr: "L’erreur est indiquée ci-dessous. Le reste est installé ; revenez aux options pour réessayer.", tr: "Hata aşağıda. Diğerleri yüklendi; yeniden denemek için seçeneklere dön.", tw: "錯誤訊息顯示於下方。其餘項目已安裝；您可返回選項畫面重試。", uk: "Помилку наведено нижче. Решту встановлено; можна повернутися до параметрів і повторити.")
            } else if all {
                t!("Вернулись поиск Windows, стандартный диспетчер задач, панель задач и Проводник.", "Windows Search, the stock Task Manager, the taskbar and Explorer are back.", ja: "Windows 検索、標準のタスク マネージャー、タスクバー、エクスプローラーが戻りました。", pt: "A Pesquisa do Windows, o Gerenciador de Tarefas padrão, a barra de tarefas e o Explorer voltaram.", zh: "Windows 搜索、系统任务管理器、任务栏和资源管理器都已恢复。", es: "Volvieron la Búsqueda de Windows, el Administrador de tareas original, la barra de tareas y el Explorador.", de: "Die Windows-Suche, der Standard-Task-Manager, die Taskleiste und der Explorer sind wieder da.", fr: "La recherche Windows, le Gestionnaire des tâches, la barre des tâches et l’Explorateur sont restaurés.", tr: "Windows Arama, eski Görev Yöneticisi, görev çubuğu ve Explorer geri geldi.", tw: "Windows Search、系統工作管理員、工作列與檔案總管皆已還原。", uk: "Повернулися пошук Windows, стандартний диспетчер завдань, панель завдань і Провідник.")
            } else {
                t!("Компоненты уже работают. Перезагрузка не обязательна.", "The components are already running. No restart is needed.", ja: "コンポーネントはすでに動作しています。再起動は不要です。", pt: "Os componentes já estão funcionando. Não é preciso reiniciar.", zh: "组件已在运行，无需重启。", es: "Los componentes ya están en marcha. No hace falta reiniciar.", de: "Die Komponenten laufen bereits. Ein Neustart ist nicht nötig.", fr: "Les composants sont déjà actifs. Aucun redémarrage n’est nécessaire.", tr: "Bileşenler çalışıyor. Yeniden başlatmana gerek yok.", tw: "元件已在執行中，無須重新啟動。", uk: "Компоненти вже працюють. Перезавантаження не обов'язкове.")
            };
            ui.text(sub, [c[2] + 16.0, 118.0, X1, 138.0], 12.5, 400, DIM, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
            if !results.is_empty() {
                ui.text(t!("Компонент", "Component", ja: "コンポーネント", pt: "Componente", zh: "组件", es: "Componente", de: "Komponente", fr: "Composant", tr: "Bileşen", tw: "元件", uk: "Компонент"), [X0, 166.0, X0 + 260.0, 188.0], 12.0, 700, DIM, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
                ui.text(t!("Состояние", "Status", ja: "状態", pt: "Status", zh: "状态", es: "Estado", fr: "État", tr: "Durum", tw: "狀態", uk: "Стан"), [X0 + 260.0, 166.0, X1, 188.0], 12.0, 700, DIM, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
                ui.shape([X0, 190.0, X1, 190.0 + hair], 0.0, argb(BORDER, 255));
            }
            for (k, (i, install, err)) in results.iter().enumerate() {
                let y = 196.0 + k as f32 * 28.0;
                if y + 26.0 > NOTE_Y {
                    break;
                }
                ui.text(PLUGINS[*i].title.get(), [X0, y, X0 + 260.0, y + 26.0], 13.0, 400, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
                let (word, c) = match err {
                    Some(_) => (t!("Ошибка", "Failed", ja: "失敗", pt: "Falhou", zh: "失败", es: "Falló", de: "Fehlgeschlagen", fr: "Échec", tr: "Başarısız", tw: "失敗", uk: "Помилка"), BAD),
                    None if *install => (t!("Установлен", "Installed", ja: "インストール済み", pt: "Instalado", zh: "已安装", es: "Instalado", de: "Installiert", fr: "Installé", tr: "Yüklü", tw: "已安裝", uk: "Установлено"), ACCENT),
                    None => (t!("Удалён", "Removed", ja: "削除済み", pt: "Removido", zh: "已移除", es: "Quitado", de: "Entfernt", fr: "Supprimé", tr: "Kaldırıldı", tw: "已移除", uk: "Видалено"), DIM),
                };
                ui.text(word, [X0 + 260.0, y, X1, y + 26.0], 13.0, 600, c, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
            }
            ui.text(&msg, [X0, NOTE_Y, X1, FOOT_Y - 8.0], 12.0, 400, if ok { DIM } else { BAD }, DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);
            if show_default_link() {
                ui.text(t!("Сделать Блокнот WinRust программой по умолчанию…", "Make WinRust Notepad the default app…", ja: "WinRust メモ帳を既定のアプリにする…", pt: "Definir o Bloco de Notas WinRust como padrão…", zh: "将 WinRust 记事本设为默认应用…", es: "Hacer de WinRust Bloc de notas la app predeterminada…", de: "WinRust Editor als Standard-App festlegen…", fr: "Faire de WinRust Bloc-notes l’app par défaut…", tr: "WinRust Not Defteri'ni varsayılan uygulama yap…", tw: "將 WinRust 記事本設為預設應用程式…", uk: "Зробити Блокнот WinRust програмою за замовчуванням…"), default_apps_box(), 13.0, 600, if hot(ID_DEFAULT_APPS) { TEXT } else { ACCENT }, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
            }
            button(ui, back_box(), t!("К параметрам", "Options", ja: "オプション", pt: "Opções", zh: "选项", es: "Opciones", de: "Zu den Optionen", tr: "Seçenekler", tw: "選項", uk: "До параметрів"), 1, hot(ID_BACK));
            button(ui, primary_box(), t!("Закрыть", "Close", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tr: "Kapat", tw: "關閉", uk: "Закрити"), 0, hot(ID_MAIN));
        }
    }
}
