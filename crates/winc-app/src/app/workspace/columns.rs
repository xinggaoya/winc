//! 左右两栏里的面板：排布、右栏显隐与动画，以及当前有焦点的面板。
//!
//! 窗口分成三栏：左栏、右栏和中间那栏。中间一栏固定是编辑区和终端；左右两栏放各个面板，
//! 哪面板放在哪一栏、各栏里的顺序由用户配置决定（见 [`PanelLayout`]）。
//!
//! 这里只保存排布本身；面板能不能显示取决于当前目录与模块开关（见 [`App::panel_available`]），
//! 实际画在哪里由布局计算（[`crate::layout`]）决定。

use super::*;
use crate::layout::{Column, PanelSlot};

/// 右栏展开与收起的动画。
#[derive(Debug, Clone, Copy)]
pub(crate) struct RightMotion {
    /// 开始时露出的比例：0 为隐藏，1 为完全展开。
    pub(in crate::app) from: f32,
    /// 动画的时钟。
    pub(in crate::app) clock: crate::app::animation::Clock,
}

/// 左右两栏的面板排布，以及右栏的显隐与当前有焦点的面板。
///
/// 面板排布是窗口状态，不随工作区切换：换项目后仍是同样的三栏与面板。
pub(crate) struct PanelLayout {
    /// 左栏里的面板，从上到下。
    pub left: Vec<Panel>,
    /// 右栏里的面板，从上到下。
    pub right: Vec<Panel>,
    /// 右栏的宽度（逻辑像素）。
    pub right_width: f32,
    /// 右栏是否收起：收起时中间一栏占满窗口，右栏不占地方。
    pub(crate) right_hidden: bool,
    /// 右栏展开与收起的动画；没有动画时为 `None`。
    pub(crate) right_motion: Option<RightMotion>,
    /// 当前有焦点的面板：键盘输入、命令与菜单按它分派。
    pub(crate) active: Panel,
}

impl Default for PanelLayout {
    fn default() -> Self {
        Self {
            left: Panel::DEFAULT_LEFT.to_vec(),
            right: Panel::DEFAULT_RIGHT.to_vec(),
            right_width: winc_config::Config::PANEL_RIGHT_WIDTH,
            right_hidden: false,
            right_motion: None,
            active: Panel::Files,
        }
    }
}

impl PanelLayout {
    /// 按配置建立面板排布；没写过的项用默认值。
    pub(crate) fn from_config(config: &winc_config::Config) -> Self {
        let mut layout = Self::default();
        layout.adopt_config(config);
        layout
    }

    /// 按配置更新左右两栏的面板与右栏宽度；左栏、右栏里重复的面板只保留靠前的一份。
    pub(crate) fn adopt_config(&mut self, config: &winc_config::Config) {
        if let Some(left) = &config.panels_left {
            self.left.clone_from(left);
        }
        if let Some(right) = &config.panels_right {
            self.right.clone_from(right);
        }
        if let Some(width) = config.panel_right_width {
            let range = winc_config::Config::PANEL_WIDTH_RANGE;
            self.right_width = width.clamp(*range.start(), *range.end());
        }
        self.dedupe();
        self.ensure_active();
    }

    /// 去掉两栏之间重复的面板：同一面板只能出现在一栏里。
    fn dedupe(&mut self) {
        let mut seen = Vec::new();
        self.left.retain(|panel| {
            let fresh = !seen.contains(panel);
            if fresh {
                seen.push(*panel);
            }
            fresh
        });
        self.right.retain(|panel| {
            let fresh = !seen.contains(panel);
            if fresh {
                seen.push(*panel);
            }
            fresh
        });
    }

    /// 保证当前有焦点的面板在某一栏里；不在时落到第一栏的第一个面板。
    pub(crate) fn ensure_active(&mut self) {
        if !self.contains(self.active) {
            self.active = self
                .left
                .first()
                .or_else(|| self.right.first())
                .copied()
                .unwrap_or(Panel::Files);
        }
    }

    /// 面板 `panel` 是否在左栏或右栏里（隐藏的面板不在）。
    pub(crate) fn contains(&self, panel: Panel) -> bool {
        self.left.contains(&panel) || self.right.contains(&panel)
    }

