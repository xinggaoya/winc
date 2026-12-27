//! 设置浮层的测试：模态行为、键盘遍历、快捷键打开、分类列表的滚动、窗口位置的记录，以及开始页的
//! 首次设置。

mod ai_key;
// 格式化设置页的测试用 sh 脚本冒充格式化工具。
mod appearance;
mod plugins;
mod transfer;

use super::*;

#[cfg(windows)]
#[test]
fn standalone_settings_allows_native_resize_below_the_title_bar() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{HTBOTTOM, HTCLIENT, HTRIGHT};
    let mut app = blank_app(false);
    app.window.settings_only = true;
    app.window.controls = true;
    app.open_settings();
    let hit = app.window_hit_test();
    assert_eq!(hit.hit(799.0, 300.0, 800.0, 600.0, false), HTRIGHT);
    assert_eq!(hit.hit(400.0, 599.0, 800.0, 600.0, false), HTBOTTOM);
    assert_eq!(hit.hit(400.0, 599.0, 800.0, 600.0, true), HTCLIENT);
}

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
    assert_eq!(app.appearance.theme_choice, ThemeChoice::Dark);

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
                    | SettingsPage::Plugins
                    | SettingsPage::Debug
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
    app.config.plugins_enabled = Some(true);
    // 语言服务器页和调试页还要有插件提供的服务器、调试适配器才列出。
    let expected_pages: Vec<SettingsPage> = (SettingsPage::ALL.into_iter())
        .filter(|&page| !matches!(page, SettingsPage::Debug | SettingsPage::LanguageServices))
        .collect();
    let layout = app.settings_layout();
    assert_eq!(layout.pages.len(), expected_pages.len());
    for &(_, row) in &layout.pages {
        assert!(layout.nav.contains(row.x, row.y) && row.right() <= layout.nav.right());
    }
    let mut listed = Vec::new();
    for page in expected_pages {
        let view = crate::layout::SettingsView {
            page,
            query: "",
            listed: &app.settings.listed,
            terminal: 1.0,
            git: 1.0,
            remote: 1.0,
            lsp: true,
            debug: true,
            plugins: true,
            editing: None,
            nav_scroll: 0.0,
            scroll: 0.0,
            detail_scroll: 0.0,
            offset: (0.0, 0.0),
            standalone: false,
            controls: Rect::default(),
            nav_top: 0.0,
        };
        // 关闭按钮在标题行右端时分类栏的搜索框贴着卡片左边缘。
        let layout = SettingsLayout::compute(
            app.layout.window,
            false,
            &view,
            &app.appearance.themes,
            &mut |_, _| 0.0,
        );
        for row in &layout.rows {
            assert_eq!(row.setting.page(), page);
            // 分组下方的文字按钮（添加语言）不在分组内，其余设置项都在分组内。
            let in_group = layout
                .groups
                .iter()
                .any(|g| g.contains(row.row.x + 1.0, row.row.y + 1.0));
            if page != SettingsPage::Plugins {
                assert_eq!(in_group, row.setting.control() != SettingControl::Action);
            }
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
fn settings_window_header_clears_window_controls() {
    let mut app = blank_app(false);
    app.config.plugins_enabled = Some(true);
    app.window.settings_only = true;
    app.window.controls = true;
    app.frame.renderer = Some(offscreen(&app, (860.0, 620.0), SCALE));
    app.set_window_controls(WindowControls::default());
    app.relayout();
    app.open_settings();
    app.settings_show_page(SettingsPage::Keys);
    let keys = app.keys_layout().header;
    shoot_if_asked(&mut app, "settings-window-keys");
    app.settings_show_page(SettingsPage::Plugins);
    shoot_if_asked(&mut app, "settings-window-plugins");
    let layout = app.settings_layout();
    let tools = layout.row(Setting::InstallPlugin).unwrap();
    let search = winc_layout::plugin_search_rect(tools);
    assert_eq!(app.window_control_rects().count(), 3);
    let items = [keys.search, keys.record, search, tools.control];
    let end = app.layout.controls.x - 8.0;
    assert!(
        items.iter().all(|r| r.w > 0.0 && r.right() <= end),
        "{items:?}, end = {end}"
    );
    assert!(keys.search.y >= layout.header.y && keys.search.bottom() <= layout.header.bottom());
    app.set_window_controls(WindowControls {
        left: WindowControl::ALL.to_vec(),
        right: Vec::new(),
    });
    let left_search = app.settings_layout().search;
    assert!(left_search.y >= app.layout.controls_left.bottom());
    assert!(left_search.w > 120.0);
}

#[test]
fn remote_settings_page_shows_global_defaults_and_host_overrides() {
    let mut app = blank_app(false);
    app.config.remote_enabled = Some(true);
    app.config.remote_server_dir = Some("~/.local/share/winc-server".into());
    app.config
        .remote_env
        .insert("HTTP_PROXY".into(), "http://127.0.0.1:7890".into());
    app.window.settings_only = true;
    app.frame.renderer = Some(offscreen(&app, (860.0, 680.0), SCALE));
    app.relayout();
    app.open_settings();
    app.settings_show_page(SettingsPage::Remote);

    let layout = app.settings_layout();
    assert!(layout.row(Setting::RemoteServerDir).is_some());
    assert!(layout.row(Setting::AddRemoteEnv).is_some());
    assert!(layout.row(Setting::HostServerDir).is_none());
    shoot_if_asked(&mut app, "settings-remote-global");

    app.settings.listed.remote_host = Some("prod");
    let layout = app.settings_layout();
    assert!(layout.row(Setting::HostServerDir).is_some());
    assert!(layout.row(Setting::AddHostEnv).is_some());
    shoot_if_asked(&mut app, "settings-remote-with-host");
}

#[test]
fn palette_shortcuts_outline_toggle_and_open_global_config() {
    use winc_keymap::Action;

    let dir = search_folder("keymap-commands-preview");
    let config_path = dir.join("config.json");
    let mut app = app_with(&dir, false);
    app.store.config_path = Some(config_path.clone());
    app.frame.renderer = Some(offscreen(&app, (980.0, 660.0), SCALE));
    app.relayout();

    // 1. ShowOutline 两次触发切换大纲显示与隐藏。
    assert!(!app.panels.outline.open);
    app.run_action(Action::ShowOutline);
    assert!(app.panels.outline.open);
    app.run_action(Action::ShowOutline);
    assert!(!app.panels.outline.open);

    // 2. 命令面板 `>` 显示右侧快捷键配置按钮，点击直达对应命令的快捷键录制。
    app.open_palette();
    app.overlays.picker.input.set_text(">折叠所有目录");
    app.palette_refresh();
    draw(&mut app);
    shoot_if_asked(&mut app, "palette-shortcuts-light");
    let hit = app.overlays.picker.hits[0];
    let part = crate::app::PickerPart::ConfigureShortcut(hit);
    assert!(app.hits.picker_parts.iter().any(|(_, p)| *p == part));
    app.press_picker_part(part);
    assert!(app.settings.open);
    assert_eq!(app.settings.selected.page(), SettingsPage::Keys);
    assert_eq!(
        app.settings.key_edit.as_ref().map(|e| e.row),
        Some(winc_keymap::RowId::Action(Action::CollapseAllFolders))
    );
    shoot_if_asked(&mut app, "settings-keys-jump-light");

    // 3. 设置 → 通用 中的「全局配置文件」按钮一键写出并打开 config.json。
    app.settings_show_page(SettingsPage::General);
    app.settings.scroll = app.settings_layout().max_scroll();
    shoot_if_asked(&mut app, "settings-general-config-light");
    app.run_action(Action::OpenConfigFile);
    assert!(!app.settings.open);
    assert!(config_path.exists());
    assert_eq!(
        app.editor.active().and_then(|d| d.path.as_deref()),
        Some(config_path.as_path())
    );

    // 4. 项目配置文件：不存在时创建 .winc/config.json 并打开，已存在时不覆写内容。
    let project_config = winc_config::project_config_path(&dir);
    assert!(!project_config.exists());
    assert!(app.run_action(Action::OpenProjectConfigFile));
    assert!(project_config.exists());
    assert_eq!(
        app.editor.active().and_then(|d| d.path.as_deref()),
        Some(project_config.as_path())
    );
    let custom = "{\n  \"files\": {\"exclude\": [\"dist/**\"]}\n}\n";
    std::fs::write(&project_config, custom).unwrap();
    assert!(app.run_action(Action::OpenProjectConfigFile));
    assert_eq!(std::fs::read_to_string(&project_config).unwrap(), custom);

    std::fs::remove_dir_all(&dir).unwrap();
}

/// 关闭设置后记住上次停留的分类页与滚动位置，普通再打开及重启后恢复；
/// 明确入口跳转不被覆盖，搜索等临时状态不记入，模块关闭后安全回退到通用页（#2833）。
#[test]
fn settings_remembers_page_and_scroll_without_overriding_explicit_targets() {
    let dir = search_folder("settings-memory");
    let state_path = dir.join("state.json");
    let mut app = blank_app(false);
    app.store.state_path = Some(state_path.clone());
    app.config.git_enabled = Some(true);
    app.frame.renderer = Some(offscreen(&app, (860.0, 360.0), SCALE));
    app.relayout();

    // 1. 切到编辑器页并滚动后关闭，验证持久化并能在重启（重新加载 State）后恢复。
    app.open_settings_local(crate::winc::SettingsTarget::Default);
    app.settings_show_page(SettingsPage::Editor);
    app.settings.scroll = 140.0;
    app.settings.nav_scroll = 24.0;
    app.close_settings();
    winc_config::state_writer::flush();

    app.state = winc_config::State::load_from(&state_path);
    app.open_settings_local(crate::winc::SettingsTarget::Default);
    assert_eq!(app.settings.selected.page(), SettingsPage::Editor);
    assert!((app.settings.scroll - 140.0).abs() < 0.5);
    assert!((app.settings.nav_scroll - 24.0).abs() < 0.5);

    // 2. 明确入口仍跳到指定设置项，不被上次记忆覆盖。
    app.close_settings();
    app.open_settings_local(crate::winc::SettingsTarget::Setting(Setting::AutoSave));
    assert_eq!(app.settings.selected, Setting::AutoSave);
    assert_eq!(app.settings.selected.page(), SettingsPage::General);

    // 3. 在搜索状态下关闭不记住搜索词与搜索滚动，再次打开回到干净分类页。
    app.settings_show_page(SettingsPage::Markdown);
    app.settings.search.set_text("font");
    app.settings_search_changed();
    app.settings.scroll = 88.0;
    app.close_settings();
    app.open_settings_local(crate::winc::SettingsTarget::Default);
    assert_eq!(app.settings.selected.page(), SettingsPage::Markdown);
    assert_eq!(app.settings.search.text(), "");
    assert_eq!(app.settings.scroll, 0.0);

    // 4. 上次停留在 Git 页、随后关闭 Git 模块：再打开回退到通用页。
    app.settings_show_page(SettingsPage::Git);
    app.close_settings();
    app.config.git_enabled = Some(false);
    app.open_settings_local(crate::winc::SettingsTarget::Default);
    assert_eq!(app.settings.selected.page(), SettingsPage::General);

    std::fs::remove_dir_all(&dir).unwrap();
}
