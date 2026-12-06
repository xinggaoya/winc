//! 多工作区模式：同一个窗口里同时打开多个项目，随时切换。
//!
//! 每个工作区（打开的项目）有自己的现场：打开的目录、标签、文件树、Git 状态和终端。切换
//! 工作区时把当前窗口里的这些状态收进当前工作区，再把要切换过去的那个工作区的状态取出来，
//! 界面照常按同一个窗口绘制。
//!
//! 终端是每个工作区一份，切过去时它仍在运行：辅助进程（见 [`crate::app::terminal`]）由窗口
//! 共用，各工作区的终端标签挂在同一个辅助进程上。

use super::*;

use std::collections::HashSet;

use winc_editor::{DocumentId, Editor};

/// 一个工作区的现场。
pub(crate) struct WorkspaceSlot {
    /// 打开的目录。
    pub folder: PathBuf,
    /// 目录的显示名。
    pub name: String,
    /// 标签上用的名字：目录名（不含位置标记），用户起名时是起过的名字。
    pub label: String,
    /// 目录所在的主机；本机上的目录没有。
    pub host: Option<winc_editor::host::Host>,
    /// 编辑器状态：打开的文档、标签、窗格、书签和折叠的块。
    pub editor: Editor,
    /// Git 模块的状态。
    pub git: git::GitState,
    /// 终端面板。
    pub terminal: terminal::TerminalPanel,
    /// 当前目录的运行配置。
    pub run: terminal::run::RunConfigs,
    /// 文件树的界面状态。
    pub tree: workspace::tree::TreeState,
    /// 全局搜索的状态。
    pub global: GlobalSearch,
    /// 大纲的状态。
    pub outline: OutlineState,
    /// 「在文件中查找的对话框」的状态：结果标签、书签标签和它们所在的一侧。
    pub search_dialog: workspace::search_dialog::SearchDialog,
}

impl WorkspaceSlot {
    /// 打开目录 `folder` 的工作区：状态都是空的，标签由调用方恢复。
    ///
    /// `name` 是显示用的名字（带位置标记），`label` 是标签上用的名字（不含位置标记）。
    pub(in crate::app) fn new(folder: PathBuf, name: String, label: String) -> Self {
        let host = winc_editor::host::host(&folder);
        Self {
            folder,
            name,
            label,
            host,
            editor: Editor::default(),
            git: git::GitState::default(),
            terminal: terminal::TerminalPanel::default(),
            run: terminal::run::RunConfigs::default(),
            tree: workspace::tree::TreeState::default(),
            global: GlobalSearch::default(),
            outline: OutlineState::default(),
            search_dialog: workspace::search_dialog::SearchDialog::default(),
        }
    }
}

/// 窗口里打开的各个工作区。
#[derive(Default)]
pub(crate) struct Workspaces {
    /// 各个工作区，第一个是当前打开的。
    pub slots: Vec<WorkspaceSlot>,
    /// 当前工作区在 `slots` 中的下标。
    pub active: usize,
}

impl Workspaces {
    /// 打开了目录 `folder` 的工作区的下标；没有时返回 `None`。
    pub fn index_of(&self, folder: &Path) -> Option<usize> {
        self.slots.iter().position(|slot| slot.folder == folder)
    }
}

impl App {
    /// 各个工作区里打开着的文档：当前编辑器和每个工作区格子里的编辑器都算。
    ///
    /// 备份不能因为文档不在当前编辑器里就删掉：别的工��区里开着的标签同样是在的。
    pub(in crate::app) fn live_documents(&self) -> HashSet<DocumentId> {
        let mut ids: HashSet<DocumentId> = self.editor.documents.iter().map(|d| d.id).collect();
        for slot in &self.workspaces.slots {
            ids.extend(slot.editor.documents.iter().map(|d| d.id));
        }
        ids
    }

    /// 文档 `id` 在哪个后台工作区里；当前工作区里的返回 `None`。
    ///
    /// 后台的结果按文档编号送回：文档在后台工作区里时，结果要送到那个工作区去，
    /// 不然那个工作区的标签不跟着更新（见 [`App::with_workspace_document`]）。
    ///
    /// 文档可能在编辑区的标签里，也可能停在 Git 面板里（日志标签）；两者都是工作区自己的
    /// （`GitPanel::doc` 一并查找）。当前工作区的现场在窗口里（`self.editor`、`self.git`），
    /// 不在它的格子里：格子里的那份是切换时换下来的旧现场，不能当真。
    pub(in crate::app) fn document_workspace(&self, id: DocumentId) -> Option<usize> {
        let active = self.workspaces.active;
        let has = |index: usize| {
            let slot = &self.workspaces.slots[index];
            slot.git.panel.doc(&slot.editor, id).is_some()
        };
        (0..self.workspaces.slots.len())
            .filter(|&index| index != active)
            .find(|&index| has(index))
    }

    /// 把文档 `id` 所在的工作区临时换进窗口，处理完换回去。
    ///
    /// 文档编号是进程内全局的（见 `winc_editor`），后台的结果按编号送回。文档在后台工作区里
    /// 时，结果要送到那个工作区去：文件写好了，那个工作区的标签不该还显示未保存；
    /// 格式化的结果同理，改动要落在那个工作区的文档上。
    ///
    /// `f` 在窗口里那个工作区的现场上运行。文档不在任何工作区里时返回 `None`。
    pub(in crate::app) fn with_workspace_document<T>(
        &mut self,
        id: DocumentId,
        f: impl FnOnce(&mut App) -> T,
    ) -> Option<T> {
        match self.document_workspace(id) {
            Some(index) => Some(self.borrow_workspace(index, f)),
            None if self.git.panel.doc(&self.editor, id).is_some() => Some(f(self)),
            None => None,
        }
    }