    /// 没有放在任何一栏里的面板。
    pub(crate) fn hidden(&self) -> Vec<Panel> {
        Panel::ALL
            .into_iter()
            .filter(|panel| !self.contains(*panel))
            .collect()
    }

    /// 把隐藏的面板 `panel` 放到左栏末尾；已经在两栏里时返回 `false`。
    pub(crate) fn show(&mut self, panel: Panel) -> bool {
        if self.contains(panel) {
            return false;
        }
        self.left.push(panel);
        true
    }

    /// 把面板 `panel` 移到 `column` 的第 `index` 处；`None` 表示隐藏。
    ///
    /// 同一栏里拖动时按删除后的位置插入，和跨栏移动共用一套规则；位置没变时返回 `false`。
    pub(crate) fn move_panel(
        &mut self,
        panel: Panel,
        column: Option<Column>,
        index: usize,
    ) -> bool {
        let before = (self.left.clone(), self.right.clone());
        self.left.retain(|p| *p != panel);
        self.right.retain(|p| *p != panel);
        if let Some(column) = column {
            let list = match column {
                Column::Left => &mut self.left,
                Column::Right => &mut self.right,
            };
            let at = index.min(list.len());
            list.insert(at, panel);
        }
        (&self.left, &self.right) != (&before.0, &before.1)
    }

    /// 把面板 `panel` 在当前栏里上移或下移一位；到边界或不在栏里时返回 `false`。
    pub(crate) fn shift_panel(&mut self, panel: Panel, up: bool) -> bool {
        for list in [&mut self.left, &mut self.right] {
            let Some(index) = list.iter().position(|p| *p == panel) else {
                continue;
            };
            let target = if up {
                index.checked_sub(1)
            } else if index + 1 < list.len() {
                Some(index + 1)
            } else {
                None
            };
            if let Some(target) = target {
                list.swap(index, target);
                return true;
            }
            return false;
        }
        false
    }

    /// 隐藏面板 `panel`，或把隐藏的面板放回右栏末尾。
    pub(crate) fn toggle_hidden(&mut self, panel: Panel) -> bool {
        let hidden = !self.contains(panel);
        if hidden {
            self.right.push(panel);
        } else {
            self.left.retain(|p| *p != panel);
            self.right.retain(|p| *p != panel);
        }
        true
    }

    /// 右栏的宽度加或减一档；已经到边界时返回 `false`。
    pub(crate) fn step_right_width(&mut self, up: bool) -> bool {
        let step = 20.0;
        let range = winc_config::Config::PANEL_WIDTH_RANGE;
        let before = self.right_width;
        let width = if up { before + step } else { before - step };
        self.right_width = width.clamp(*range.start(), *range.end());
        self.right_width != before
    }
}

impl App {
    /// 面板 `panel` 现在能不能显示。
    ///
    /// Git 的提交视图在 Git 模块开着时可用；模块关着时，目录是仓库的话仍然列出来，写明模块
    /// 关着、用户到设置里打开。文件树一直都有。
    pub(crate) fn panel_available(&self, panel: Panel) -> bool {
        match panel {
            Panel::Files => true,
            Panel::Commit => self.git_enabled() || self.in_git_repository(),
        }
    }

    /// 当前打开的目录是不是 Git 仓库：看目录里有没有 `.git`（目录或文件都行）。
    fn in_git_repository(&self) -> bool {
        self.editor
            .root()
            .is_some_and(|root| winc_backend::fs::exists(root.join(".git")))
    }

    /// 当前左右两栏里各有哪些面板：按配置的顺序，跳过现在不能显示的面板。
    pub(crate) fn columns(&self) -> (Vec<Panel>, Vec<Panel>) {
        let layout = &self.panels.layout;
        let left = (layout.left.iter().copied())
            .filter(|panel| self.panel_available(*panel))
            .collect();
        let right = (layout.right.iter().copied())
            .filter(|panel| self.panel_available(*panel))
            .collect();
        (left, right)
    }

    /// 右栏露出的比例：0 为隐藏，1 为完全展开，动画中介于两者之间。
    ///
    /// 右栏里没有能显示的面板时为 0（不占地方）。
    pub(crate) fn right_shown(&self) -> f32 {
        let layout = &self.panels.layout;
        let has_panels = layout
            .right
            .iter()
            .any(|panel| self.panel_available(*panel));
        let target = if layout.right_hidden || !has_panels {
            0.0
        } else {
            1.0
        };
        let Some(motion) = layout.right_motion else {
            return target;
        };
        motion.clock.between(motion.from, target)
    }

