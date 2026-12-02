//! 辅助进程 `winc-pty`：启动、重启和停止，同步面板尺寸和配色，收它发来的帧和回滚缓冲。

use super::*;
use crate::app::NoticeKind;

pub(in crate::app) mod start;

pub(in crate::app) use start::{
    Integration, Launch, bytes_path, default_shell_applies, environment, launch, os_bytes,
    reported_path, terminal_path,
};
use start::{helper_path, integration_dir, local_cwd};

/// 收掉一个工作区的终端面板：标签、等着建的标签都清掉，面板收起。
///
/// 保留面板高度和检测到的 shell：前者与面板无关（下次打开还是这个高度），后者与面板无关
/// （设置中的「默认 Shell」菜单仍需列出）。
fn reset_terminal_panel(panel: &mut TerminalPanel) {
    *panel = TerminalPanel {
        height: panel.height,
        shells: std::mem::take(&mut panel.shells),
        shells_detected: panel.shells_detected,
        ..TerminalPanel::default()
    };
}

/// 辅助进程没了：这个工作区里的终端都死了，标出来让用户能重新开始。
///
/// 标签和主程序这边的最后一屏留着，标签栏上写「终端组件已退出」，按 ↩ 或点「重新启动」重来
/// （见 [`App::restart_terminal_tab`]）。
fn mark_helper_gone(panel: &mut TerminalPanel) {
    panel.find = None;
    panel.errors = None;
    panel.link = None;
    panel.requests.clear();
    panel.resize_due = None;
    panel.crashed = !panel.tabs.is_empty();
    if !panel.crashed {
        panel.error = Some(winc_i18n::t!("terminal-helper-exited").into());
    }
}

impl App {
    /// 竖向终端列表的区域，包含新建入口和终端条目；分栏时是正在用的一栏的。
    pub(crate) fn terminal_tab_list(&self) -> Option<Rect> {
        self.terminal_tab_list_in(self.terminal_group_card_in(self.layout.terminal))
    }

    /// 一栏在 `card` 时竖向终端列表的区域。
    fn terminal_tab_list_in(&self, card: Rect) -> Option<Rect> {
        if self.terminal_in_editor() {
            return None;
        }
        let shown = self
            .terminal
            .strip
            .position
            .share(self.config.terminal_vertical_tabs == Some(true));
        if shown <= 0.0 {
            return None;
        }
        let top = card.y + header_height(card);
        // 约容纳 8 个汉字和关闭按钮，窄面板最多使用三分之一的宽度。
        let width = (card.w / 3.0).min(144.0).floor();
        (width > 0.0 && card.bottom() > top).then(|| {
            Rect::new(
                card.right() - width * shown,
                top,
                width,
                card.bottom() - top,
            )
        })
    }

    /// 竖向列表中的终端条目区域，顶部留给新建入口。
    pub(crate) fn terminal_tab_rows(&self) -> Option<Rect> {
        let list = self.terminal_tab_list()?;
        let top =
            (list.y + crate::theme::TREE_ROW + strip::TAB_GAP + strip::LIST_GAP).min(list.bottom());
        Some(Rect::new(list.x, top, list.w, list.bottom() - top))
    }

    /// 终端内容使用的面板范围，含顶部工具栏的高度，扣除竖向标签列表。
    pub(crate) fn terminal_content_card(&self) -> Rect {
        self.terminal_content_card_in(self.layout.terminal)
    }

    /// 面板在 `card` 时终端内容使用的范围（见 [`Self::terminal_content_card`]）。
    pub(crate) fn terminal_content_card_in(&self, card: Rect) -> Rect {
        let card = self.terminal_whole_card_in(card);
        let Some(tab) = self.terminal.tab().filter(|t| t.pane_count() > 1) else {
            return card;
        };
        let cards = super::split::pane_cards(card, &tab.pane_shares(), self.terminal_right());
        cards.get(tab.pane_at()).copied().unwrap_or(card)
    }

    /// 面板中除去竖排标签列表的部分，拆分前的整块。
    pub(crate) fn terminal_whole_card(&self) -> Rect {
        self.terminal_whole_card_in(self.layout.terminal)
    }

    /// 面板在 `card` 时正在用的一栏中除去竖排标签列表的部分。
    fn terminal_whole_card_in(&self, card: Rect) -> Rect {
        let card = self.terminal_group_card_in(card);
        Rect {
            w: (self.terminal_tab_list_in(card)).map_or(card.w, |list| list.x - card.x),
            ..card
        }
    }

    /// 面板里放网格的区域。
    ///
    /// 网格上面还有内容时贴着面板下边（[`grid_rect`]）；没有内容时和备用屏贴着标签栏，零头留在
    /// 下面，此时增减行数不会有历史行进出网格，拖动分隔条时内容也不会跳。网格装满后切换到贴着下边
    /// 时，原来的第一行成为零头处的半行，位置不变。
    pub(crate) fn terminal_grid(&self) -> Rect {
        let card = self.terminal_content_card();
        let grid = grid_rect(card, self.fonts.terminal_line_height);
        let below = |tab: &TermTab| tab.view_top() > 0 && !tab.modes.has(Modes::ALT_SCREEN);
        if self.terminal.tab().is_some_and(below) {
            return grid;
        }
        Rect {
            y: card.y + header_height(card),
            ..grid
        }
    }

    /// 显示终端内容的区域：从标签栏下沿到网格下沿，左右与网格相同。
    pub(crate) fn terminal_view(&self) -> Rect {
        let grid = self.terminal_grid();
        let top = self.terminal_body_top();
        Rect::new(grid.x, top, grid.w, grid.bottom() - top)
    }

    /// 前台终端的终端区上沿：标签栏的下沿；面板在右侧、拆分成上下排时是它那一块的上沿。
    fn terminal_body_top(&self) -> f32 {
        let card = self.terminal_content_card();
        card.y + header_height(card)
    }

    /// 视口最上面露出的显示行和它上沿的窗口坐标（对齐物理像素，文字不因滚动变模糊）。
    pub(crate) fn terminal_origin(&self) -> (u64, f32) {
        let top = self.terminal_body_top();
        let Some((first, cut)) = self.terminal.tab().map(TermTab::viewport) else {
            return (0, top);
        };
        let scale = (self.frame.renderer.as_ref()).map_or(1.0, cpui_render::Renderer::scale);
        let y = top - cut * self.fonts.terminal_line_height;
        (first, (y * scale).round() / scale)
    }

