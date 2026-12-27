//! 文件树各行的测试：合并的目录、过长的名称和悬停时的展开。

use super::*;
use winc_config::Panel;

#[test]
fn new_entry_row_follows_the_selection_and_reports_errors() {
    let dir = sample_folder("new-row-dir");
    let mut app = app_with(&dir.join("a.txt"), false);
    paint(&mut app);

    // 选中目录 `src`：输入行插在 `src` 的子树第一行，缩进比 `src` 深一级。
    let src = row_of(&app, "src");
    app.editor.workspace.as_mut().unwrap().selected = Some(src);
    app.run_tree_tool(TreeTool::NewFile);
    assert_eq!(app.name_input_row(), Some((src + 1, 1)));
    assert_eq!(
        app.name_input_rect().unwrap().y,
        app.layout.tree.y + (src as f32 + 1.0) * TREE_ROW
    );

    // 名称输入框的起点与普通行的名称相同：缩进 + 箭头 + 图标 + 间隔，并随横向滚动偏移。
    let name_x = |app: &App, depth: usize| {
        let tree = app.layout.tree;
        tree.x + 48.0 + depth as f32 * TREE_INDENT - app.panels.tree.scroll_x
    };
    paint(&mut app);
    assert_eq!(
        app.panels.name_input.as_ref().unwrap().field.view.area.x,
        name_x(&app, 1)
    );
    app.panels.tree.scroll_x = 12.0;
    paint(&mut app);
    assert_eq!(
        app.panels.name_input.as_ref().unwrap().field.view.area.x,
        name_x(&app, 1)
    );
    app.panels.tree.scroll_x = 0.0;

    // 收起的目录：先展开，输入行落在子行的第一行；展开走动画流程（离屏测试中直接到位）。
    app.close_name_input();
    let target = row_of(&app, "src");
    app.editor.workspace.as_mut().unwrap().selected = Some(target);
    app.editor.workspace.as_mut().unwrap().toggle(target);
    assert!(!app.editor.workspace.as_ref().unwrap().rows()[target].expanded);
    app.run_tree_tool(TreeTool::NewFolder);
    assert!(app.editor.workspace.as_ref().unwrap().rows()[target].expanded);
    assert_eq!(
        app.name_input_row().map(|(index, _)| index),
        Some(target + 1)
    );

    // 名称已存在：输入行保留，原因显示在右侧，磁盘上不做修改。
    app.edit_field(|f| f.insert("main.rs"));
    app.submit_name_input();
    assert_eq!(
        app.panels.name_input.as_ref().unwrap().error.as_deref(),
        Some("已存在同名项")
    );
    assert_eq!(app.focus, Focus::Prompt);

    // 换用新名称再提交，即可创建成功。
    app.edit_field(|f| {
        f.select_all();
        f.insert("helper.rs")
    });
    app.submit_name_input();
    assert!(dir.join("src/helper.rs").exists());
    assert!(app.panels.name_input.is_none());

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn late_file_creation_does_not_submit_a_partial_rename() {
    let (mut app, root, _) = compact_app("late-file-creation");
    app.start_new_entry(false);
    let first = app.panels.name_input.take().unwrap();
    let path = root.join("new.rs");
    winc_backend::fs::create_new(&path, &[]).unwrap();
    app.start_rename(&root.join("src/main"));
    app.panels
        .name_input
        .as_mut()
        .unwrap()
        .field
        .set_text("part");

    app.entry_created(first, "new.rs", Ok((path, None, Default::default())));

    assert!(root.join("src/main").is_dir());
    assert_eq!(app.panels.name_input.as_ref().unwrap().field.text(), "part");
}

#[test]
fn renaming_a_merged_folder_changes_only_that_level() {
    let (mut app, root, row) = compact_app("compact-rename");
    let main = root.join("src/main");

    app.start_rename(&main);
    let entry = app.panels.name_input.as_mut().unwrap();
    assert_eq!(entry.field.text(), "main");
    entry.field.set_text("core");
    app.submit_name_input();
    assert!(root.join("src/core/java/a").is_dir());
    assert_eq!(
        app.editor.workspace.as_ref().unwrap().rows()[row].label(),
        "src/core/java"
    );
}

/// 排除的条目：设置页填写的规则替换默认名单，保存项目的 `.winc/config.json` 后追加其中的
/// 规则；文件树和快速打开随即重新列出，恢复默认后回到默认名单。
#[test]
fn excluded_files_follow_the_setting_and_the_project_config() {
    let dir = sample_folder("files-exclude");
    let root = dir.join("project");
    for file in [
        ".git/HEAD",
        "build/out.txt",
        "src/main.rs",
        ".winc/config.json",
    ] {
        std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
        std::fs::write(root.join(file), "{}").unwrap();
    }
    let mut app = app_with(&root, false);
    let root = app.editor.root().unwrap().to_path_buf();
    let listed = |app: &mut App| {
        let ws = app.editor.workspace.as_ref().unwrap();
        let rows: Vec<String> = ws.rows().iter().map(|e| e.name.clone()).collect();
        app.open_picker();
        app.overlays.picker.input.set_text("");
        app.picker_refresh();
        let picker = &app.overlays.picker;
        let mut files: Vec<String> = (picker.hits.iter())
            .map(|&i| picker.index.file(i).unwrap().path.to_owned())
            .collect();
        files.sort();
        app.close_picker();
        (rows, files)
    };
    let (rows, files) = listed(&mut app);
    assert_eq!(rows, [".winc", "build", "src"]);
    assert_eq!(files, [".winc/config.json", "build/out.txt", "src/main.rs"]);

    app.open_settings();
    app.settings_show_page(SettingsPage::Files);
    app.settings_start_editing(Setting::FilesExclude);
    app.edit_field(|f| {
        f.select_all();
        f.insert("build, .winc")
    });
    app.settings_commit_field();
    let patterns = ["build", ".winc"].map(String::from);
    assert_eq!(app.config.files_exclude.as_deref(), Some(&patterns[..]));
    let (rows, files) = listed(&mut app);
    assert_eq!(rows, [".git", "src"]);
    assert_eq!(files, [".git/HEAD", "src/main.rs"]);

    app.close_settings();
    app.open_path(&root.join(".winc/config.json"));
    let config = app.editor.active().unwrap().id;
    app.run_action(crate::keymap::Action::SelectAll);
    let text = r#"{ "files": { "exclude": ["src"] } }"#;
    app.run(winc_editor::Command::Insert(text.to_owned()));
    assert!(app.save_document(config, None));
    // 打开过的配置文件仍作为最近打开的文件列出。
    let (rows, files) = listed(&mut app);
    assert_eq!(rows, [".git"]);
    assert_eq!(files, [".git/HEAD", ".winc/config.json"]);

    app.settings_reset(Setting::FilesExclude);
    assert_eq!(app.config.files_exclude, None);
    let (rows, files) = listed(&mut app);
    // 打开配置文件时展开了 `.winc`。
    assert_eq!(rows, [".winc", "config.json", "build"]);
    assert_eq!(files, [".winc/config.json", "build/out.txt"]);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn narrow_sidebar_folds_tools_before_the_name() {
    let dir = sample_folder("a-rather-long-project-name");
    let mut app = app_with(&dir.join("a.txt"), false);
    app.panels.sidebar.width = 400.0;
    paint(&mut app);
    assert_eq!(app.hits.tree_tools.len(), 5);

    // 从宽到窄一点点收：工作区标签条在自己的行里，不受文件面板标题行里的工具影响。
    let mut width = app.panels.sidebar.width;
    while width >= MIN_PANEL_WIDTH {
        app.panels.sidebar.width = width;
        paint(&mut app);
        let active = app.workspaces.active;
        let chip = app
            .workspace_bar
            .chips
            .iter()
            .find(|c| c.index == active)
            .unwrap();
        let view = app.workspace_bar.view;
        assert!(
            chip.rect.right() <= view.right() + 1.0,
            "宽 {width} 时当前工作区的标签看不见了"
        );
        width -= 2.0;
    }

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn narrow_sidebar_folds_tools_into_more() {
    let dir = sample_folder("more");
    let mut app = app_with(&dir.join("a.txt"), false);

    // 侧栏足够宽时，五个工具按钮都显示，没有「⋯」。
    paint(&mut app);
    assert_eq!(app.hits.tree_tools.len(), 5);
    assert!(app.hits.tree_more.is_none());

    // 缩到最窄：项目名在自己的行里，仍然保留且可点击（只检查悬停，不实际点击，因为点击会
    // 弹出选择目录的系统对话框）。工具按钮在文件面板的标题行里，与项目名不在一行。
    app.panels.sidebar.width = MIN_PANEL_WIDTH;
    paint(&mut app);
    let hit = app.hits.project;
    app.on_mouse_move(hit.x + hit.w / 2.0, hit.y + hit.h / 2.0);
    assert_eq!(app.pointer.hover, Hover::ProjectName);
    let more = app.hits.tree_more;
    if more.is_some() {
        assert!(app.hits.tree_tools.len() < 5);
        assert!(app.hits.tree_tools.iter().all(|(r, _)| r.y != hit.y));
    }

    // 点击「⋯」弹出系统菜单，列出被收起的按钮，顺序与工具栏中的顺序相同；
    // 悬停提示为「更多操作」。
    use crate::app::input::context_menu::{MenuCommand, MenuEntry, MenuTarget};
    let Some(more) = more else {
        std::fs::remove_dir_all(&dir).unwrap();
        return;
    };
    app.on_mouse_move(more.x + 4.0, more.y + 4.0);
    assert_eq!(app.pointer.hover, Hover::TreeMore);
    app.on_mouse_down(MouseButton::Left);
    let menu = app.overlays.context_menu.clone().unwrap();
    assert_eq!(menu.target, MenuTarget::TreeTools);
    let kept = app.hits.tree_tools.len();
    let folded: Vec<MenuCommand> = (winc_layout::folded_tools(kept).iter())
        .map(|&tool| match tool {
            TreeTool::NewFile => MenuCommand::NewFile,
            TreeTool::NewFolder => MenuCommand::NewFolder,
            TreeTool::Refresh => MenuCommand::TreeRefresh,
            TreeTool::CollapseAll => MenuCommand::TreeCollapseAll,
            TreeTool::Locate => MenuCommand::TreeLocate,
        })
        .collect();
    let items: Vec<MenuCommand> = (menu.entries.iter())
        .filter_map(|entry| match *entry {
            MenuEntry::Item(command, true) => Some(command),
            _ => None,
        })
        .collect();
    assert_eq!(items, folded);
    assert_eq!(items.last(), Some(&MenuCommand::TreeLocate));

    // 选择「折叠所有目录」的效果与点击工具栏上的对应按钮相同。
    let src = row_of(&app, "src");
    app.editor.workspace.as_mut().unwrap().toggle(src);
    app.run_menu_command(MenuCommand::TreeCollapseAll);
    let ws = app.editor.workspace.as_ref().unwrap();
    assert!(ws.rows().iter().all(|e| !e.expanded));

    std::fs::remove_dir_all(&dir).unwrap();
}
#[test]
fn a_row_that_does_not_fit_covers_the_tree_scrollbar() {
    let dir = sample_folder("overflow-scrollbar");
    let long = "a_very_long_file_name_that_does_not_fit_in_the_sidebar_at_all.txt";
    std::fs::write(dir.join(long), "").unwrap();
    for i in 0..80 {
        std::fs::write(dir.join(format!("z{i:02}.txt")), "").unwrap();
    }
    let mut app = app_with(&dir, true);
    app.panels.sidebar.width = 230.0;
    paint(&mut app);
    let row = row_of(&app, "a_very_long");
    let top = app.tree_row_top(row) + TREE_ROW / 2.0;
    let other = app.tree_row_top(row + 2) + TREE_ROW / 2.0;
    let x = app.layout.tree.right() - 3.0;

    // 名称放得下的行：滚动条仍然响应。
    app.on_mouse_move(x, other);
    assert!(
        matches!(app.pointer.hover, Hover::Scrollbar(_)),
        "{:?}",
        app.pointer.hover
    );

    // 从左边移到放不下名称的一行：经过滚动条时仍算在这一行上，名称不收起。
    app.on_mouse_move(x - 40.0, top);
    paint(&mut app);
    assert!(app.panels.tree.overflow.is_some());
    app.on_mouse_move(x, top);
    paint(&mut app);
    assert_eq!(app.pointer.hover, Hover::TreeRow(row));
    assert!(app.panels.tree.overflow.is_some());
}

#[test]
fn a_row_that_does_not_fit_stays_above_the_tree_scrollbar() {
    let dir = sample_folder("overflow-over-thumb");
    for i in 0..80 {
        let name = format!("z{i:02}_a_very_long_file_name_that_does_not_fit_in_the_sidebar.txt");
        std::fs::write(dir.join(name), "").unwrap();
    }
    let mut app = app_with(&dir, true);
    app.panels.sidebar.width = 230.0;
    paint(&mut app);
    let tree = app.layout.tree;
    let gutter = tree.right() - 4.0;

    // 从行内移到右边缘：这一行优先，也不唤出滚动条。
    let row = row_of(&app, "z05");
    let top = app.tree_row_top(row);
    app.on_mouse_move(tree.x + 60.0, top + TREE_ROW / 2.0);
    paint(&mut app);
    assert!(app.panels.tree.overflow.is_some());
    app.on_mouse_move(gutter, top + TREE_ROW / 2.0);
    paint(&mut app);
    assert_eq!(app.pointer.hover, Hover::TreeRow(row));
    assert_eq!(app.scrollbar_shown(ScrollArea::Tree), 0.0);

    // 沿边缘移到下一行：那一行还没展开，滚动条接管，拿得到。
    app.on_mouse_move(gutter, top + TREE_ROW * 1.5);
    assert!(
        matches!(app.pointer.hover, Hover::Scrollbar(_)),
        "{:?}",
        app.pointer.hover
    );
    paint(&mut app);
    assert_eq!(app.panels.tree.overflow, None);
    assert_eq!(app.scrollbar_shown(ScrollArea::Tree), 1.0);

    // 滚动时滚动条处于显示状态：写全名的一行覆盖在滑块之上，下一行不覆盖。先滚过开头几个名字
    // 较短的文件，使滑块旁边是名字放不下的行。
    app.on_mouse_move(tree.x + 60.0, tree.y + 30.0);
    app.on_wheel(MouseScrollDelta::LineDelta(0.0, -3.0));
    paint(&mut app);
    let total = app.editor.workspace.as_ref().unwrap().rows().len() as f32 * TREE_ROW;
    let thumb = crate::layout::scrollbar_thumb(tree, app.panels.tree.scroll, total).unwrap();
    let y = thumb.y + thumb.h / 2.0;
    let row = app.tree_row_at(y).unwrap();
    let rows = app.editor.workspace.as_ref().unwrap().rows();
    let name = rows[row].path.to_string_lossy();
    assert!(name.contains("a_very_long"), "{name}");
    let top = app.tree_row_top(row);
    app.on_mouse_move(tree.x + 60.0, top + TREE_ROW / 2.0);
    paint(&mut app);
    assert!(app.panels.tree.overflow.is_some());
    assert!(app.scrollbar_shown(ScrollArea::Tree) > 0.0);
    let pixel = |app: &App, x: f32, y: f32| {
        let image = app.frame.renderer.as_ref().unwrap().snapshot().unwrap();
        let (x, y) = ((x * SCALE) as usize, (y * SCALE) as usize);
        image.pixels[y * image.width as usize + x]
    };
    let x = thumb.x + thumb.w / 2.0;
    assert_eq!(pixel(&app, x, top + 4.0), pixel(&app, x - 20.0, top + 4.0));
    let below = top + TREE_ROW + 4.0;
    assert_ne!(pixel(&app, x, below), pixel(&app, x - 20.0, below));
}
#[test]
fn a_retracting_name_shares_one_background_across_the_sidebar_edge() {
    let dir = sample_folder("retract-background");
    let long = "a_very_long_file_name_that_does_not_fit_in_the_sidebar_at_all.txt";
    std::fs::write(dir.join(long), "").unwrap();
    let mut app = app_with(&dir, true);
    // 离屏测试没有窗口，名字仍要能播放过渡。
    app.panels.tree.labels.force_animation();
    app.panels.sidebar.width = 230.0;
    paint(&mut app);
    let row = row_of(&app, "a_very_long");
    let top = app.tree_row_top(row);
    let tree = app.layout.tree;
    app.on_mouse_move(tree.x + 60.0, top + TREE_ROW / 2.0);
    paint(&mut app);
    // 过渡刚开头，先跳到终态，名字才完全展开。
    app.panels.tree.labels.finish();
    paint(&mut app);

    // 移开后刚开始收回：侧栏内和溢出的那一段底色相同。
    app.on_mouse_move(
        app.layout.window.right() - 20.0,
        app.layout.window.bottom() - 40.0,
    );
    paint(&mut app);
    assert!(app.panels.tree.labels.moving());
    let image = app.frame.renderer.as_ref().unwrap().snapshot().unwrap();
    let pixel = |x: f32, y: f32| {
        let (x, y) = ((x * SCALE) as usize, (y * SCALE) as usize);
        image.pixels[y * image.width as usize + x]
    };
    let y = top + 4.0;
    let (inside, outside) = (pixel(tree.right() - 30.0, y), pixel(tree.right() + 6.0, y));
    for shift in [16, 8, 0] {
        let (a, b) = ((inside >> shift) & 0xff, (outside >> shift) & 0xff);
        assert!(a.abs_diff(b) <= 3, "{inside:x} {outside:x}");
    }
}

#[test]
fn a_retracting_name_is_not_drawn_once_the_tree_is_hidden() {
    let dir = sample_folder("label-hidden");
    let long = "a_very_long_file_name_that_does_not_fit_in_the_sidebar_at_all.txt";
    std::fs::write(dir.join(long), "").unwrap();
    let mut app = app_with(&dir, true);
    // 离屏测试没有窗口，名字仍要能播放过渡。
    app.panels.tree.labels.force_animation();
    app.panels.sidebar.width = 230.0;
    paint(&mut app);
    let row = row_of(&app, "a_very_long");
    let top = app.tree_row_top(row);
    let tree = app.layout.tree;
    app.on_mouse_move(tree.x + 60.0, top + TREE_ROW / 2.0);
    paint(&mut app);
    // 过渡刚开头，先跳到终态，名字才完全展开。
    app.panels.tree.labels.finish();
    paint(&mut app);
    app.on_mouse_move(
        app.layout.window.right() - 20.0,
        app.layout.window.bottom() - 40.0,
    );
    paint(&mut app);
    assert!(app.panels.tree.labels.moving());

    // 收起文件树面板：编辑区上方恢复背景色，不留下收回中的名字。
    app.move_panel(Panel::Files, None, 0);
    paint(&mut app);
    let image = app.frame.renderer.as_ref().unwrap().snapshot().unwrap();
    let pixel = |x: f32, y: f32| {
        let (x, y) = ((x * SCALE) as usize, (y * SCALE) as usize);
        image.pixels[y * image.width as usize + x]
    };
    let band = pixel(tree.right() + 40.0, top + 4.0);
    let below = pixel(tree.right() + 40.0, top + 4.0 + TREE_ROW * 3.0);
    assert_eq!(band, below);
}
/// 符号链接的图标左下角有箭头角标，名称和行尾与普通文件相同。
#[cfg(unix)]
#[test]
fn symbolic_links_carry_a_badge_on_the_icon() {
    let dir = sample_folder("symlink-badge");
    std::os::unix::fs::symlink(dir.join("a.txt"), dir.join("b.txt")).unwrap();
    let mut app = app_with(&dir, false);
    paint(&mut app);
    let (plain, link) = (row_of(&app, "a.txt"), row_of(&app, "b.txt"));
    assert!(app.editor.workspace.as_ref().unwrap().rows()[link].symlink);
    let image = app.frame.renderer.as_ref().unwrap().snapshot().unwrap();
    let pixel = |x: f32, y: f32| {
        let (x, y) = ((x * SCALE) as usize, (y * SCALE) as usize);
        image.pixels[y * image.width as usize + x]
    };
    // 两行的图标一段不同，行尾相同。
    let tree = app.layout.tree;
    let row = |index: usize, from: f32, to: f32| {
        let top = app.tree_row_top(index);
        let mut x = from;
        let mut pixels = Vec::new();
        while x < to {
            for dy in 0..TREE_ROW as usize {
                pixels.push(pixel(x, top + dy as f32));
            }
            x += 0.5;
        }
        pixels
    };
    assert_ne!(
        row(plain, tree.x, tree.x + 48.0),
        row(link, tree.x, tree.x + 48.0)
    );
    let end = (tree.right() - 40.0, tree.right() - 2.0);
    assert_eq!(row(plain, end.0, end.1), row(link, end.0, end.1));
    std::fs::remove_dir_all(&dir).unwrap();
}
