//! Git 更改列表的跨平台显示模式测试，不依赖外部 Git 进程。

use super::*;
use winc_editor::git::{Change, Entry, Status};

/// 暂存区视图按暂存区和工作区分组；切换视图只改变分组，不改变仓库状态。
#[test]
fn staging_groups_partition_index_and_worktree_changes() {
    use crate::app::CommitGroup::{Changes, Conflicts, Staged, Untracked};

    let folder = sample_folder("git-staging-groups");
    let mut app = app_with(&folder, false);
    app.settings_toggle(crate::layout::Setting::GitModule);
    let root = app.editor.root().unwrap().to_path_buf();
    let status = Status {
        entries: [
            ("src/added.rs", Some(Change::Added), None),
            ("src/modified.rs", None, Some(Change::Modified)),
            (
                "src/partial.rs",
                Some(Change::Modified),
                Some(Change::Modified),
            ),
            ("src/untracked.rs", None, Some(Change::Untracked)),
            ("src/conflict.rs", None, Some(Change::Conflicted)),
        ]
        .into_iter()
        .map(|(path, staged, unstaged)| Entry {
            path: root.join(path),
            from: None,
            staged,
            unstaged,
            is_dir: false,
            is_submodule: false,
        })
        .collect(),
        ..Status::default()
    };
    app.git.root = Some(root);
    app.git.status = Some(status.clone());
    app.settings_toggle(Setting::GitStagingArea);

    let rows = app.commit_rows();
    assert_eq!(rows.group(Staged), [0, 2]);
    assert_eq!(rows.group(Changes), [1, 2, 3]);
    assert_eq!(rows.group(Conflicts), [4]);
    assert!(rows.group(Untracked).is_empty());

    // 显式切回勾选式会重新分组，但不能改动暂存区或工作区的状态。
    app.settings_toggle(Setting::GitStagingArea);
    let rows = app.commit_rows();
    assert!(rows.group(Staged).is_empty());
    assert_eq!(rows.group(Changes), [0, 1, 2]);
    assert_eq!(rows.group(Untracked), [3]);
    assert_eq!(app.git.status.as_ref(), Some(&status));

    std::fs::remove_dir_all(&folder).unwrap();
}

/// Git 面板铺满窗口宽度：左栏、编辑区和右栏都在它上面，三栏的底边与面板的上沿对齐，
/// 面板不伸到右栏里面，两者不重叠。
#[test]
fn the_git_panel_spans_the_window_and_the_right_column_ends_above_it() {
    let dir = sample_folder("git-panel-width");
    let mut app = app_with(&dir, false);
    app.settings_toggle(crate::layout::Setting::GitModule);
    let root = app.editor.root().unwrap().to_path_buf();
    app.git.root = Some(root);
    app.config.git_log_placement = Some(winc_config::LogPlacement::Panel);
    app.git.panel.docked = true;
    app.git_show_log();
    paint(&mut app);
    assert!(app.git_panel_shown(), "Git 面板没有显示出来");

    let (panel, right) = (app.layout.git_panel, app.layout.right);
    // 面板铺满窗口宽度，两侧各留窗口的留白。
    assert_eq!(panel.x, crate::theme::ISLAND_MARGIN);
    assert_eq!(
        panel.right(),
        app.layout.window.right() - crate::theme::ISLAND_MARGIN
    );
    // 右栏在面板上方收住，不伸到面板里面。
    assert!(
        right.bottom() <= panel.y,
        "右栏伸到了面板里面：{right:?} {panel:?}"
    );
    for slot in &app.layout.right_panels[..app.layout.right_count] {
        assert!(
            slot.card.bottom() <= panel.y,
            "右栏里的面板伸到了 Git 面板里面：{slot:?}"
        );
    }
    // 三栏的底边齐平，都在面板上方。
    assert_eq!(right.bottom(), app.layout.sidebar.bottom());
    assert_eq!(right.bottom(), app.layout.editor.bottom());
    // 提交视图按变矮的右栏排版，内容不越过面板的上沿。
    let commit = app.commit_card();
    assert!(
        commit.bottom() <= panel.y,
        "提交视图伸到了 Git 面板里面：{commit:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
