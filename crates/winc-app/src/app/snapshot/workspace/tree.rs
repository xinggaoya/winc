//! 文件树各行的测试：合并显示的目录、新建条目的输入行、排除规则。

use super::*;
use crate::keymap::Action;
use winc_config::Panel;

mod rows;

/// 打开含 `src/main/java/{a,b}` 的目录，展开 `src`，并绘制一帧。
fn compact_app(name: &str) -> (App, PathBuf, usize) {
    let dir = sample_folder(name);
    let root = dir.join("project");
    std::fs::create_dir_all(root.join("src/main/java/a")).unwrap();
    std::fs::create_dir_all(root.join("src/main/java/b")).unwrap();
    let mut app = app_with(&root, true);
    let root = app.editor.root().unwrap().to_path_buf();
    let row = row_of(&app, "src");
    let ws = app.editor.workspace.as_mut().unwrap();
    ws.toggle(row);
    ws.select(None);
    paint(&mut app);
    (app, root, row)
}

/// 单工作区模式里换目录：过滤框里的文字跟着新目录走。
///
/// 多工作区模式里打开另一个目录就是换工作区，过滤框是工作区的一部分，跟着工作区走；单工作区
/// 模式里换的是目录本身，过滤框留在窗口里，新目录按过滤框里的文字过滤。
#[test]
fn the_tree_filter_follows_the_opened_folder_in_one_workspace() {
    let dir = search_folder("tree-filter-one");
    let other = search_folder("tree-filter-one-other");
    let mut app = app_with(&dir, false);
    app.config.multi_workspace = Some(false);
    app.open_path(&dir.join("src/main.rs"));
    paint(&mut app);
    app.focus = Focus::Tree;
    app.run_action(Action::Find);
    assert_eq!(app.focus, Focus::TreeFilter);
    app.edit_field(|f| {
        f.set_text("MAIN");
        true
    });

    // 换了打开的目录：之后的第一次按下就按过滤框中的文字过滤新目录。
    app.open_path(&other);
    assert_eq!(
        app.panels.tree.filter.as_ref().map(|f| f.text().to_owned()),
        Some("MAIN".to_owned())
    );
    let text = app.layout.text;
    click(&mut app, (text.x + 40.0, text.y + 10.0));
    assert_eq!(app.editor.workspace.as_ref().unwrap().filter(), "main");

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&other);
}

/// 工具栏的「定位当前文件」和同名命令仍然定位，文件不在打开的目录中时说明原因。打开后恢复原来的
/// 行为。
#[test]
fn the_tree_follows_the_current_file_only_when_set_to() {
    let dir = search_folder("tree-auto-reveal");
    let mut app = app_with(&dir, false);
    let root = app.editor.workspace.as_ref().unwrap().root.clone();
    let (main, note) = (root.join("src/main.rs"), root.join("a.txt"));
    let src_expanded = |app: &App| {
        let ws = app.editor.workspace.as_ref().unwrap();
        ws.rows()
            .iter()
            .any(|e| e.path == root.join("src") && e.expanded)
    };
    let selected = |app: &App| {
        let ws = app.editor.workspace.as_ref().unwrap();
        ws.selected_entry().map(|e| e.path.clone())
    };
    app.settings_toggle(Setting::AutoReveal);
    assert_eq!(app.config.tree_auto_reveal, Some(false));
    app.run_tree_tool(crate::app::TreeTool::CollapseAll);

    app.open_path(&main);
    app.open_path(&note);
    app.activate_tab(0);
    app.show_global_search(false, None);
    app.set_sidebar_view(Panel::Files);
    app.reveal_restored();
    assert!(!src_expanded(&app));
    assert_ne!(selected(&app).as_ref(), Some(&main));

    let elsewhere = search_folder("tree-auto-reveal-elsewhere").join("a.txt");
    app.open_path(&elsewhere);
    app.run_action(crate::keymap::Action::RevealActiveInTree);
    let outside = winc_i18n::t!("workspace-file-outside-folders");
    assert_eq!(app.status.message.as_deref(), Some(outside));
    assert!(!src_expanded(&app));
    app.activate_tab(0);

    app.run_action(crate::keymap::Action::RevealActiveInTree);
    assert!(src_expanded(&app));
    assert_eq!(selected(&app).as_ref(), Some(&main));
    assert_eq!(app.focus, Focus::Tree);

    app.settings_toggle(Setting::AutoReveal);
    app.run_tree_tool(crate::app::TreeTool::CollapseAll);
    app.activate_tab(1);
    app.activate_tab(0);
    assert!(src_expanded(&app));
    assert_eq!(selected(&app).as_ref(), Some(&main));

    std::fs::remove_dir_all(&dir).unwrap();
    let _ = std::fs::remove_dir_all(elsewhere.parent().unwrap());
}