    /// 吸顶行露出的区域：紧贴标签栏，被下一条命令的提示符顶上去时变矮。
    pub(crate) fn terminal_sticky_band(&self) -> Rect {
        let card = self.terminal_content_card();
        let lh = self.fonts.terminal_line_height;
        let push = self.terminal.tab().map_or(0.0, TermTab::sticky_push);
        Rect::new(
            card.x,
            card.y + header_height(card),
            card.w,
            lh * (1.0 - push),
        )
    }

    /// 启动辅助进程（已经在跑时什么也不做）。
    ///
    /// 终端标签在握手以后、知道面板尺寸时再建
    /// （[`App::sync_terminal`]）。
    pub(super) fn start_terminal(&mut self) {
        self.detect_terminal_shells();
        if self.terminal_client.is_some() {
            return;
        }
        #[cfg(windows)]
        if !crate::windows::has_conpty() {
            self.terminal.error = Some(winc_i18n::t!("terminal-needs-conpty").into());
            return;
        }
        let Some(path) = helper_path() else {
            eprintln!("winc: 未找到 winc-pty（开发环境下请先运行 cargo build -p winc-pty）");
            self.terminal.error = Some(winc_i18n::t!("terminal-helper-missing").into());
            return;
        };
        let proxy = self.link.proxy.clone();
        let wake = move || {
            if let Some(proxy) = &proxy {
                let _ = proxy.send_event(UserEvent::Terminal);
            }
        };
        match Client::start(&path, wake) {
            Ok(client) => {
                client.send(&ToHelper::Theme(theme_colors(&self.palette)));
                self.terminal_client = Some(client);
                self.terminal.error = None;
            }
            Err(error) => {
                let error = error.to_string();
                self.terminal.error =
                    Some(winc_i18n::t!("terminal-helper-start-failed", error = error));
            }
        }
    }

    /// 把等着发出去的新尺寸发出去（上一个尺寸的帧回来了，或者等待时间已到）；返回下一次
    /// 需要唤醒的时刻。
    pub(crate) fn terminal_resize_tick(&mut self, now: Instant) -> Option<Instant> {
        let due = self.terminal.resize_due?;
        if now < due {
            return Some(due);
        }
        // 先清掉：面板收起了、辅助进程退出了时 `sync_terminal` 什么也不做就返回，过了点的时刻
        // 如果保留，每次都会返回它，使事件循环一直空转；需要继续等待时 `sync_terminal` 会重新
        // 记上。
        self.terminal.resize_due = None;
        self.sync_terminal();
        self.terminal.resize_due
    }

    /// 光标在空行行首藏够了（见 [`TermTab::settle`]）：画出来；返回下一次要醒来的时刻。
    pub(crate) fn terminal_settle_tick(&mut self, now: Instant) -> Option<Instant> {
        let mut due = None;
        let mut redraw = false;
        let t = &mut self.terminal;
        for at in 0..t.group_count() {
            if !t.group_shown(at) {
                continue;
            }
            let tab = if at == t.group_at {
                t.tabs.get_mut(t.active)
            } else {
                let group = &mut t.groups[at];
                group.tabs.get_mut(group.active)
            };
            let Some(tab) = tab else { continue };
            let mut settle = |tab: &mut TermTab| {
                if let Some(at) = tab.settle.map(|at| at + SETTLE) {
                    if now < at {
                        due = earliest(due, Some(at));
                    } else {
                        tab.settle = None;
                        redraw = true;
                    }
                }
            };
            settle(tab);
            if let Some(split) = &mut tab.split {
                split.others.iter_mut().for_each(settle);
            }
        }
        if redraw {
            self.request_redraw();
        }
        due
    }

    /// 开始、停止拖分隔条：拖的时候正在看的标签先把网格上面一屏的历史行取来（`TermTab::ahead`）。
    pub(crate) fn terminal_dragging(&mut self, dragging: bool) {
        if let Some(tab) = self.terminal.tab_mut() {
            tab.ahead = dragging;
        }
        if dragging {
            self.fetch_terminal_history();
        }
    }

    /// 辅助进程意外退出了：标签和主程序这边的最后一屏留着，标签栏上写「终端组件已退出」，按 ↩
    /// 或点「重新启动」重来（[`App::restart_terminal_tab`]）。
    pub(in crate::app) fn terminal_helper_gone(&mut self) {
        self.terminal_client = None;
        self.helper_ready = false;
        // 辅助进程是窗口共用的：各个工作区里的终端都跟着它一起没了，标出来让用户能重新开始。
        mark_helper_gone(&mut self.terminal);
        for slot in &mut self.workspaces.slots {
            mark_helper_gone(&mut slot.terminal);
        }
        if self.focus == Focus::TerminalFind {
            self.focus = Focus::Terminal;
        }
        let t = &mut self.terminal;
        t.crashed = t.tab_count() > 0;
        if !t.crashed {
            t.error = Some(winc_i18n::t!("terminal-helper-exited").into());
        }
    }

    /// 重新开始正在看的标签需不需要先确认：伪终端断开时里面的程序可能还在运行，重新开始会结束
    /// 它们；是否正在运行不一定查得到（Windows 上没有前台进程），所以一律确认。
    pub(in crate::app) fn terminal_restart_needs_confirm(&self) -> bool {
        let t = &self.terminal;
        self.window.handle.is_some()
            && !t.crashed
            && self.config.terminal_confirm_close != Some(false)
            && t.tab()
                .is_some_and(|tab| tab.ended == Some(TabEnd::Disconnected))
    }

    /// 用户要重新开始（点按钮、按 ↩）：需要时先确认（[`App::terminal_restart_needs_confirm`]）。
    pub(in crate::app) fn request_terminal_restart(&mut self) {
        let Some(id) = (self.terminal_restart_needs_confirm())
            .then(|| self.terminal.tab().map(|tab| tab.id))
            .flatten()
        else {
            self.restart_terminal_tab();
            return;
        };
        let message = winc_i18n::t!("terminal-restart-confirm");
        let detail = winc_i18n::t!("terminal-restart-confirm-detail");
        let action = winc_i18n::t!("terminal-restart-confirm-action");
        self.show_confirm(message, detail, action, move |ok| {
            ok.then_some(UserEvent::TerminalRestart(id))
        });
    }

