//! 设置浮层的测试：模态行为、键盘遍历、快捷键打开、分类列表的滚动、窗口位置的记录，以及开始页的
//! 首次设置。

// 格式化设置页的测试用 sh 脚本冒充格式化工具。
mod appearance;
mod shortcuts;
mod transfer;

use super::*;

#[test]
fn settings_mouse_controls_use_the_same_geometry_as_drawing() {
    let dir = search_folder("settings-mouse");
    let mut app = app_with(&dir, false);
    app.open_settings();
    paint(&mut app);

    // 编辑器的设置在第二页：点击分类栏切换过去。
    click_part(&mut app, SettingsPart::Page(SettingsPage::Editor));
    assert_eq!(app.settings_layout().page, SettingsPage::Editor);
    let before = app.fonts.code;
    click_part(&mut app, SettingsPart::Increase(Setting::EditorSize));
    assert_eq!(app.fonts.code, before + 1.0);
    click_part(&mut app, SettingsPart::Decrease(Setting::EditorSize));
    assert_eq!(app.fonts.code, before);

    // 悬停在加号上：记录悬停的是哪个控件。
    let (x, y) = settings_point(&app, SettingsPart::Increase(Setting::TabWidth));
    app.on_mouse_move(x, y);
    assert_eq!(
        app.settings.hover,
        Some(SettingsPart::Increase(Setting::TabWidth))
    );

    click_part(&mut app, SettingsPart::Page(SettingsPage::Appearance));
    click_part(&mut app, SettingsPart::Theme(ThemeChoice::Dark));
    assert_eq!(app.theme_choice, ThemeChoice::Dark);

    // 点击界面字体的输入框进入编辑，焦点交给该输入框；它在两排主题之下，先滚到那里。
    let layout = app.settings_layout();
    app.settings.scroll = layout.row(Setting::UiFont).unwrap().row.y - layout.body.y;
    click_part(&mut app, SettingsPart::Field(Setting::UiFont));
    assert_eq!(app.focus, Focus::Setting);
    assert!(matches!(&app.settings.editing, Some((Setting::UiFont, _))));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_pages_are_listed_on_the_left() {
    let dir = search_folder("settings-pages");
    let mut app = app_with(&dir, false);
    app.open_settings();
    paint(&mut app);

    // 模块关闭时不列出它的那一页。
    let pages: Vec<SettingsPage> = (app.settings_layout().pages.iter())
        .map(|&(page, _)| page)
        .collect();
    let expected: Vec<SettingsPage> = (SettingsPage::ALL.into_iter())
        .filter(|&page| {
            !matches!(
                page,
                SettingsPage::Terminal
                    | SettingsPage::Git
                    | SettingsPage::Remote
                    | SettingsPage::LanguageServices
            )
        })
        .collect();
    assert_eq!(pages, expected);

    // 分类栏列出每一页，每页只放属于该页的设置项；所有页合起来恰好是全部设置，不遗漏也不重复。
    // 「记住 SSH 密码」默认关闭，只在远程页中列出。
    assert!(!app.switch_on(Setting::RemoteRememberPasswords));
    assert_eq!(
        Setting::RemoteRememberPasswords.page(),
        SettingsPage::Remote
    );

    app.config.terminal_enabled = Some(true);
    app.config.git_enabled = Some(true);
    app.config.remote_enabled = Some(true);
    app.config.lsp_enabled = Some(true);
    let layout = app.settings_layout();
    assert_eq!(layout.pages.len(), SettingsPage::ALL.len());
    for &(_, row) in &layout.pages {
        assert!(layout.nav.contains(row.x, row.y) && row.right() <= layout.nav.right());
    }
    let mut listed = Vec::new();
    for page in SettingsPage::ALL {
        let view = crate::layout::SettingsView {
            page,
            query: "",
            listed: &app.settings.listed,
            terminal: 1.0,
            git: 1.0,
            remote: 1.0,
            lsp: 1.0,
            editing: None,
            nav_scroll: 0.0,
            scroll: 0.0,
            offset: (0.0, 0.0),
        };
        // 关闭按钮在标题行右端时分类栏的搜索框贴着卡片左边缘。
        let layout =
            SettingsLayout::compute(app.layout.window, false, &view, &app.themes, &mut |_, _| {
                0.0
            });
        for row in &layout.rows {
            assert_eq!(row.setting.page(), page);
            // 分组下方的文字按钮（添加语言）不在分组内，其余设置项都在分组内。
            let in_group = layout
                .groups
                .iter()
                .any(|g| g.contains(row.row.x + 1.0, row.row.y + 1.0));
            assert_eq!(in_group, row.setting.control() != SettingControl::Action);
            assert!(row.row.x >= layout.nav.right(), "设置项不压到分类栏上");
        }
        listed.extend(layout.rows.iter().map(|r| r.setting));
        // 快捷键页没有设置项，只有搜索框；「面板」页整页单独布局。
        if page == SettingsPage::Keys {
            listed.push(Setting::KeySearch);
        }
        if page == SettingsPage::Panels {
            listed.push(Setting::MultiWorkspace);
        }
    }
    assert_eq!(
        listed,
        Setting::all(&app.settings.listed, app.settings_modules())
    );

    // 悬停在分类栏的一项上时记录该项；点击后换页，选中该页的第一项，滚动位置回到顶部。
    let (x, y) = settings_point(&app, SettingsPart::Page(SettingsPage::Editor));
    app.on_mouse_move(x, y);
    assert_eq!(
        app.settings.hover,
        Some(SettingsPart::Page(SettingsPage::Editor))
    );
    app.settings.scroll = 30.0;
    click_part(&mut app, SettingsPart::Page(SettingsPage::Editor));
    assert_eq!(app.settings.selected, Setting::EditorFont);
    assert_eq!(app.settings.scroll, 0.0);
    assert!(app.settings.open);

    // 字体名无效时点击同一页的其他控件：输入退回原值，出错原因留在该行，这次点击仍然生效。
    let missing = |app: &mut App| {
        app.settings_start_editing(Setting::EditorFont);
        app.edit_field(|f| {
            f.select_all();
            f.insert("绝对不存在的字体 ZZZ")
        });
    };
    missing(&mut app);
    let tab_width = app.editor.tab_width;
    click_part(&mut app, SettingsPart::Increase(Setting::TabWidth));
    assert_eq!(app.editor.tab_width, tab_width + 1);
    assert!(app.settings.editing.is_none());
    assert_eq!(app.config.editor_font, None);
    assert!(matches!(
        &app.settings.error,
        Some((Setting::EditorFont, _))
    ));
    assert_eq!(app.focus, Focus::Settings);

    // `Tab` 同样离开输入框，移到下一项。
    missing(&mut app);
    app.settings_move(true);
    assert!(app.settings.editing.is_none());
    assert_eq!(app.config.editor_font, None);
    assert_ne!(app.settings.selected, Setting::EditorFont);

    // 点击其他页：仍然换页，出错原因随之清除。
    missing(&mut app);
    click_part(&mut app, SettingsPart::Page(SettingsPage::Appearance));
    assert_eq!(app.settings_layout().page, SettingsPage::Appearance);
    assert!(app.settings.editing.is_none());
    assert_eq!(app.config.editor_font, None);
    assert_eq!(app.settings.error, None);
    app.settings_show_page(SettingsPage::Editor);

    // 换页时卡片大小不变。
    let editor = app.settings_layout().card;
    app.settings_show_page(SettingsPage::Appearance);
    assert_eq!(app.settings_layout().card, editor);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_body_scrolls_when_the_window_is_short() {
    let dir = search_folder("settings-scroll");
    let mut app = app_with(&dir, false);
    app.open_settings();
    // 内容放得下时，滚轮不滚动内容。用「模块」页：它的行数固定，格式化页列出的语言则随机器
    // 上装了哪些工具而变。
    app.settings_show_page(SettingsPage::Modules);
    let body = app.settings_layout().body;
    app.on_mouse_move(body.x + 20.0, body.y + 20.0);
    app.on_wheel(MouseScrollDelta::PixelDelta(PhysicalPosition::new(
        0.0, -200.0,
    )));
    assert_eq!(app.settings.scroll, 0.0);

    // 窗口变矮后可以滚动，到底即停；文档本身不动。外观页的两组主题各有两排，默认窗口下
    // 也需要滚动，这里用格式化页。
    app.settings_show_page(SettingsPage::Format);
    app.layout.window.h = 280.0;
    let body = app.settings_layout().body;
    app.on_mouse_move(body.x + 20.0, body.y + 20.0);
    app.on_wheel(MouseScrollDelta::PixelDelta(PhysicalPosition::new(
        0.0, -2000.0,
    )));
    let max = app.settings_layout().max_scroll();
    assert!(max > 0.0);
    assert_eq!(app.settings.scroll, max);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn turning_off_window_restore_forgets_the_saved_frame() {
    let dir = sample_folder("settings-window");
    let mut app = app_with(&dir.join("short.rs"), false);
    app.state.window = Some(winc_config::WindowFrame {
        position: Some((10.0, 20.0)),
        width: 900.0,
        height: 600.0,
        scale: 1.0,
        maximized: false,
    });
    assert!(app.switch_on(Setting::RestoreWindow));
    app.settings_toggle(Setting::RestoreWindow);
    assert_eq!(app.config.restore_window, Some(false));
    assert_eq!(app.state.window, None);

    std::fs::remove_dir_all(&dir).unwrap();
}
