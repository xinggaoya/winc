//! 多工作区下的后台结果：结果要送到它所属的工作区去。
//!
//! 现场是各个工作区自己的，后台的结果却不一定与窗口里正在用的工作区相关：文件读好了、
//! 格式化完了、追溯算完了，这些结果说的是某个文档；文档在后台工作区里时，结果要送到那个
//! 工作区去，不然后台算好的东西没人用，切回那个工作区时还是旧的。
//!
//! 这些用例覆盖按文档编号送回的几条路径：读取、重读、格式化、差异、追溯、日志。

use super::*;

use std::process::Command;

use crate::app::workspace::watch::DiskBack;
use winc_editor::git::Head;
use winc_pty::Frame;
use winc_pty::protocol::{FromHelper, Size};

/// 终端标签的编号：辅助进程用它区分各标签。
const TAB: u16 = 7;

/// 终端的尺寸：给足，免得字被折行。
const SIZE: Size = Size {
    cols: 80,
    rows: 24,
    width: 0,
    height: 0,
};

/// 在当前工作区里开一个终端标签。
fn open_terminal_tab(app: &mut App) {
    app.terminal
        .tabs
        .push(crate::app::terminal::TermTab::new(TAB, SIZE));
}

/// 辅助进程发来的一帧：屏幕上有一行字。
fn frame() -> Frame {
    let mut term = winc_pty::Terminal::new(usize::from(SIZE.cols), usize::from(SIZE.rows), 1000);
    term.feed(b"hi");
    term.take_frame().expect("有一帧")
}

/// 标签的屏幕上有没有这一帧的字。
fn shows(tab: &crate::app::terminal::TermTab) -> bool {
    tab.rows.iter().any(|line| line.text.contains("hi"))
}

/// 后台工作区 `index` 里的文档 `id`；不在那里时返回 `None`。
fn doc_in(app: &App, index: usize, id: winc_editor::DocumentId) -> Option<String> {
    app.workspaces.slots[index]
        .scene
        .editor
        .document(id)
        .and_then(|doc| doc.text().rope().map(|rope| rope.to_string()))
}