    /// 确认框上确认了重新开始编号是 `id` 的标签。
    pub(crate) fn confirmed_terminal_restart(&mut self, id: u16) {
        let Some(at) = self.terminal.group_of(id) else {
            return;
        };
        self.with_terminal_group(at, |app| {
            if let Some(index) = app.terminal.index_of(id) {
                app.terminal.active = index;
                app.restart_terminal_tab();
            }
        });
    }

    /// 重新开始：辅助进程退出了时所有标签在各自最后的目录里重开；shell 退出了或者伪终端断开了时
    /// 只重开正在看的这一个，还在原来的位置。
    pub(in crate::app) fn restart_terminal_tab(&mut self) {
        // 正在改的名字先定下来：重开以后标签换了编号，输入框找不到它了。
        self.finish_terminal_rename(true);
        let t = &mut self.terminal;
        if t.crashed {
            t.crashed = false;
            // 重开以后还看着原来看的那一个，各标签回到原来的那一栏。运行配置的标签不重开，
            // 程序由用户决定是否再次运行。
            let focused = t.tab().map(|tab| tab.id);
            let (mut wanted, mut columns, mut active) = (Vec::new(), Vec::new(), 0);
            for at in 0..t.group_count() {
                let tabs = match t.groups.get_mut(at) {
                    Some(group) if at != t.group_at => {
                        group.active = 0;
                        std::mem::take(&mut group.tabs)
                    }
                    _ => std::mem::take(&mut t.tabs),
                };
                for tab in tabs.into_iter().filter(|tab| tab.run.is_none()) {
                    if Some(tab.id) == focused {
                        active = wanted.len();
                    }
                    columns.push(at);
                    wanted.push(tab);
                }
            }
            t.want_active = Some(active);
            t.want_names = wanted.iter().map(|tab| tab.name.clone()).collect();
            t.want_shells = wanted.iter().map(|tab| tab.shell.clone()).collect();
            t.want_into.clear();
            t.want_editor.clear();
            t.want_groups = if t.groups.is_empty() {
                Vec::new()
            } else {
                columns
            };
            t.want = wanted.into_iter().map(|tab| tab.cwd).collect();
            if t.want.is_empty() {
                t.want.push(Vec::new());
            }
            t.active = 0;
            self.start_terminal();
            self.relayout();
            self.request_redraw();
            return;
        }
        let index = t.active;
        let count = t.tabs.len();
        let Some(tab) = t.tabs.get(index) else {
            return;
        };
        if let Some(config) = tab.run.clone() {
            self.start_run(config);
            return;
        }
        let (cwd, name, old, shell) =
            (tab.cwd.clone(), tab.name.clone(), tab.id, tab.shell.clone());
        if t.editor_document().is_some() {
            t.split_into = Some(old);
        }
        // 先建新的再关旧的：关掉最后一个标签时辅助进程跟着退出（见 `close_terminal_tab_now`），
        // 只有这一个标签时不必为了重开换一个辅助进程。
        self.new_terminal_tab_with(cwd, shell);
        self.close_terminal_now(old);
        let t = &mut self.terminal;
        // 新标签排在最后，挪回原来的位置，名字不变（辅助进程还没准备好、标签还没建出来时名字
        // 跟着等着建的标签走，位置不挪）。
        if t.tabs.len() == count {
            let mut tab = t.tabs.pop().expect("刚建的");
            tab.name = name;
            t.tabs.insert(index, tab);
            t.active = index;
        } else if let Some(at) = t.want.len().checked_sub(1) {
            t.want_names.resize(at, String::new());
            t.want_names.push(name);
        }
    }

    /// 关掉终端模块：辅助进程连同里面的 shell 一起结束，面板收起。
    ///
    /// 保留面板高度和检测到的 shell；后者与面板无关，设置中的「默认 Shell」菜单仍需列出。
    pub(crate) fn stop_terminal(&mut self) {
        // 连接放掉，辅助进程自己退出，里面的 shell 跟着结束。
        self.terminal_client = None;
        self.helper_ready = false;
        // 各个工作区里的终端都跟着辅助进程一起没了：面板都收起来。
        reset_terminal_panel(&mut self.terminal);
        for slot in &mut self.workspaces.slots {
            reset_terminal_panel(&mut slot.terminal);
        }
        // 终端里的文档拆出来：它们不再是终端的一部分，成为普通的标签。
        let documents: Vec<_> = self
            .terminal
            .groups
            .iter()
            .filter_map(|group| group.editor)
            .collect();
        for document in documents {
            self.detach_terminal_editor_document(document);
        }
        if self.focus.in_terminal() {
            self.focus = Focus::Editor;
        }
        self.relayout();
        self.request_redraw();
    }

    /// 主题变了：告诉辅助进程，程序再来问颜色时答新的。
    pub(crate) fn terminal_theme_changed(&mut self) {
        if let Some(client) = &self.terminal_client {
            client.send(&ToHelper::Theme(theme_colors(&self.palette)));
        }
    }

    /// 网格放得下几列几行，以及像素尺寸（物理像素，程序查询时回答它）。
    pub(in crate::app) fn terminal_size(&self) -> Size {
        self.grid_size(self.terminal_content_card())
    }

    /// 内容范围为 `card` 的终端网格放得下几列几行，以及像素尺寸（见 [`Self::terminal_size`]）。
    pub(in crate::app) fn grid_size(&self, card: Rect) -> Size {
        let grid = grid_rect(card, self.fonts.terminal_line_height);
        let cols = (grid.w / self.metrics.terminal_cell).floor().max(2.0);
        let rows = (grid.h / self.fonts.terminal_line_height).floor().max(1.0);
        let scale = self
            .frame
            .renderer
            .as_ref()
            .map_or(1.0, cpui_render::Renderer::scale);
        Size {
            cols: cols.min(f32::from(u16::MAX)) as u16,
            rows: rows.min(f32::from(u16::MAX)) as u16,
            width: (cols * self.metrics.terminal_cell * scale) as u16,
            height: (rows * self.fonts.terminal_line_height * scale) as u16,
        }
    }