    /// 面板 `panel` 在某一栏里的位置；现在没有显示时返回 `None`。
    pub(crate) fn panel_slot(&self, panel: Panel) -> Option<PanelSlot> {
        let l = &self.layout;
        l.left_panels[..l.left_count]
            .iter()
            .chain(l.right_panels[..l.right_count].iter())
            .find(|slot| slot.panel == Some(panel))
            .copied()
    }

    /// 面板 `panel` 所在栏的卡片位置；面板不在任何一栏里时返回空矩形。
    pub(crate) fn panel_card(&self, panel: Panel) -> Rect {
        self.panel_slot(panel)
            .map(|slot| slot.card)
            .unwrap_or_default()
    }

    /// 提交面板的卡片位置；不在任何一栏里时返回空矩形。
    pub(crate) fn commit_card(&self) -> Rect {
        self.panel_card(Panel::Commit)
    }

    /// 收起或展开右栏（带动画）。
    ///
    /// 动画中途反向时从当前位置继续。
    pub(in crate::app) fn toggle_right_column(&mut self) {
        let from = self.right_shown();
        let clock = self.clock(crate::app::animation::SIDEBAR_ANIMATION);
        let layout = &mut self.panels.layout;
        layout.right_hidden = !layout.right_hidden;
        layout.right_motion = clock.map(|clock| RightMotion { from, clock });
        self.relayout();
        self.request_redraw();
    }

    /// 确保面板 `panel` 在某一栏里显示：现在没有显示时把它放到左栏末尾。
    ///
    /// 用户可以把面板移到右栏或者藏起来；用命令打开某个面板时（提交），面板没有地方
    /// 放就重新放到左栏末尾，免得命令没有反应。
    pub(in crate::app) fn show_panel(&mut self, panel: Panel) {
        if self.panels.layout.show(panel) {
            self.panels_changed();
        }
    }

    /// 把焦点交给面板 `panel`：展开它所在的栏，焦点落到面板里。
    ///
    /// 面板现在没有显示时（例如 Git 的提交视图，但目录不在仓库里）只记下焦点，面板不显示。
    pub(in crate::app) fn focus_panel(&mut self, panel: Panel) {
        self.set_active_panel(panel);
        match panel {
            Panel::Files => self.set_focus(Focus::Tree),
            Panel::Commit => {
                let focus = self.commit_view_focus();
                self.set_focus(focus);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_can_be_reordered_inside_its_own_column() {
        let mut layout = PanelLayout {
            left: vec![Panel::Files, Panel::Commit],
            right: Vec::new(),
            ..PanelLayout::default()
        };
        assert!(layout.move_panel(Panel::Files, Some(Column::Left), 1));
        assert_eq!(layout.left, [Panel::Commit, Panel::Files]);
        assert!(!layout.move_panel(Panel::Files, Some(Column::Left), 1));
    }

    #[test]
    fn hiding_and_showing_a_panel_round_trips() {
        let mut layout = PanelLayout::default();
        assert!(layout.toggle_hidden(Panel::Commit));
        assert_eq!(layout.hidden(), [Panel::Commit]);
        assert!(!layout.contains(Panel::Commit));
        assert!(layout.show(Panel::Commit));
        assert!(layout.left.contains(&Panel::Commit));
        assert!(!layout.show(Panel::Commit));
    }

    #[test]
    fn duplicate_panels_in_both_columns_are_removed() {
        let mut layout = PanelLayout {
            left: vec![Panel::Files, Panel::Commit],
            right: vec![Panel::Commit],
            ..PanelLayout::default()
        };
        layout.dedupe();
        assert_eq!(layout.left, [Panel::Files, Panel::Commit]);
        assert!(layout.right.is_empty());
    }

    #[test]
    fn active_falls_back_to_a_visible_panel() {
        let mut layout = PanelLayout {
            left: vec![Panel::Files],
            right: Vec::new(),
            active: Panel::Commit,
            ..PanelLayout::default()
        };
        layout.ensure_active();
        assert_eq!(layout.active, Panel::Files);
    }
}