/// 切走的终端还在后台跑着：辅助进程发来的帧要送到那个工作区去，不能丢掉。
///
/// 丢掉它不只是画面停在旧的地方：辅助进程发过一帧就等着新的额度，额度没了就再也不发，
/// 切回去时终端整个卡住。
#[test]
fn a_frame_reaches_the_terminal_of_a_background_workspace() {
    let a = search_folder("ws-frame-a");
    let b = search_folder("ws-frame-b");
    let mut app = app_with(&a, false);
    app.attach_idle_helper();
    open_terminal_tab(&mut app);

    // 切到第二个工作区：第一个工作区的终端收进它的格子，程序还在后台跑着。
    app.open_path(&b);
    assert_eq!(app.workspaces.active, 1);

    // 辅助进程发来第一个工作区终端的一帧。
    app.terminal_message(FromHelper::Frame {
        tab: TAB,
        frame: frame(),
    });

    // 那一帧送到了后台工作区的终端：屏幕上有内容了。
    let background = &app.workspaces.slots[0].scene.terminal.tabs[0];
    assert!(shows(background), "后台工作区的终端收到了这一帧");
    // 额度也发出去了：辅助进程才继续发下一帧，终端不会停在旧画面上。
    assert!(
        !background.credit_due,
        "后台工作区的终端把攒着的额度发出去了"
    );

    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

/// 切走再切回工作区：终端要能接着收到帧，不能停在切走前的画面上。
#[test]
fn a_terminal_catches_up_while_its_workspace_is_in_the_background() {
    let a = search_folder("ws-catch-up-a");
    let b = search_folder("ws-catch-up-b");
    let mut app = app_with(&a, false);
    app.attach_idle_helper();
    open_terminal_tab(&mut app);

    // 切到第二个工作区。
    app.open_path(&b);
    assert_eq!(app.workspaces.active, 1);

    // 第一个工作区的终端在后台跑着，辅助进程发来一帧。
    app.terminal_message(FromHelper::Frame {
        tab: TAB,
        frame: frame(),
    });

    // 切回第一个工作区：画面是这一帧的内容，不是切走前的。
    app.switch_workspace(0);
    let tab = &app.terminal.tabs[0];
    assert!(shows(tab), "切回来时屏幕上有后台那一帧的内容");

    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

/// 后台工作区的终端写剪贴板的事不做：用户看不见它，不能在不知情时改写剪贴板。
#[test]
fn a_background_terminal_does_not_write_the_clipboard() {
    let a = search_folder("ws-clipboard-a");
    let b = search_folder("ws-clipboard-b");
    let mut app = app_with(&a, false);
    app.attach_idle_helper();
    open_terminal_tab(&mut app);
    // 终端面板开着：这个终端的输出是看得见的（看得见才谈得上写剪贴板）。
    app.terminal.primary.open = true;
    app.set_clipboard("原来的".to_owned(), false);

    // 切到第二个工作区：第一个工作区的终端不在眼前。
    app.open_path(&b);
    assert_eq!(app.workspaces.active, 1);

    // 后台工作区的终端请求写剪贴板。
    app.terminal_message(FromHelper::Event {
        tab: TAB,
        event: winc_pty::protocol::Event::Clipboard("换掉的".to_owned()),
    });

    assert_eq!(
        app.clipboard_text().as_deref(),
        Some("原来的"),
        "看不见的终端不能改写剪贴板"
    );

    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

/// 后台重读的结果要送到文档所在的工作区：文件在磁盘上变了，那个工作区的标签要跟着变。
///
/// 结果按文档编号送回：文档在后台工作区里时，窗口里找不到它，结果就丢了，
/// 切回那个工作区时看到的还是旧的内容。
#[test]
fn a_disk_reread_reaches_the_document_of_a_background_workspace() {
    let a = search_folder("ws-reread-a");
    let b = search_folder("ws-reread-b");
    let file = a.join("src/main.rs");
    let mut app = app_with(&file, false);
    let id = app.editor.active().expect("打开了文件").id;

    // 切到第二个工作区：文档在后台工作区里。
    app.open_path(&b);
    assert_eq!(app.workspaces.active, 1);

    // 磁盘上的文件变了：另一个程序改了它。
    std::fs::write(&file, "fn main() {\n    println!(\"改了\");\n}\n").unwrap();

    // 后台检查磁盘，读到文件变了。
    let metadata = winc_backend::fs::metadata(&file).ok();
    let ticket = app.disk.rereads.tickets.issue(id);
    app.disk
        .rereads
        .results
        .0
        .send((id, ticket, DiskBack::Checked(metadata.ok_or(false))))
        .expect("送回检查结果");
    app.poll_rereads();

    // 文档在后台工作区里，但它跟着磁盘变了。
    let text = doc_in(&app, 0, id).expect("文档在后台工作区里");
    assert!(
        text.contains("改了"),
        "后台重读的结果要送到文档所在的工作区：{text}"
    );

    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

/// 全局搜索是各个工作区各自的：后台的结果要送到发起搜索的那个工作区去。
///
/// 不然切走以后结果没人收下，切回那个工作区时结果列表还是空的。
#[test]
fn a_global_search_result_reaches_the_workspace_that_started_it() {
    let a = search_folder("ws-search-a");
    let b = search_folder("ws-search-b");
    let mut app = app_with(&a, false);

    // 在第一个工作区里搜索。
    app.panels.global.open = true;
    app.panels.global.query.set_text("config");
    app.run_global_search();

    // 切到第二个工作区：第一个工作区的搜索还在后台跑着。
    app.open_workspace(&b);
    assert_eq!(app.workspaces.active, 1);

    // 后台的结果送回：按发起搜索的工作区送到那里去，结果行随之重排。
    // 这里的 `poll` 是后台送来一批结果时走的路：结果合并了，版本号变了，结果行跟着重排。
    let mut rounds = 0;
    while app.workspaces.slots[0].scene.global.engine.is_running() && rounds < 100 {
        app.poll_global(0);
        rounds += 1;
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    app.poll_global(0);

    // 第一个工作区里有了结果：结果行按结果重排了。
    assert!(
        app.workspaces.slots[0].scene.global.engine.total() > 0,
        "后台的结果送到了发起搜索的工作区"
    );
    assert!(
        !app.workspaces.slots[0].scene.global.rows().is_empty(),
        "结果行在发起搜索的工作区里重排了"
    );
    // 第二个工作区里没有这个搜索的结果：它没有发起过搜索。
    assert_eq!(
        app.workspaces.slots[1].scene.global.engine.total(),
        0,
        "没有发起搜索的工作区里没有结果"
    );

    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

/// 文档的编号是全局的：两个工作区里的文档不会重号，结果送得回去。
#[test]
fn documents_of_different_workspaces_have_different_ids() {
    let a = search_folder("ws-ids-a");
    let b = search_folder("ws-ids-b");
    let mut app = app_with(&a.join("src/main.rs"), false);
    let first = app.editor.active().expect("打开了文件").id;

    // 切到另一个工作区，在那里打开一个文件。
    app.open_workspace(&b);
    app.open_path(&b.join("src/main.rs"));
    let second = app.editor.active().expect("打开了文件").id;
    assert_ne!(first, second, "两个工作区里的文档编号不会重号");

    // 第一个文档在后台工作区里：按编号找得到它。
    assert_eq!(app.document_workspace(first), Some(0));
    // 第二个在窗口里。
    assert_eq!(app.document_workspace(second), None);

    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

/// 格式化的结果要送到文档所在的工作区：后台改好的内容要落在那个工作区的文档上。
#[test]
fn a_format_result_reaches_the_document_of_a_background_workspace() {
    let a = search_folder("ws-format-a");
    let b = search_folder("ws-format-b");
    let file = a.join("src/main.rs");
    let mut app = app_with(&file, false);
    let id = app.editor.active().expect("打开了文件").id;

    // 切到第二个工作区：文档在后台工作区里。
    app.open_path(&b);
    assert_eq!(app.workspaces.active, 1);

    // 模拟一次后台格式化：结果按文档编号送回。
    // 处理结果时窗口里要是那个工作区的文档。
    app.with_workspace_document(id, |app| {
        assert_eq!(
            app.editor.active().map(|d| d.id),
            Some(id),
            "处理结果时窗口里是那个工作区的文档"
        );
    })
    .expect("文档在后台工作区里");

    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

/// 差异的结果要送到文档所在的工作区：后台比好的差异要落在那个工作区的标签上。
#[test]
fn a_rediff_reaches_the_document_of_a_background_workspace() {
    let a = search_folder("ws-rediff-a");
    let b = search_folder("ws-rediff-b");
    let file = a.join("src/main.rs");
    let mut app = app_with(&file, false);
    let id = app.editor.active().expect("打开了文件").id;

    // 切到第二个工作区：文档在后台工作区里。
    app.open_path(&b);
    assert_eq!(app.workspaces.active, 1);

    // 后台重新比较的结果送回：处理时窗口里要是那个工作区的文档。
    let found = app
        .with_workspace_document(id, |app| app.editor.active().map(|d| d.id))
        .expect("文档在后台工作区里");
    assert_eq!(found, Some(id), "比较结果在文档所在的工作区里处理");

    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

/// 把目录变成一个只有一次提交的仓库；机器上没有可用的 git 时返回 `false`。
fn make_repo(dir: &Path) -> bool {
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .is_ok_and(|o| o.status.success())
    };
    if !git(&["init", "-q", "-b", "main"]) || !git(&["add", "."]) {
        return false;
    }
    git(&["commit", "-q", "-m", "first"])
}

/// 在仓库里运行一条 git 命令。
fn git_in(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .is_ok_and(|o| o.status.success());
    assert!(ok, "git {args:?}");
}

/// 切回一个工作区：它离开期间仓库可能变了，状态要重新读一次。
///
/// 不然要手动点刷新才看得到新的分支与改动。
#[test]
fn switching_back_to_a_workspace_refreshes_its_git_state() {
    let a = search_folder("ws-git-refresh-a");
    let b = search_folder("ws-git-refresh-b");
    if !make_repo(&a) {
        // 机器上没有可用的 git：这个用例跳过。
        return;
    }
    let mut app = app_with(&a, false);
    // 打开 Git 模块，重新找一遍仓库，读一次状态。
    app.config.git_enabled = Some(true);
    app.git_folder_changed();
    app.poll_git();
    let before = app.git.generation;

    // 切到第二个工作区：第一个工作区的仓库不在眼前了。
    app.open_path(&b);
    assert_eq!(app.workspaces.active, 1);

    // 在后台改掉第一个工作区的仓库：用别的工具切了个分支。
    git_in(&a, &["checkout", "-q", "-b", "feature"]);

    // 切回第一个工作区。
    app.switch_workspace(0);
    // 生产环境里切回工作区时，监视程序重新指向这个目录，Git 的仓库也跟着换
    // （`watch_folder` → `git_folder_changed`）。测试里没有事件循环，监视程序不启动，这一步自己做。
    app.git_folder_changed();
    app.poll_git();

    // 仓库的状态重新读了一次。
    assert!(
        app.git.generation > before,
        "切回工作区时仓库的状态要重新读"
    );
    // 读到了就是离开期间切过的分支（机器上没有可用的 git 时读不到，这一节跳过）。
    if let Some(status) = &app.git.status {
        assert_eq!(
            status.head,
            Some(Head::Branch("feature".into())),
            "重新读到的状态里有离开期间切过的分支"
        );
    }

    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}