    /// 终端的大小是否正随拖动分隔条或侧栏、面板的动画持续变化。
    fn terminal_layout_moving(&self) -> bool {
        self.text_width_changing()
            || matches!(
                self.pointer.drag,
                crate::app::Drag::TerminalSplit { .. }
                    | crate::app::Drag::TerminalGroupSplit { .. }
            )
    }

    /// 正在用的一栏的网格放不下一整行的零头（见 [`grid_slack`]）。
    fn terminal_slack(&self) -> f32 {
        let card = self.terminal_group_card_in(self.layout.terminal);
        grid_slack(card, self.fonts.terminal_line_height)
    }

    /// 按正在用的一栏的大小记下各标签显示几行，并把新尺寸告诉正在看的标签；返回下一次要补发
    /// 尺寸的时刻（见 `TerminalPanel::resize_due`）。
    ///
    /// 布局在动或大小连续变化时先不发，稳定满 `RESIZE_SETTLE` 后发一次，静止后的单次变化立即发；
    /// 每个标签同时只有一个尺寸在路上。只改正在看的标签：改宽度要重排整个回滚缓冲（一万行约
    /// 11 ms）。
    fn size_terminal_group(&mut self, now: Instant) -> Option<Instant> {
        let size = self.terminal_size();
        let slack = self.terminal_slack();
        for tab in &mut self.terminal.tabs {
            tab.shown = usize::from(size.rows);
            tab.slack = slack;
        }
        if !self.helper_ready {
            return None;
        }
        // 拆分过的标签：各终端按自己那一块的大小。
        let count = self.terminal.tab().map_or(1, TermTab::pane_count);
        let sizes: Vec<(u16, Size)> = (0..count)
            .filter_map(|at| {
                self.with_terminal_pane(at, |app| {
                    let id = app.terminal.tab()?.id;
                    Some((id, app.terminal_size()))
                })
            })
            .collect();
        let moving = self.terminal_layout_moving();
        let t = &mut self.terminal;
        let client = self.terminal_client.as_ref()?;
        let tab = t.tabs.get_mut(t.active)?;
        let mut due = None;
        let mut resize = |tab: &mut TermTab| {
            let size = (sizes.iter())
                .find(|(id, _)| *id == tab.id)
                .map_or(size, |(_, size)| *size);
            tab.shown = usize::from(size.rows);
            let last = tab.settling;
            let changed = last.is_none_or(|(seen, _)| seen != size);
            if changed {
                tab.settling = Some((size, now));
            }
            if tab.size == size || tab.ended.is_some() {
                return;
            }
            // 静止之后的单次变化（例如收起侧栏）立即发；仍在变化、或刚变化过时等它稳定。
            let quiet = last.is_none_or(|(_, at)| now >= at + RESIZE_SETTLE);
            let settled = tab
                .settling
                .is_some_and(|(_, at)| now >= at + RESIZE_SETTLE);
            if moving || !(changed && quiet || settled) {
                let at = tab.settling.map_or(now, |(_, at)| at);
                due = earliest(due, Some(at + RESIZE_SETTLE));
                return;
            }
            match tab.resizing {
                Some(sent) if now < sent + RESIZE_WAIT => {
                    due = earliest(due, Some(sent + RESIZE_WAIT));
                }
                _ => {
                    tab.size = size;
                    tab.resizing = Some(now);
                    client.send(&ToHelper::Resize { tab: tab.id, size });
                }
            }
        };
        resize(tab);
        if let Some(split) = &mut tab.split {
            split.others.iter_mut().for_each(&mut resize);
        }
        due
    }

