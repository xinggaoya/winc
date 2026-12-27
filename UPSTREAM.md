# 上游与同步说明 / Upstream and Sync

本文件记录上游项目的地址、本仓库与上游的关系、后续同步的来源与步骤，以及同步时容易冲突的地方。

This file records the upstream project, the relation between this repository and upstream, where
future changes come from, how to sync, and where conflicts are likely.

## 上游项目 / The upstream

| | |
| --- | --- |
| 名称 | Winc |
| 地址 | <https://github.com/DEEIX-AI/Winc> |
| 默认分支 | `dev`（上游在 `dev` 上开发，发布走 tag） |
| 主页 | <https://winc.si> |
| 许可 | GNU General Public License v3.0 or later（0.2.0 之前为 Apache License 2.0，见 `LICENSE` 与 `NOTICE`） |
| 技术栈 | Rust 2024（`rust-toolchain.toml` 固定 1.99.1）、winit、CPUI（上游自 0.2.0 起改用 CPUI 渲染） |

上游的提交历史原样保留在本仓库中：两个仓库共享同一段祖先提交，因此 `git merge upstream/dev`
能算出准确的三方合并结果。

## 远程配置 / Remotes

| 远程 | 地址 | 用途 |
| --- | --- | --- |
| `origin` | `https://github.com/xinggaoya/winc.git` | 本仓库，推送我们的改动 |
| `upstream` | `https://github.com/DEEIX-AI/Winc.git` | 上游官方仓库，只拉取不推送 |

核对与修复：

```bash
git remote -v
git remote set-url origin  https://github.com/xinggaoya/winc.git
git remote set-url upstream https://github.com/DEEIX-AI/Winc.git
```

## 分支约定 / Branches

| 分支 | 说明 |
| --- | --- |
| `main` | 本仓库的主分支，日常开发与推送都在这里 |
| `upstream/dev` | 上游的 `dev`（上游的默认分支），由 `git fetch upstream` 更新，不直接提交 |

上游在 `dev` 上开发、发布走 tag；本仓库改用自己的 `main`，与上游的 `dev` 一一对应地同步：
上游的改动进到本仓库的 `main`，本仓库的改动不推回上游。

## 同步步骤 / How to sync

```bash
git fetch upstream                      # 取回上游的新提交
git log --oneline HEAD..upstream/dev    # 看有哪些新提交
git merge upstream/dev                  # 并进来（本地有改动时先提交或 stash）
cargo fmt --all                         # 上游与本地都可能改动同一处，先统一格式
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                  # 跑一遍全部测试
git push origin main                    # 推送
```

同步后更新 `crates/winc-version/src/lib.rs` 的 `UPSTREAM_VERSION`（插件清单里的 `winc` 兼容范围按它
判断），本仓库自己的发布版本号仍记在 `VERSION`。

上游合并进来后若测试不过，多半是下面列出的高发区；逐处对照上游的改动修好再提交。