    /// 把第 `index` 号工作区的现场临时换进窗口，处理完换回去。
    ///
    /// 现场是各个工作区自己的，后台的结果却不一定与窗口里的工作区相关：按结果说的工作区把它
    /// 换进来，结果才落在它该落的地方（见 [`App::with_workspace_document`]）。
    ///
    /// 窗口里正在用的工作区（`None`）不换，直接处理。
    pub(in crate::app) fn borrow_workspace<T>(
        &mut self,
        index: usize,
        f: impl FnOnce(&mut App) -> T,
    ) -> T {
        if index == self.workspaces.active {
            return f(self);
        }
        // 现场有八样，换的时候一样不能少（见 [`switch::swap_scene`]）。
        let slot = &mut self.workspaces.slots[index];
        let mut editor = std::mem::take(&mut slot.editor);
        let mut git = std::mem::take(&mut slot.git);
        let mut terminal = std::mem::take(&mut slot.terminal);
        let mut run = std::mem::take(&mut slot.run);
        let mut tree = std::mem::take(&mut slot.tree);
        let mut global = std::mem::take(&mut slot.global);
        let mut outline = std::mem::take(&mut slot.outline);
        let mut search_dialog = std::mem::take(&mut slot.search_dialog);
        super::switch::swap_scene(
            &mut editor,
            &mut self.editor,
            &mut git,
            &mut self.git,
            &mut terminal,
            &mut self.terminal,
            &mut run,
            &mut self.run,
            &mut tree,
            &mut self.panels.tree,
            &mut global,
            &mut self.panels.global,
            &mut outline,
            &mut self.panels.outline,
            &mut search_dialog,
            &mut self.search_dialog,
        );
        let result = f(self);
        super::switch::swap_scene(
            &mut editor,
            &mut self.editor,
            &mut git,
            &mut self.git,
            &mut terminal,
            &mut self.terminal,
            &mut run,
            &mut self.run,
            &mut tree,
            &mut self.panels.tree,
            &mut global,
            &mut self.panels.global,
            &mut outline,
            &mut self.panels.outline,
            &mut search_dialog,
            &mut self.search_dialog,
        );
        let slot = &mut self.workspaces.slots[index];
        slot.editor = editor;
        slot.git = git;
        slot.terminal = terminal;
        slot.run = run;
        slot.tree = tree;
        slot.global = global;
        slot.search_dialog = search_dialog;
        slot.outline = outline;
        result
    }

    /// 找出文档 `id` 并给出可变的引用：当前编辑器里没有时到各个工作区里找。
    ///
    /// 后台保存的结果送到文档所在的工作区：文件写好了，那个工作区的标签不该还显示未保存。
    pub(in crate::app) fn document_mut_anywhere(
        &mut self,
        id: DocumentId,
    ) -> Option<&mut winc_editor::Document> {
        if self.editor.document(id).is_some() {
            return self.editor.document_mut(id);
        }
        let slot = self
            .workspaces
            .slots
            .iter_mut()
            .find(|slot| slot.editor.document(id).is_some())?;
        slot.editor.document_mut(id)
    }

    /// 工作区 `index` 的显示名：目录的名字，或用户给这一组起的名字。
    ///
    /// 当前工作区用打开着的目录的名字（起了名时用起名的），其余用登记时记下的。
    pub(crate) fn workspace_name(&self, index: usize) -> String {
        if index == self.workspaces.active
            && let Some(workspace) = self.editor.workspace.as_ref()
        {
            return workspace.name.clone();
        }
        self.workspaces
            .slots
            .get(index)
            .map_or_else(String::new, |slot| slot.name.clone())
    }

    /// 工作区 `index` 在标签上要画的两段文字：项目名与所在的主机。
    ///
    /// 标签上地方小：项目名单独占一行（末尾截断），位置另用小号淡色文字标出。
    ///
    /// 当前工作区的名字取活动编辑器里的那个：它可能刚被改过（改名、移除附加目录）。位置跟着
    /// 目录走：格子里记着的那份就是它。
    pub(crate) fn workspace_label(&self, index: usize) -> WorkspaceLabel {
        let name = if index == self.workspaces.active {
            self.editor
                .workspace
                .as_ref()
                .map_or_else(String::new, |workspace| workspace.label().to_owned())
        } else {
            self.workspaces
                .slots
                .get(index)
                .map_or_else(String::new, |slot| slot.label.clone())
        };
        let host = self
            .workspaces
            .slots
            .get(index)
            .and_then(|slot| slot.host.clone());
        WorkspaceLabel { name, host }
    }

    /// 当前工作区的名字与位置记回它的格子：刚打开的工作区、用户起名后都要跟上。
    pub(in crate::app) fn sync_active_slot(&mut self) {
        let index = self.workspaces.active;
        let Some(workspace) = self.editor.workspace.as_ref() else {
            return;
        };
        let Some(slot) = self.workspaces.slots.get_mut(index) else {
            return;
        };
        slot.name = workspace.name.clone();
        slot.label = workspace.label().to_owned();
    }
}

/// 工作区标签上要画的两段文字。
pub(crate) struct WorkspaceLabel {
    /// 项目名：目录名，或用户给这一组起的名字。
    pub name: String,
    /// 所在的主机；本机上的目录没有。
    pub host: Option<winc_editor::host::Host>,
}