    /// 排版之后：要新建标签时建；尺寸变了告诉每个标签；往上翻着缺历史行时取回来。
    pub(in crate::app) fn sync_terminal(&mut self) {
        let shown = (0..self.terminal.group_count()).any(|at| self.terminal.group_shown(at));
        // 编辑区有终端、或要在编辑区新建终端时，面板收起也要建标签。
        let editor_waiting = !self.terminal.want.is_empty()
            && (self
                .terminal
                .groups
                .iter()
                .any(|group| group.editor.is_some())
                || self.terminal.want_editor.iter().any(Option::is_some));
        if !shown && !editor_waiting {
            return;
        }
        // 临时换进了别的栏：标签要建在正在用的一栏里，换回来以后再排。
        if self.terminal.borrowed {
            self.terminal.resync = true;
            return;
        }
        // 各栏按自己的大小，正在用的一栏最后排。
        let now = Instant::now();
        let focused = self.terminal.group_at;
        let mut due = None;
        for at in (0..self.terminal.group_count()).filter(|&at| at != focused) {
            if !self.terminal.group_shown(at) {
                continue;
            }
            let next = self.with_terminal_group(at, |app| app.size_terminal_group(now));
            due = earliest(due, next);
        }
        if self.terminal.group_shown(focused) {
            due = earliest(due, self.size_terminal_group(now));
        }
        self.terminal.resize_due = due;
        if !self.helper_ready {
            return;
        }
        let size = self.terminal_size();
        let slack = self.terminal_slack();
        // 要建新标签：建好以后看的是别的标签，原来那个先失去焦点（1004）。
        let waiting = !self.terminal.want.is_empty() || !self.terminal.run_queue.is_empty();
        if self.terminal.error.is_none() && waiting {
            self.blur_terminal_tab();
        }
        // 只有新建标签时才用到；每次重绘都会运行到这里，不必每次都读取配置和拼接路径。
        // 待建标签的目录中有尚未询问过的 Python 环境时先询问，回答之后再建。
        let python = (!self.terminal.want.is_empty() && self.terminal_awaited_host().is_none())
            .then(|| self.python_choices())
            .flatten();
        let spawn = python.map(|python| {
            (
                self.terminal_cwd(),
                self.config.terminal_shell.clone(),
                integration_dir(&self.config),
                python,
            )
        });
        let scrollback = self.config.terminal_scrollback.unwrap_or(SCROLLBACK);
        let prompt = self.config.terminal_prompt != Some(false);
        let t = &mut self.terminal;
        // 先拿出来：建标签时要改各栏，最后放回去。
        let Some(owned) = self.terminal_client.take() else {
            return;
        };
        let client = &owned;
        // 在编辑区新建的终端：先建在面板的栏里，客户端放回后移到编辑区。
        let mut to_editor = Vec::new();
        if let Some((cwd, shell, integration, python)) = spawn.filter(|_| t.error.is_none()) {
            let names = std::mem::take(&mut t.want_names);
            let shells = std::mem::take(&mut t.want_shells);
            let intos = std::mem::take(&mut t.want_into);
            let editors = std::mem::take(&mut t.want_editor);
            let columns = std::mem::take(&mut t.want_groups);
            // 等着送的输入给建好以后要看的那个标签：新建的（排在最后），或者重开时原来看的那个。
            let target = t
                .want_active
                .unwrap_or(t.tab_count() + t.want.len().saturating_sub(1));
            for (i, want) in std::mem::take(&mut t.want).into_iter().enumerate() {
                let id = next_term_id();
                let dir = if want.is_empty() { cwd.clone() } else { want };
                let chosen = shells.get(i).cloned().flatten();
                // 远端的目录只接受在那台主机上检测到的 shell：本机的命令（设置里的、恢复现场
                // 时记下的）对远端不适用，不传过去，也不再记到标签上。
                let host = winc_backend::locate(&bytes_path(&dir)).map(|at| at.target);
                let chosen = match &host {
                    Some(host) => chosen.filter(|command| {
                        let known = crate::app::remote::shells(host);
                        known.iter().any(|shell| shell.command == *command)
                    }),
                    None => chosen,
                };
                // 设置中的默认 shell 是本机的命令：目录在远端主机上或 WSL 发行版中时不适用，
                // 新终端进入那台主机或发行版。
                let shell = match default_shell_applies(&dir, cfg!(windows)) {
                    true => shell.clone(),
                    false => None,
                };
                let python = python.get(i).copied().unwrap_or(false);
                let integrated = match &integration {
                    Some(_) => Integration::On { prompt, python },
                    None => Integration::Off,
                };
                let shell = chosen.as_deref().or(shell.as_deref());
                // 在编辑区新建的终端按它将要所在的窗格的大小启动，shell 的第一屏不必重排。
                let size = editors
                    .get(i)
                    .copied()
                    .flatten()
                    .map_or(size, |(_, size)| size);
                let launch = launch(shell, dir.clone(), cfg!(windows), integrated);
                client.send(&ToHelper::Spawn {
                    tab: id,
                    program: launch.program,
                    args: launch.args,
                    login: launch.login,
                    cwd: launch.cwd,
                    env: environment(prompt, python),
                    scrollback,
                    size,
                    integration: integration.clone(),
                    banner: Vec::new(),
                });
                if t.tab_count() == target
                    && let Some(bytes) = t.pending_input.take()
                {
                    client.send(&ToHelper::Input {
                        tab: id,
                        bytes,
                        rest: 0,
                    });
                }
                let mut tab = TermTab::new(id, size);
                tab.slack = slack;
                tab.name = names.get(i).cloned().unwrap_or_default();
                tab.shell = chosen;
                // shell 报告当前目录之前先记下启动目录：此时重启标签或保存现场仍回到这里，
                // 远端的终端不会因目录为空而换成本机的 shell。
                tab.cwd = dir;
                // 拆分出的终端加进原来的标签，排在前台终端的后面并成为前台。
                let into = intos
                    .get(i)
                    .copied()
                    .flatten()
                    .and_then(|id| t.group_of(id).map(|at| (at, id)));
                match into {
                    Some((at, into)) => {
                        let (tabs, active) = if at == t.group_at {
                            (&mut t.tabs, &mut t.active)
                        } else {
                            let group = &mut t.groups[at];
                            (&mut group.tabs, &mut group.active)
                        };
                        if let Some(index) = tabs
                            .iter()
                            .position(|tab| tab.panes().any(|pane| pane.id == into))
                        {
                            super::insert_pane(tabs, index, tab);
                            *active = index;
                        }
                    }
                    // 恢复现场时放进它原来的那一栏。
                    None => match columns.get(i) {
                        Some(&at) => t.place_tab(at, tab, None),
                        None => {
                            t.tabs.push(tab);
                            t.active = t.tabs.len() - 1;
                        }
                    },
                }
                t.focus_sent = false;
                if let Some((drop, _)) = editors.get(i).copied().flatten() {
                    to_editor.push((id, drop));
                }
            }
            if let Some(active) = t.want_active.take() {
                t.focus_shell(active);
            }
            t.drop_empty_groups();
        }
        let mut replaced = Vec::new();
        if t.error.is_none() {
            for start in std::mem::take(&mut t.run_queue) {
                let id = next_term_id();
                client.send(&ToHelper::Spawn {
                    tab: id,
                    program: start.launch.program,
                    args: start.launch.args,
                    login: start.launch.login,
                    cwd: start.launch.cwd,
                    env: start.env,
                    scrollback,
                    size,
                    integration: None,
                    banner: start.banner,
                });
                let mut tab = TermTab::new(id, size);
                tab.slack = slack;
                tab.name.clone_from(&start.config.name);
                tab.run = Some(start.config);
                t.place_tab(t.panel_at, tab, None);
                t.focus_sent = false;
                replaced.extend(start.replaces.map(|old| (id, old)));
            }
        }
        self.terminal_client = Some(owned);
        for (id, drop) in to_editor {
            self.move_terminal_tab_to_editor(id, drop);
        }
        self.retire_run_tabs(replaced);
        self.drop_other_tab_state();
        self.fetch_terminal_history();
    }

    /// 往上翻着、缺历史行时向辅助进程要。
    pub(super) fn fetch_terminal_history(&mut self) {
        let t = &mut self.terminal;
        let Some(tab) = t.tabs.get_mut(t.active) else {
            return;
        };
        let Some(range) = tab.missing() else {
            return;
        };
        if tab.requested == Some(range) {
            return;
        }
        tab.requested = Some(range);
        let id = tab.id;
        t.request(self.terminal_client.as_ref(), id, range, Request::View);
    }