### 提交前检查 / Before pushing

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo xtask test --all
```

上游的 CI 同样跑这几项，格式与 clippy 的告警都会让 CI 失败。

## 改动的高发区 / Where conflicts are likely

上游的开发节奏很快，下面这些地方我们改动最多，同步时最可能冲突：

| 位置 | 我们的改动 | 冲突时怎么办 |
| --- | --- | --- |
| `crates/winc-layout/src/lib.rs`（及 `workspace/sidebar.rs`） | 三栏布局：左右两栏的矩形、各面板的槽位、右栏分隔条 | 以我们的布局为准，同时保留上游新增的布局字段 |
| `crates/winc-app/src/app/workspace/columns.rs` | 面板属于哪一栏、焦点、右栏开关 | 保留上游新增的字段，其余按我们的模型改 |
| `crates/winc-app/src/app/workspace/switch.rs`、`workspaces.rs` | 工作区登记表与切换逻辑 | 上游若新增与目录相关的状态，记得一并纳入 `WorkspaceSlot` |
| `crates/winc-app/src/app/workspace/bar.rs`、`place.rs` | 左栏顶部的工作区标签条 | 上游若改动侧栏头部的位置，两处都要跟着改 |
| `crates/winc-app/src/app/settings/panels.rs`、`crates/winc-layout/src/settings/panels.rs` | 「面板」设置页 | 上游若新增设置项或改设置页布局，两边都要对齐 |
| `crates/winc-app/src/app/git/commit.rs`、`view/git/commit/**` | 提交面板改用自己所在栏的卡片 | 提交视图上游改动频繁，冲突时逐处确认裁剪区域 |
| `crates/winc-app/src/view/workspace/search.rs`、`search/overflow.rs` | 全局搜索弹窗的绘制（上游的 `view/workspace/panel.rs` 在本仓库改名为 `search.rs`） | 目录改名的同时上游也改了 `panel.rs`，两边都要跟着改 |
| `crates/winc-app/src/app/workspace/global.rs` | 全局搜索的状态与树形结果的行 | 上游新增的结果树接口（`row_depth`、`parent_row` 等）一并接进来 |
| `crates/winc-app/src/app/workspace/search_dialog.rs`、`view/workspace/search_dialog.rs` | 上游新增的「在文件中查找的对话框」，本仓库默认不用 | 上游若改动对话框，两边都要保留；本仓库默认仍用全局搜索弹窗 |
| `crates/winc-app/src/app/input/mouse/target.rs` | 标题栏控件登记为客户区 | 上游若新增顶栏控件，同样要登记，否则在 Windows 上点不动 |
| `crates/winc-keymap/src/action.rs`、`action/list.rs` | 命令清单（本仓库原在 `action/commands.rs`，上游改名为 `action/list.rs`） | 两边都改了命令表，合并后要确认命令没漏、没重；`pinyin.rs` 里补上我们的命令 |
| `crates/winc-editor/src/lib.rs` | 文档编号改为进程内全局唯一 | 与上游的 `next_id` 冲突时保留全局计数器 |
| `crates/winc-app/src/updates.rs`、`updates/github.rs` | 自动更新改用 GitHub 的发布 | 上游若改动 appcast 的解析，两边都要保留 |
| `crates/winc-config/src/config/panels.rs`、`config/fields.rs` | 面板种类与 `panels` 一节的配置 | 上游若新增配置节，追加到 `SECTIONS` 表即可 |
| `crates/winc-i18n/locales/**` | 新增文案 | 上下游的文案 id 可能撞车，加前缀或换措辞 |

### 合并冲突的取舍 / Which side wins

- **界面结构**（布局、面板、工作区）以本仓库为准：这些是我们二次开发的核心，上游没有对应概念。
- **功能细节**（语法高亮、预览、Git 操作、性能优化）以上游为准：这些是上游的主战场，我们没有改动。
- 拿不准时，先看上游的提交说明，再回到本文件的高发区表核对。

### 两边都有的「搜索」 / Two different search UIs

上下游各有一套「搜索」的界面，名字却会撞车，同步时要分清：

| | 本仓库 | 上游 |
| --- | --- | --- |
| 全局搜索 | 浮在编辑区上的弹窗，`Card::GlobalSearch` | 侧栏里的面板 |
| 在文件中查找的对话框 | 没有（上游新增的） | 浮在编辑区上的对话框，`Card::Search` |

上游的 `Card` 枚举里也有一个 `Search`，指的是「在文件中查找的对话框」；本仓库原先也用 `Search`
指全局搜索弹窗，同步时把本仓库的改名为 `GlobalSearch`，两者不再混淆。

## 仓库结构 / Repository layout

上游的目录结构原样保留，不做重排——重排会让每一次同步都变成全文件冲突。二次开发新增的文件都在
`crates/winc-app/src/` 与 `crates/winc-config/src/` 下面，与上游的目录约定一致：

```
crates/
  winc-app/src/
    app/workspace/        工作区、左右两栏、工作区切换条
    app/settings/         设置页的操作（含「面板」页）
    view/                 绘制（含左右两栏与面板设置页）
  winc-layout/src/        布局计算（含三栏与面板槽位）
  winc-keymap/src/        命令与键位
  winc-theme/src/         主题与界面常量
  winc-config/src/config/ 配置项（含面板种类与 panels 一节）
UPSTREAM.md               本文件
CHANGELOG.md              变更记录
README.md / README.zh-CN.md
```

## 发布 / Releasing

本仓库自行发布：改动并入 `main`、验证通过后，抬高 `VERSION` 文件里的版本号，打一个 tag
（例如 `v0.1.900`），推送 tag。推送 tag 会触发 Release 工作流：

1. `release.yml` 收到 tag，取出源码并算出这次发布要用的版本号。
2. 五个平台各自构建：macOS（Apple silicon 与 Intel）、Linux（x86_64 与 arm64）、Windows（x86_64）。
3. 五个平台的产物都通过核对后，`release.yml` 把它们、校验和清单 `SHA256SUMS` 与发布说明一起
   上传到 GitHub 的 Release（直接发布，不再是草稿）。

发布说明由 Git 日志生成：`release/common/notes.mjs` 读上一次 tag 到这次 tag 之间的提交，
按约定的提交类型（`feat`、`fix`、`docs` 等）分组，每条提交一行，附在下载表格后面。

签名与公证按上游的做法，需要仓库的密钥：没有配置时 macOS 只做临时签名、Windows 不签名，
构建照常完成。应用内更新的签名密钥是仓库的机密 `WINC_UPDATE_PRIVATE_KEY`（Sparkle 的
Ed25519 种子，base64）。

程序内更新直接用 GitHub 的 Release：应用问仓库的发布订阅源（`releases.atom`）要最新的版本号，
从发布里下载附件，用 `SHA256SUMS` 里的校验值核对。appcast 通道仍在，取不到发布时退回它。

```bash
# 发一个版本
echo 0.1.900 > VERSION
git add VERSION && git commit -m "chore: 发布 0.1.900"
git tag -a v0.1.900 -m "Release v0.1.900"
git push origin main v0.1.900     # 推送 tag 即开始构建与发布
```

tag 必须是 `v<版本号>`，且与 `VERSION` 文件里的版本号一致，否则发布脚本会拒绝（见
`release/README.md`）。若想让工作流代替你打 tag，手动运行 “Release Tag” 工作流即可。
