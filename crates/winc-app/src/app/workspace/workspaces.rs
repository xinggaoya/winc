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

/// 一个工作区自己的运行时现场。
///
/// 窗口里正在用的那份放在 `App` 的对应字段上（上游代码始终按 `self.editor`、`self.git` 等
/// 访问）；其余工作区的现场收在各自的 [`WorkspaceSlot`] 里。两边的字段在这里集中列出、
/// 集中对调，不再在各处手写字段清单。
#[derive(Default)]
pub(crate) struct WorkspaceScene {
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

impl WorkspaceScene {
    /// 把这份现场与窗口里正在用的现场对调。
    #[allow(clippy::too_many_arguments)]
    fn swap_with(
        &mut self,
        editor: &mut Editor,
        git: &mut git::GitState,
        terminal: &mut terminal::TerminalPanel,
        run: &mut terminal::run::RunConfigs,
        tree: &mut workspace::tree::TreeState,
        global: &mut GlobalSearch,
        outline: &mut OutlineState,
        search_dialog: &mut workspace::search_dialog::SearchDialog,
    ) {
        std::mem::swap(&mut self.editor, editor);
        std::mem::swap(&mut self.git, git);
        std::mem::swap(&mut self.terminal, terminal);
        std::mem::swap(&mut self.run, run);
        std::mem::swap(&mut self.tree, tree);
        std::mem::swap(&mut self.global, global);
        std::mem::swap(&mut self.outline, outline);
        std::mem::swap(&mut self.search_dialog, search_dialog);
    }
}

/// 一个工作区的槽位：打开的项目与它自己的现场。
pub(crate) struct WorkspaceSlot {
    /// 打开的目录（或项目文件）。
    pub folder: PathBuf,
    /// 目录所在的主机；本机上的目录没有。目录本身不变，位置也随目录固定。
    pub host: Option<winc_editor::host::Host>,
    /// 这个工作区的现场；当前工作区的现场在窗口里，格子里的这份是空的。
    pub scene: WorkspaceScene,
}

impl WorkspaceSlot {
    /// 打开目录 `folder` 的工作区：状态都是空的，内容由调用方打开目录、恢复标签时填入。
    pub(in crate::app) fn new(folder: PathBuf) -> Self {
        let host = winc_editor::host::host(&folder);
        Self {
            folder,
            host,
            scene: WorkspaceScene::default(),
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
            ids.extend(slot.scene.editor.documents.iter().map(|d| d.id));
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
            slot.scene.git.panel.doc(&slot.scene.editor, id).is_some()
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
        self.swap_workspace_scene(index);
        let result = f(self);
        self.swap_workspace_scene(index);
        result
    }

    /// 把第 `index` 号工作区的现场与窗口里正在用的现场对调。
    ///
    /// 当前工作区在窗口里（`self.editor`、`self.git` 等），其余工作区在各自格子里；切换工作区和
    /// 临时借用后台工作区都只走这里。活动工作区的格子在现场换进来之后是空的，这是约定。
    pub(in crate::app) fn swap_workspace_scene(&mut self, index: usize) {
        let App {
            editor,
            git,
            terminal,
            run,
            panels,
            search_dialog,
            workspaces,
            ..
        } = self;
        let Some(slot) = workspaces.slots.get_mut(index) else {
            return;
        };
        slot.scene.swap_with(
            editor,
            git,
            terminal,
            run,
            &mut panels.tree,
            &mut panels.global,
            &mut panels.outline,
            search_dialog,
        );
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
            .find(|slot| slot.scene.editor.document(id).is_some())?;
        slot.scene.editor.document_mut(id)
    }

    /// 工作区 `index` 的显示名：目录的名字，或用户给这一组起的名字。
    ///
    /// 名字始终取自工作区本身（活动工作区在窗口里，其余在工作区的格子里），不另存一份。
    pub(crate) fn workspace_name(&self, index: usize) -> String {
        self.workspace_workspace(index)
            .map_or_else(String::new, |workspace| workspace.name.clone())
    }

    /// 工作区 `index` 在标签上要画的两段文字：项目名与所在的主机。
    ///
    /// 项目名取自工作区本身，位置取自槽位里按目录记下的主机。
    pub(crate) fn workspace_label(&self, index: usize) -> WorkspaceLabel {
        let name = self
            .workspace_workspace(index)
            .map_or_else(String::new, |workspace| workspace.label().to_owned());
        let host = self
            .workspaces
            .slots
            .get(index)
            .and_then(|slot| slot.host.clone());
        WorkspaceLabel { name, host }
    }

    /// 工作区 `index` 对应的编辑器工作区；当前工作区在窗口里，其余在格子里。
    fn workspace_workspace(&self, index: usize) -> Option<&winc_editor::Workspace> {
        if index == self.workspaces.active {
            self.editor.workspace.as_ref()
        } else {
            self.workspaces
                .slots
                .get(index)?
                .scene
                .editor
                .workspace
                .as_ref()
        }
    }
}

/// 工作区标签上要画的两段文字。
pub(crate) struct WorkspaceLabel {
    /// 项目名：目录名，或用户给这一组起的名字。
    pub name: String,
    /// 所在的主机；本机上的目录没有。
    pub host: Option<winc_editor::host::Host>,
}