    /// 新终端的工作目录：打开的目录，没有时是家目录（辅助进程按空路径处理）。
    /// 返回待建的标签所在的、尚未准备完集成脚本和 shell 列表的远端主机：有时这一批在
    /// [`UserEvent::RemoteShells`] 之后再建。
    pub(crate) fn terminal_awaited_host(&self) -> Option<winc_backend::Target> {
        let cwd = self.terminal_cwd();
        self.terminal.want.iter().find_map(|want| {
            let dir = if want.is_empty() { &cwd } else { want };
            let host = winc_backend::locate(&bytes_path(dir))?.target;
            crate::app::remote::shell_pending(&host).then_some(host)
        })
    }

    fn terminal_cwd(&self) -> Vec<u8> {
        self.editor
            .root()
            .map(|root| os_bytes(root.as_os_str()))
            .unwrap_or_default()
    }

    /// 返回各个待建标签是否加载启动目录中的 Python 环境；有环境尚未询问过时弹出提示并返回
    /// `None`，回答之后再建。
    ///
    /// 环境里的程序排在 `PATH` 最前，会先于系统中的同名命令运行，因此每个环境只在用户同意后加载；
    /// 回答按环境的目录记录（见 [`App::answered_python_environment`]）。没有窗口（测试）时无法
    /// 询问，按同意处理。
    pub(in crate::app) fn python_choices(&mut self) -> Option<Vec<bool>> {
        let count = self.terminal.want.len();
        if self.config.terminal_shell_integration == Some(false) {
            return Some(vec![false; count]);
        }
        if self.terminal.python_asking.is_some() {
            return None;
        }
        let root = self.terminal_cwd();
        let mut choices = Vec::with_capacity(count);
        for want in &self.terminal.want {
            let dir = bytes_path(if want.is_empty() { &root } else { want });
            // 没有打开目录时终端从用户的家目录启动，那里的环境是用户自己的，不询问。
            if dir.as_os_str().is_empty() {
                choices.push(true);
                continue;
            }
            let candidates = [".venv", "venv"].map(|name| dir.join(name));
            // 远端的目录不能在界面线程上查询：按文件树上看得到的目录判断，看不到时不加载，
            // 不会在没有询问的情况下加载远端的环境。
            let venv = if winc_backend::is_remote(&dir) {
                let listed = |venv: &PathBuf| self.known_folder(venv) == Some(true);
                match candidates.into_iter().find(listed) {
                    Some(venv) => Some(venv),
                    None => {
                        choices.push(false);
                        continue;
                    }
                }
            } else {
                let found = |venv: &PathBuf| winc_backend::fs::is_file(venv.join("pyvenv.cfg"));
                candidates.into_iter().find(found)
            };
            let Some(venv) = venv else {
                choices.push(true);
                continue;
            };
            // 只有同意被长期记录（记为 1）；拒绝只在本次运行中有效，不会永久关闭这个环境的加载。
            if self.terminal.python_declined.contains(&venv) {
                choices.push(false);
            } else if self.state.trusted_repo(&venv) == Some(1) || self.window.handle.is_none() {
                choices.push(true);
            } else {
                self.ask_python_environment(venv);
                return None;
            }
        }
        Some(choices)
    }

    /// 询问是否为终端加载 Python 环境 `venv`。
    fn ask_python_environment(&mut self, venv: PathBuf) {
        let message = winc_i18n::t!("terminal-python-confirm");
        let path = venv.display().to_string();
        let detail = winc_i18n::t!("terminal-python-confirm-detail", path = path);
        use crate::app::lifecycle::alert::AlertButton;
        let buttons = vec![
            AlertButton::new(winc_i18n::t!("terminal-python-confirm-action")),
            AlertButton::cancel(winc_i18n::t!("terminal-python-confirm-decline")),
        ];
        let asked = venv.clone();
        let shown = self.show_alert(message, &detail, buttons, None, move |index, _| {
            Some(UserEvent::PythonEnvironment(asked.clone(), index == 0))
        });
        // 提示框暂时无法弹出（已有别的提示框）时不记录，下一次排版再问。
        if shown {
            self.terminal.python_asking = Some(venv);
        }
    }

    /// 提示框中回答了是否加载 Python 环境 `venv`，然后建等着的标签。
    ///
    /// 同意长期记录，同一个环境不再询问；拒绝只记到本次运行结束。
    pub(crate) fn answered_python_environment(&mut self, venv: PathBuf, load: bool) {
        if load {
            self.terminal
                .python_declined
                .retain(|declined| *declined != venv);
            self.update_state(move |state| state.trust_repo(&venv, 1));
        } else if !self.terminal.python_declined.contains(&venv) {
            self.terminal.python_declined.push(venv);
        }
        self.terminal.python_asking = None;
        self.relayout();
        self.request_redraw();
    }

    /// 读线程叫醒了事件循环：把收到的消息取完。
    ///
    /// 只有消息改变了界面上的内容时才重绘：后台标签和收起的面板持续发送标题、进程、命令块时不重绘
    /// 窗口。提示通过 `notify`、`flash` 显示，它们自行请求重绘。
    pub(in crate::app) fn poll_terminal(&mut self) {
        let before = self.terminal.visible_state();
        let mut shown = false;
        loop {
            let Some(client) = &self.terminal_client else {
                self.request_redraw();
                return;
            };
            match client.poll() {
                Poll::Message(message) => {
                    shown |= self.terminal.message_is_shown(&message);
                    self.terminal_message(message);
                }
                Poll::Empty => break,
                Poll::Closed => {
                    self.terminal_helper_gone();
                    shown = true;
                    break;
                }
            }
        }
        // 标题和前台进程随消息变化，编辑区中的终端标签跟着改名。
        shown |= self.sync_terminal_editor_titles();
        if shown || self.terminal.visible_state() != before {
            self.request_redraw();
        }
    }

    /// 终端标签 `id` 在哪个后台工作区里；当前窗口里的返回 `None`。
    ///
    /// 辅助进程由窗口共用：它的帧按终端编号送来，编号在后台工作区的就送到那个工作区去
    /// （见 [`Self::terminal_message`]）。
    pub(in crate::app) fn terminal_tab_workspace(&self, id: u16) -> Option<usize> {
        (0..self.workspaces.slots.len())
            .find(|&index| self.workspaces.slots[index].terminal.has_tab(id))
    }

