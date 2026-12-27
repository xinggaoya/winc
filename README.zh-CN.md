<p align="center">
  <img src="./crates/winc-app/assets/icon.svg" alt="winc" width="128" />
</p>

<h1 align="center">Winc · 二次开发版</h1>

<p align="center">
  更轻、更快、更顺手的桌面编辑器 —— 在上游基础上加入多工作区模式、三栏布局与可自定义的面板排布。
</p>

<p align="center">
  <a href="./README.md">English</a> | 简体中文
</p>

<p align="center">
  <a href="https://winc.si"><img alt="Website" src="https://img.shields.io/badge/Website-winc.si-black" /></a>
  <a href="https://discord.gg/6jd567tUkH"><img alt="Discord" src="https://img.shields.io/badge/Discord-Join-5865f2?logo=discord&logoColor=white" /></a>
  <a href="https://winc.si/zh-cn/sponsor"><img alt="Sponsor" src="https://img.shields.io/badge/Sponsor-%E2%9D%A4-ea4aaa" /></a>
  <a href="./LICENSE"><img alt="License" src="https://img.shields.io/badge/License-GPL--3.0--or--later-blue" /></a>
  <a href="https://github.com/DEEIX-AI/cpui"><img alt="Built with CPUI" src="https://img.shields.io/badge/Built%20with-CPUI-6e40c9" /></a>
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-b7410e" />
  <img alt="Platforms" src="https://img.shields.io/badge/Platforms-macOS%20%7C%20Linux%20%7C%20Windows-555" />
</p>

<p align="center">
  <a href="https://winc.si/zh-cn/downloads"><img alt="下载 Winc" src="./.github/assets/download-zh.svg" /></a>
</p>

## 这是什么