    /// 把后台工作区 `index` 的终端面板临时换进窗口，处理完换回去。
    ///
    /// 面板是各个工作区自己的，辅助进程却是窗口共用的：它的消息要按终端编号送到各个工作区去。
    /// 处理完把攒着的额度发出去：后台的屏幕不画出来，里面的程序还在跑，辅助进程要能继续发帧。
    fn with_workspace_terminal<T>(&mut self, index: usize, f: impl FnOnce(&mut App) -> T) -> T {
        let mut panel = std::mem::take(&mut self.workspaces.slots[index].terminal);
        std::mem::swap(&mut panel, &mut self.terminal);
        let result = f(self);
        if let Some(client) = &self.terminal_client {
            self.terminal.send_credits(client);
        }
        std::mem::swap(&mut panel, &mut self.terminal);
        self.workspaces.slots[index].terminal = panel;
        result
    }

    /// 给窗口里正在用的终端发额度：辅助进程发过一帧以后要等新的额度才发下一帧。
    ///
    /// 切走工作区时用：额度跟着现场收进格子就没人发了，辅助进程不再发帧，那个工作区的终端
    /// 在后台停住，切回来时画面是旧的。
    pub(in crate::app) fn grant_terminal_credit(&mut self) {
        let Some(client) = &self.terminal_client else {
            return;
        };
        self.terminal.send_credits(client);
    }

    /// 处理辅助进程发来的一条消息。
    pub(in crate::app) fn terminal_message(&mut self, message: FromHelper) {
        self.terminal_message_in(message, None);
    }

    /// 处理辅助进程发来的一条消息。
    ///
    /// `owner` 是这条消息说的终端所在的工作区：`None` 是窗口里正在用的那个，其余是后台工作区
    /// （下标）。后台工作区的终端画面不画出来，但程序还在跑：它的帧要收下，屏幕才不是旧的；
    /// 窗口里的事（剪贴板、提示、响铃、焦点）不做——用户看不见那个终端。
    fn terminal_message_in(&mut self, message: FromHelper, owner: Option<usize>) {
        // 辅助进程由窗口共用，这条消息说的是哪个工作区里的终端，就送到哪个工作区去。
        // 不然它停在旧画面上：辅助进程发过一帧就等新的额度，帧被丢掉以后额度也没了，
        // 切回去时终端整个卡住。
        if let Some(id) = message_tab(&message)
            && !self.terminal.has_tab(id)
            && let Some(index) = self.terminal_tab_workspace(id)
        {
            self.with_workspace_terminal(index, |app| {
                app.terminal_message_in(message, Some(index));
            });
            return;
        }
        // 不在用的一栏的标签：把那一栏临时换进来处理，处理完它可能空了。
        if let Some(at) = message_tab(&message).and_then(|id| self.terminal.group_of(id))
            && at != self.terminal.group_at
        {
            self.with_terminal_group(at, |app| app.terminal_message_in(message, owner));
            self.tidy_terminal_groups();
            return;
        }
        let t = &mut self.terminal;
        match message {
            FromHelper::Hello { magic, version, .. } => {
                if magic == MAGIC && version == VERSION {
                    self.helper_ready = true;
                    self.relayout();
                } else {
                    self.terminal_client = None;
                    t.error = Some(winc_i18n::t!("terminal-helper-version-mismatch").into());
                }
            }
            FromHelper::Frame { tab: id, frame } => {
                let full = frame.full;
                let mut resized = false;
                if let Some(tab) = t.by_id(id) {
                    // 等的那个尺寸的帧回来了：如果面板在这期间又变了，下一个尺寸马上发。
                    if tab.resizing.is_some()
                        && (frame.cols, frame.rows) == (tab.size.cols, tab.size.rows)
                    {
                        tab.resizing = None;
                        resized = true;
                    }
                    tab.apply(frame);
                    // 按这一帧的行号算的块先到了：现在换上。
                    if let Some(blocks) = tab.early_blocks.take() {
                        tab.set_blocks(blocks);
                    }
                    tab.credit_due = true;
                }
                self.terminal_find_output(id);
                let t = &mut self.terminal;
                if resized {
                    t.resize_due = Some(Instant::now());
                }
                if full {
                    self.terminal_renumbered(id);
                }
                self.fetch_terminal_history();
            }
            FromHelper::History {
                tab: id,
                id: request,
                start,
                lines,
                more,
            } => {
                let Some(at) = t.requests.iter().position(|r| r.0 == request) else {
                    return;
                };
                // 分几条回来的：最后一条才算这个请求结束。
                let purpose = if more {
                    t.requests[at].2
                } else {
                    t.requests.remove(at).2
                };
                match purpose {
                    Request::Find => {
                        let done = !t.waiting(id, Request::Find);
                        self.terminal_find_loaded(id, start, lines, done);
                    }
                    Request::Errors => {
                        // 分几段要的：都回来了才一起认，否则只认了第一段。
                        let Some(nav) = t.errors.as_mut().filter(|n| n.tab == id) else {
                            return;
                        };
                        nav.got.push((start, lines));
                        if !t.waiting(id, Request::Errors) {
                            let got = t.errors.as_mut().map(|n| std::mem::take(&mut n.got));
                            let got = got.unwrap_or_default();
                            let from = got.first().map_or(start, |g| g.0);
                            let lines = got.into_iter().flat_map(|g| g.1).collect();
                            self.terminal_errors_loaded(id, from, lines);
                        }
                    }
                    Request::View | Request::Copy => {
                        if let Some(tab) = t.by_id(id) {
                            tab.store_history(start, lines);
                        }
                        // 选区要的行都回来了：复制这个标签的选区。还缺的是辅助进程那边已经
                        // 不再保留的，跳过即可。
                        if purpose == Request::Copy && !t.waiting(id, Request::Copy) {
                            let text = t.by_id(id).and_then(|tab| {
                                let text = tab.selected_text_lossy();
                                if std::mem::take(&mut tab.clear_after_copy) {
                                    tab.selection = None;
                                }
                                text
                            });
                            if let Some(text) = text {
                                self.set_clipboard(text, false);
                                self.flash(winc_i18n::t!("terminal-selection-copied"));
                            }
                        }
                    }
                }
            }
            FromHelper::Event { tab: id, event } => match event {
                Event::Title(title) => {
                    if let Some(tab) = t.by_id(id) {
                        tab.title = title;
                    }
                }
                // 只接受正在看的标签写剪贴板：看不见的标签里的输出不能在用户不知情时改写它。
                // 后台工作区的终端更是看不见：它写剪贴板的事不做。
                Event::Clipboard(text) => {
                    if owner.is_none()
                        && t.group_shown(t.group_at)
                        && t.index_of(id) == Some(t.active)
                    {
                        self.set_clipboard(text, false);
                    }
                }
                Event::Link(link, uri) => {
                    if let Some(tab) = t.by_id(id) {
                        tab.set_link(link, uri);
                    }
                }
                Event::Cwd(path) => {
                    // 后台工作区的终端按它自己的目录折算路径（远端主机、发行版里的路径）。
                    let root = match owner {
                        Some(index) => self
                            .workspaces
                            .slots
                            .get(index)
                            .map(|slot| slot.folder.as_path()),
                        None => self.editor.root(),
                    };
                    if let Some(path) = local_cwd(root, path)
                        && let Some(tab) = t.by_id(id)
                    {
                        tab.cwd = path;
                    }
                }
                Event::Bell => {
                    // 后台工作区的终端：用户看不见它，不响铃。
                    if owner.is_none() {
                        self.terminal_alert(id, None);
                    }
                }
                Event::Notify { title, body } => {
                    // 后台工作区的终端：用户看不见它，不提示。
                    if owner.is_none() {
                        let message = match (title.is_empty(), body.is_empty()) {
                            (false, false) => {
                                winc_i18n::t!("terminal-notification", title = title, body = body)
                            }
                            (true, _) => body,
                            (false, true) => title,
                        };
                        self.terminal_alert(id, Some(message));
                    }
                }
                // 命令边界由辅助进程切成块再发（`Blocks`）。
                Event::Command(_) => {}
            },
            FromHelper::Blocks {
                tab: id,
                blocks,
                early,
            } => self.terminal_blocks(id, blocks, early),
            FromHelper::Process { tab: id, name } => {
                if let Some(tab) = t.by_id(id) {
                    tab.process = name;
                }
            }
            FromHelper::Exited { tab: id, code } => {
                if owner.is_some() {
                    // 后台工作区：只记下它退出了（切回去时看得到退出码），窗口里的事不做：
                    // 提示、关标签、跑运行配置都要动窗口。
                    let t = &mut self.terminal;
                    if let Some(tab) = t.by_id(id) {
                        tab.ended = Some(TabEnd::Exited(code));
                        if tab.run.is_some() {
                            tab.unseen = Some(code != 0);
                        }
                    }
                    return;
                }
                let mut again = None;
                self.run_tab_exited(id, code);
                let t = &mut self.terminal;
                if let Some(tab) = t.by_id(id) {
                    tab.ended = Some(TabEnd::Exited(code));
                    if std::mem::take(&mut tab.rerun) {
                        again.clone_from(&tab.run);
                    }
                }
                if let Some(config) = again {
                    self.start_run(config);
                    return;
                }
                // shell 正常退出（`exit`、⌃D）时关掉标签，不留一个等回车的空标签；异常退出的
                // 和运行配置的标签留着，用户要看退出码和输出。
                // 拆分出的终端也一样，只关它自己。
                let shell = (self.terminal.tabs.iter().flat_map(TermTab::panes))
                    .any(|tab| tab.id == id && tab.run.is_none());
                if code == 0 && shell {
                    self.close_terminal_now(id);
                }
            }
            FromHelper::Disconnected { tab: id } => {
                // 面板保存、在看别的标签时看不到标签栏上的说明：提示一声，标签上留红点。
                // 后台工作区的终端不在眼前：算作没看见，留红点，不提示。
                let seen = owner.is_none()
                    && t.group_shown(t.group_at)
                    && t.index_of(id) == Some(t.active);
                if let Some(tab) = t.by_id(id) {
                    tab.ended = Some(TabEnd::Disconnected);
                    if !seen {
                        tab.unseen = Some(true);
                    }
                }
                if owner.is_some() {
                    return;
                }
                let message = (!seen).then(|| winc_i18n::t!("terminal-disconnected").to_string());
                self.terminal_alert(id, message);
            }
            FromHelper::Failed {
                tab: id,
                reason,
                program,
                error,
            } => {
                // 后台工作区：这个终端起不来是刚才的事，窗口里的提示不做。
                if owner.is_some() {
                    return;
                }
                let message = match reason {
                    winc_pty::protocol::StartFailure::NotFound => {
                        winc_i18n::t!("terminal-start-not-found", program = program)
                    }
                    winc_pty::protocol::StartFailure::Refused => {
                        winc_i18n::t!("terminal-start-failed", program = program, error = error)
                    }
                };
                // 只是这个终端起不来（shell 不存在等）：说一声，其他标签和新开的终端不受影响。
                if let Some((index, gone)) = t.remove_terminal(id) {
                    self.forget_terminal_tab(id);
                    let t = &mut self.terminal;
                    if gone && (t.active > index || t.active >= t.tabs.len()) {
                        t.active = t.active.saturating_sub(1);
                    }
                    // 别的栏还有标签时只去掉空了的这一栏。
                    if t.tab_count() == 0 {
                        self.set_terminal_open(false);
                        self.focus = Focus::Editor;
                        self.relayout();
                    } else {
                        self.tidy_terminal_groups();
                    }
                }
                self.notify(NoticeKind::Error, message);
            }
        }
    }
}

// 测试用 sh 脚本冒充辅助进程。
#[cfg(all(test, unix))]
mod tests;

/// 两个时刻中较早的；有一个为 `None` 时取另一个。
fn earliest(a: Option<Instant>, b: Option<Instant>) -> Option<Instant> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// 消息是关于哪个终端的；握手没有终端。
fn message_tab(message: &FromHelper) -> Option<u16> {
    match message {
        FromHelper::Hello { .. } => None,
        FromHelper::Frame { tab, .. }
        | FromHelper::History { tab, .. }
        | FromHelper::Event { tab, .. }
        | FromHelper::Blocks { tab, .. }
        | FromHelper::Process { tab, .. }
        | FromHelper::Exited { tab, .. }
        | FromHelper::Disconnected { tab }
        | FromHelper::Failed { tab, .. } => Some(*tab),
    }
}