这是 [上游项目 Winc](https://github.com/DEEIX-AI/Winc) 的**二次开发分支**。上游是 Rust 与自研渲染引擎
写成的桌面编辑器：0.1 秒启动，十万行代码仅占 52 MB 内存，多光标、查找替换、并排差异都在，每一次
输入与滚动都即时响应。

本仓库在上游代码之上做了三项界面改动（详见 [二次开发内容](#二次开发内容)）：

1. **多工作区模式** —— 同一个窗口里同时打开多个项目，随时切换；
2. **三栏布局** —— 左侧目录、中间文件与终端（固定）、右侧 Git 等面板；
3. **可自定义的面板排布** —— 面板放哪一栏、什么顺序都能拖动调整，并写进配置。

上游地址、后续同步方式与变更记录见 **[UPSTREAM.md](./UPSTREAM.md)** 与
**[CHANGELOG.md](./CHANGELOG.md)**。

| 项目 | 地址 |
| --- | --- |
| 本仓库（二次开发） | <https://github.com/xinggaoya/winc> |
| 上游项目 | <https://github.com/DEEIX-AI/Winc> |
| 上游主页 | <https://winc.si> |

## 二次开发内容

### 1. 多工作区模式

一个窗口里同时打开多个项目，每个项目是一份独立的"现场"：打开的标签、文件树的展开状态、Git 状态、
终端会话都各自保留，切过去时原样还在。

- 当前打开的各个项目是左栏顶部的一排标签：当前打开的那个填实底，其余淡一些；点一下就切过去，
  按住可以拖动调整顺序。鼠标停在标签上片刻才出现关闭按钮，划过去不会误关；关掉后提示条上还能撤销。
- 侧栏窄时这一排标签横向滚动，右端的「⌄」列出全部工作区，滚出去的项目也能一步切到。
- 退出时窗口里开着的项目下次启动还在，各自带自己的标签。
- 切换目录不再关闭原来的目录，而是把它留成另一个工作区（可在设置里关闭该模式，恢复旧行为）。
- 关闭项目时只关这一个，其余工作区不受影响。
- 快捷键：`⌘⌃→` / `⌘⌃←` 切换下一个、上一个工作区，`⌘⌃W` 关闭当前工作区
  （Windows/Linux 为 `Ctrl+Alt+N` / `Ctrl+Alt+P` / `Ctrl+Alt+W`）。

### 2. 三栏布局

窗口分成三栏：

| 栏 | 内容 |
| --- | --- |
| 左栏 | 文件树等面板，顶部是工作区标签与项目菜单 |
| 中间（固定） | 标签栏、编辑区、终端 |
| 右栏 | Git 提交视图等面板 |

- 三张卡片两侧的间距一致：左栏与中间一栏之间、中间一栏与右栏之间都隔同样宽。

- 右栏可用窗口右上角的面板按钮收起或展开，按钮位置固定，收起后仍在原地。
- 右栏左边缘的分隔条可以拖动调整宽度。
- 中间一栏不参与配置，编辑区与终端始终在一起。

### 3. 可自定义的面板排布

设置里的**「面板」**页（`⌘,` → 面板）里可以：

- 拖动行首的 `≡` 把手，把面板拖到另一栏或换个位置；
- 用行尾的按钮上移、下移、移到另一栏、隐藏或重新显示；
- 调整右栏宽度。

排布写进配置文件（见 [配置项](#配置项)），下次启动照旧。

### 配置项

在配置文件的 `panels` 一节里指定左右两栏的内容与顺序，`multiWorkspace` 控制多工作区模式：

```jsonc
{
  "panels": {
    "left": ["files"],            // 左栏：文件树
    "right": ["commit"],          // 右栏：提交视图
    "rightWidth": 320             // 右栏宽度（180–720）
  },
  "multiWorkspace": true         // 多工作区模式（默认开）
}
```

面板的取值：`files`（文件树）、`commit`（Git 提交视图）。全局搜索改用浮在编辑区上的弹窗，不再占
侧栏的位置；旧配置里的 `"search"` 读进来会被忽略。

## 概述

winc 是以 Rust 和自研界面库 [CPUI](https://github.com/DEEIX-AI/cpui) 构建的桌面编辑器：约 0.1 秒启动，打开大文件也保持轻量，每一次输入和滚动都即时响应。

Winc 读作 /wɪŋk/，同 wink（眨眼）。

一次眨眼约 100–400 毫秒，Winc 从冷启动到首帧显示只需 95 毫秒：眨眼之间，工作区已经就绪。

| 指标 | 结果 |
| --- | --- |
| 冷启动到第一帧 | 95 ms |
| 打开 100 MB 文件时的内存占用 | 35 MB |
| 打开 3.9 GB、4100 万行的文件 | 154 ms |
| 按键到画面更新 | 1.0 ms |
| 滚动时每帧耗时 | 0.6 ms |

在 macOS 上测得，随硬件和系统负载略有不同。

## 功能

| 领域 | 能力 |
| --- | --- |
| 编辑 | 多光标、查找替换、拆分窗格、系统输入法、GB 级文件中流畅滚动、交互式颜色选择器，以及可用于预览、文件树和 Git 日志的 Vim 模式 |
| 语法 | 常见编程语言、标记语言、数据和配置格式的高亮，以及不依赖语言服务器的跳转定义和查找用法 |
| LSP | 语言服务器协议支持：补全、悬停提示、诊断、内联提示、跳转定义、查找引用、重命名和代码操作，支持内置及项目级自定义服务器 |
| 格式化 | 调用 rustfmt、Prettier、Black、Ruff、gofmt 等外部工具格式化整个文件 |
| 预览 | 支持实时编辑、大纲、公式和 Mermaid 图的 Markdown 预览，以及图片、SVG、PDF 和 LaTeX（macOS 和 Windows；Linux 上预览 PDF 需安装 poppler-utils）、Word 文档、表格，随时切回源代码 |
| Git | 多仓库与工作树支持、并排差异（词级高亮）、在一个标签页中查看全部未提交的更改、暂存区或勾选提交、按块暂存、推送、含分支树与工作区对比的提交图、逐行追溯 |
| 项目 | 文件树、快速打开、遵循 `.gitignore` 与 `files.exclude` 的项目搜索，可在全局搜索弹窗或「在文件中查找」的对话框中使用，结果以列表或树形显示 |
| 终端 | 内置终端，支持拆分窗格、标签页组、独立浅/深色主题，自动加载项目内的 Python 虚拟环境；在 `.winc/run.json` 中保存运行配置，或在终端中直接运行当前的 Python、shell 脚本 |
| 远程 | SSH 远程：在 Linux、macOS 和 Windows 主机的目录中编辑、搜索、格式化、使用 Git 和终端；Windows 上可打开 WSL 发行版中的目录 |
| 插件 | 可扩展插件系统，支持自定义命令、主题、语言和语言服务器 |
| 界面 | 多套内置浅色和深色主题，支持用 JSON 文件自定义主题，完整的英文、简体中文和繁体中文界面 |
| 模块 | Git、终端、SSH 远程、LSP 和插件均可单独关闭；首次启动时在开始页设置外观、主题、语言和模块 |
| 更新 | 三个平台都有签名的应用内更新，更新后可在应用内查看更新日志 |

触摸屏上可点按按钮和定位光标、双击选词、滑动滚动、拖动滚动条和分隔条，长按 500 毫秒打开右键菜单。Windows 上的标题栏和窗口边缘也支持触摸操作，吸附效果与鼠标一致。

图片、SVG 和 PDF 预览可按住 Ctrl（macOS 为 ⌘）滚动、双指捏合，或按 Ctrl/⌘ 加 `+`、`-`、`0` 缩放，鼠标所指的位置保持不动。放大后滚动或拖动查看，双击恢复适应窗口。

要让某个项目的 Python 文件使用 Pyright，可在该目录的 `.winc/config.json` 中写入 `{"lsp":{"select":{"python":"pyright-langserver"}}}`。程序名从该语言已配置的命令中选，未配置命令时可选内置服务器。要使用项目自己环境中安装的服务器（`.venv`、`node_modules/.bin` 等），可将值写为 `"environment"`。首次启动选中的服务器时，Winc 会请你确认。名称无法识别时，Winc 自动改用默认服务器并显示警告。

在「设置 › 插件 › 浏览」中从 Winc 官方获取插件列表。安装时，Winc 从 GitHub 下载列表指定的提交，校验所选插件的文件，仅安装这个插件。通过列表安装的插件按收录版本检查更新。

手动安装时，在「添加插件」中选择 Git 地址、文件夹或 ZIP 压缩包。仓库中的插件位于 `plugins/<目录>/plugin.json`，可以选择仓库根目录、其中的 `plugins/` 目录或单个插件目录，也支持 GitHub 源码 ZIP。来源包含多个插件时，可选择需要安装的插件。从 Git 地址安装的插件按仓库默认分支检查更新，文件夹和 ZIP 安装通过重新安装新副本更新。

## 平台

| 平台 | 要求 | 安装包 |
| --- | --- | --- |
| macOS | macOS 11 及以上，Apple 芯片或 Intel | 磁盘映像、Homebrew |
| Linux | x86_64 或 ARM64，glibc 2.28 及以上，X11 或 Wayland | AppImage、deb、rpm、Arch 软件源 |
| Windows | Windows 10 1809 及以上，x86_64 | NSIS、MSI、便携 ZIP |

本仓库自行发布：版本在
[GitHub Releases](https://github.com/xinggaoya/winc/releases)，发布说明由两次发布之间的提交记录
生成。

可从 [winc.si](https://winc.si/zh-cn/downloads) 下载，所有版本见 [GitHub Releases](https://github.com/DEEIX-AI/Winc/releases)。winc 主要在 macOS 上开发和测试。

macOS 上也可以通过 Homebrew 安装，安装的版本在应用内更新。

```sh
brew install --cask winc
```

Windows 上也可以通过 winget 或 Scoop 安装。winget 安装的版本在应用内更新，Scoop 安装的版本用 `scoop update winc` 更新。

```powershell
winget install DEEIX-AI.Winc
scoop bucket add extras; scoop install extras/winc
```

在 Arch Linux 及 CachyOS、Omarchy 等基于 Arch 的发行版（x86_64）上，可从官方软件源安装 winc，之后随 `sudo pacman -Syu` 更新。

```bash
sudo pacman -S winc
```

也可以改用 winc 的签名软件源，它同时提供 Arch Linux ARM（aarch64）的包。以下命令添加该软件源并排在其他软件源之前，使 pacman 从中安装和更新 winc；已添加过的再运行一次即可调整顺序。

```bash
curl --proto '=https' --tlsv1.2 -fLO https://winc.si/releases/arch/install-arch.sh && sudo bash install-arch.sh
```

便携 ZIP 把设置和状态保存在 `winc.exe` 旁边的 `data` 目录中，没有该目录时保存在用户目录中。

## 命令行

```bash
winc .                  # 打开当前目录
winc -a .               # 将当前目录添加到当前窗口
winc file.rs:12:5       # 打开文件并跳到指定的行和列
winc file.rs 12 5       # 行列号也可分开写，与已有文件或目录同名时优先按路径打开
winc --wait file        # 等标签页关闭后再退出，例如作为 Git 的编辑器
cargo build 2>&1 | winc -   # 读取标准输入
```

Homebrew、Windows 安装包、winget、Scoop，以及 deb、rpm 和 Arch 包会把 `winc` 加入 `PATH`，便携 ZIP 不会。macOS 上在菜单栏选择「Winc → 安装 winc 命令…」，或在命令面板中运行「Shell 命令：安装 winc 命令」；AppImage 请使用命令面板。

macOS 上应用由系统启动，因此不继承 shell 的环境变量。用 `winc --new-instance` 保留它们。

## 从源码构建

winc 用 Rust 1.99.1 构建，`rust-toolchain.toml` 会自动选择工具链。Windows 上还需要
[Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/)（"使用 C++ 的桌面开发"
工作负载，含 MSVC v143 与 Windows SDK）。

```bash
cargo run --release                 # 构建并运行
cargo run --release -- <path>       # 打开文件或目录
```

版本号、签名配置与发布流程见 [Releasing winc](release/README.md)；本仓库的发布办法（抬高
`VERSION`、打 tag、推送 tag）与上游同步办法见 [UPSTREAM.md](UPSTREAM.md)。

## 开发

```bash
cargo xtask test                    # 在 macOS 和 Linux 上只测和 HEAD 相比改动涉及的 crate
cargo xtask test --all              # 在 macOS 和 Linux 上测试整个 workspace
cargo clippy --workspace --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo xtask bench                   # 对照预算测启动、内存与滚动
```

在 Windows 上，运行 `cargo test --workspace --locked --no-fail-fast` 测试整个 workspace。

界面由 Rust 编写，窗口用 winit，渲染由 [CPUI](https://github.com/DEEIX-AI/cpui) 的渲染层 `cpui-render` 在 CPU 上完成。

工作区按职责拆成若干 crate：

| crate | 职责 |
| --- | --- |
| `winc-core` | 文本、编辑、撤销、差异等与界面无关的基础 |
| `winc-syntax` | 语法高亮：内置 `limn` 语法与运行时混合 DFA 语言定义 |
| `winc-search` | 项目搜索、`.gitignore` 与 `files.exclude` 过滤、后台搜索工作线程 |
| `winc-lsp` | 语言服务器协议客户端、服务生命周期与协议类型 |
| `winc-editor` | 文档、文件树、Git、格式化等编辑器逻辑 |
| `winc-emoji` | Emoji 元数据与查找表 |
| `winc-vim` | Vim 模式的无界面部分：按键记法、命令表、命令的解析与求值 |
| `winc-backend` | 文件系统的访问入口，区分本机路径与远端主机上的路径 |
| `winc-server` | 运行在远端主机上的服务进程，经 SSH 为本机执行文件操作 |
| `winc-watch` | 在文件所在的机器上监视目录（WSL 发行版内、远端主机上） |
| `winc-preview` | 图片、SVG、Markdown、PDF、Word 文档、表格预览 |
| `winc-typeset` | Markdown 预览的排版 |
| `winc-pty` | 终端模拟与伪终端辅助进程 |
| `winc-config` | 配置文件与状态文件 |
| `winc-i18n` | 界面文案（Fluent 文案包） |
| `winc-version` | 产品版本，读自 `VERSION` 文件 |
| `winc-app` | 应用本体：窗口、事件与视图 |
| `winc` | 可执行文件入口，只调用 `winc-app` |
| `xtask` | 开发自动化：测试、基准与打包 |

本次二次开发新增或改动的部分集中在：

| 位置 | 内容 |
| --- | --- |
| `crates/winc-config/src/config/panels.rs` | 面板种类与左右两栏的默认排法 |
| `crates/winc-app/src/layout/columns.rs` | 三栏布局里各面板的几何 |
| `crates/winc-app/src/app/workspace/columns.rs` | 面板属于哪一栏、焦点与右栏开关 |
| `crates/winc-app/src/app/workspace/workspaces.rs` | 工作区登记表与各自的现场 |
| `crates/winc-app/src/app/workspace/switch.rs` | 工作区的切换、关闭与新增 |
| `crates/winc-app/src/app/workspace/bar.rs` | 左栏顶部的工作区标签条 |
| `crates/winc-app/src/app/settings/panels.rs` | 「面板」设置页的操作 |
| `crates/winc-app/src/layout/settings/panels.rs` | 「面板」设置页的几何 |
| `crates/winc-app/src/view/workspace/columns.rs` | 左右两栏的绘制 |

## 与上游同步

本仓库保留上游的历史，`upstream` 远程指向官方仓库，`origin` 指向本仓库。同步步骤、冲突高发区与
分支约定见 **[UPSTREAM.md](./UPSTREAM.md)**。

```bash
git remote -v                       # origin: 本仓库；upstream: DEEIX-AI/Winc
git fetch upstream
git merge upstream/dev              # 把上游的改动并进来
```

## 贡献

上游的贡献指南见 [.github/CONTRIBUTING.md](.github/CONTRIBUTING.md)：上游项目在 `dev` 分支上开发，
本仓库在自己的 `main` 分支上开发。本仓库的改动以提交信息说明，见 [CHANGELOG.md](./CHANGELOG.md)。
所有贡献者都要签署[贡献者许可协议](.github/CLA.md)，并遵守[行为准则](.github/CODE_OF_CONDUCT.md)。
报告安全漏洞见 [SECURITY.md](.github/SECURITY.md)。

## 赞助

Winc 免费开源，感谢每一位赞助者。您的支持将持续投入 Winc 的开发与维护。

- **个人**：爱发电按月支持，或微信扫码赞赏
- **企业**：接受赞助与合作，来信请注明来意
- **基础设施**：提供 CI 运行器、服务器等资源

个人赞助请前往官方页面 [winc.si/sponsor](https://winc.si/sponsor)，或：

<details>
<summary>爱发电与微信赞赏码</summary>
<br>

爱发电：[afdian.com/a/chenyme](https://afdian.com/a/chenyme)

<img src="https://winc.si/sponsor/wechat.jpg" alt="微信赞赏码" width="220">

</details>

企业与基础设施赞助请联系 [support@deeix.com](mailto:support@deeix.com) 或 [chenyme03@gmail.com](mailto:chenyme03@gmail.com)。

Windows 版本的签名由 [SignPath.io](https://signpath.io) 提供，证书由 [SignPath Foundation](https://signpath.org) 签发，详见[代码签名政策](.github/SECURITY.md#code-signing-policy)。

希望列入赞助者名单？请发邮件至 [support@deeix.com](mailto:support@deeix.com)，注明昵称，可附想说的话。

## 联系方式

- 上游主页：[winc.si](https://winc.si)
- 上游邮箱：[support@deeix.com](mailto:support@deeix.com)
- Telegram：[t.me/deeix_chat](https://t.me/deeix_chat)
- Discord：[discord.gg/6jd567tUkH](https://discord.gg/6jd567tUkH)
- QQ 群：260867503
- X：[@DEEIX_AI](https://x.com/DEEIX_AI)

## 相关链接

- 本仓库：<https://github.com/xinggaoya/winc>
- 上游项目：<https://github.com/DEEIX-AI/Winc>
- [CPUI](https://github.com/DEEIX-AI/cpui)
- [Rust](https://www.rust-lang.org)
- [DEEIX AI](https://deeix.com)
- [LINUX DO](https://linux.do)

## 许可

winc 以 [GNU General Public License v3.0 or later](LICENSE)（GPL-3.0-or-later）授权；0.2.0 之前的版本以 Apache License 2.0 授权。
本仓库是上游的二次开发版本，沿用同一许可，并保留上游的版权声明。另见 [NOTICE](NOTICE)。
