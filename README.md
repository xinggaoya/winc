<p align="center">
  <img src="./crates/winc-app/assets/icon.svg" alt="winc" width="128" />
</p>

<h1 align="center">Winc · Secondary Development</h1>

<p align="center">
  A lighter, faster, more comfortable desktop editor — with multi-workspace mode, a three-column
  layout, and a configurable panel arrangement on top of upstream.
</p>

<p align="center">
  English | <a href="./README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="https://winc.si"><img alt="Website" src="https://img.shields.io/badge/Website-winc.si-black" /></a>
  <a href="https://discord.gg/6jd567tUkH"><img alt="Discord" src="https://img.shields.io/badge/Discord-Join-5865f2?logo=discord&logoColor=white" /></a>
  <a href="https://winc.si/sponsor"><img alt="Sponsor" src="https://img.shields.io/badge/Sponsor-%E2%9D%A4-ea4aaa" /></a>
  <a href="./LICENSE"><img alt="License" src="https://img.shields.io/badge/License-GPL--3.0--or--later-blue" /></a>
  <a href="https://github.com/DEEIX-AI/cpui"><img alt="Built with CPUI" src="https://img.shields.io/badge/Built%20with-CPUI-6e40c9" /></a>
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-b7410e" />
  <img alt="Platforms" src="https://img.shields.io/badge/Platforms-macOS%20%7C%20Linux%20%7C%20Windows-555" />
</p>

<p align="center">
  <a href="https://winc.si/downloads"><img alt="Download Winc" src="./.github/assets/download-en.svg" /></a>
</p>

## What this is

This is a **secondary development branch** of the upstream project
[Winc](https://github.com/DEEIX-AI/Winc) — a desktop editor written in Rust with its own rendering
engine: it starts in 0.1 seconds and uses just 52 MB of memory with 100,000 lines open. Multiple
cursors, find and replace, and side-by-side diffs are all there, and every keystroke and scroll
responds instantly.

This repository adds three interface changes on top of upstream (see
[Secondary development](#secondary-development)):

1. **Multi-workspace mode** — run several projects in one window and switch between them freely;
2. **A three-column layout** — files on the left, editor and terminal in the fixed middle column,
   Git and other panels on the right;
3. **A configurable panel arrangement** — drag panels between the columns, reorder them, and have
   the arrangement persisted in the configuration.

The upstream address, the sync workflow, and the change records live in
**[UPSTREAM.md](./UPSTREAM.md)** and **[CHANGELOG.md](./CHANGELOG.md)**.

| Repository | Address |
| --- | --- |
| This repository (secondary development) | <https://github.com/xinggaoya/winc> |
| Upstream project | <https://github.com/DEEIX-AI/Winc> |
| Upstream website | <https://winc.si> |

## Secondary development

### 1. Multi-workspace mode

Several projects live in one window at the same time. Each one keeps its own state — open tabs, the
expanded state of the file tree, the Git status, and the terminal session — and switching back finds
everything as it was.

- The projects open in the window are tabs at the top of the left column; the open one is filled and
  the others are muted. Click a tab to switch, drag it to reorder. Its close button appears once the
  pointer rests on it, so passing over does not close anything — and a notice offers an undo.
- The row scrolls sideways when the column is too narrow, and the `⌄` at its right lists every
  project, so the ones out of sight are still one click away.
- The projects open in the window come back the next time winc starts, each with its own tabs.
- Opening a folder no longer closes the previous one: it stays as another workspace (turn the mode
  off in the settings to get the old behaviour back).
- Closing a project closes only that one; the others keep running.
- Shortcuts: `⌘⌃→` / `⌘⌃←` switch to the next and previous workspace, `⌘⌃W` closes the current one
  (`Ctrl+Alt+N` / `Ctrl+Alt+P` / `Ctrl+Alt+W` on Windows and Linux).

### 2. A three-column layout

The window is split into three columns:

| Column | Contents |
| --- | --- |
| Left | The file tree and other panels, with the workspace tabs and the project menu on top |
| Middle (fixed) | The tab bar, the editor, and the terminal |
| Right | The Git commit view and other panels |

- The three cards are spaced the same on both sides: the gap between the left column and the editor
  matches the one between the editor and the right column.

- The panel button at the top right of the window collapses and expands the right column. The button
  stays where it is, so it can be pressed again to bring the column back.
- The divider on the left edge of the right column resizes it.
- The middle column is not configurable: the editor and the terminal always stay together.

### 3. A configurable panel arrangement

The **Panels** page of the settings (`⌘,` → Panels) can:

- drag the `≡` handle at the start of a row to move a panel to another column or another position;
- move a panel up or down, send it to the other column, or hide it with the buttons at the end of
  the row;
- change the width of the right column.

The arrangement is written to the configuration file (see [Configuration](#configuration)) and is
restored on the next start.

### Configuration

The `panels` section of the configuration file says which panels are in which column and in what
order; `multiWorkspace` turns multi-workspace mode on and off:

```jsonc
{
  "panels": {
    "left": ["files"],              // left column: the file tree
    "right": ["commit"],           // right column: the commit view
    "rightWidth": 320               // width of the right column (180–720)
  },
  "multiWorkspace": true           // multi-workspace mode (on by default)
}
```

Panel names: `files` (file tree), `search` (project-wide search), `commit` (the Git commit view).

## Overview

winc is a desktop editor built with Rust and [CPUI](https://github.com/DEEIX-AI/cpui), our own UI toolkit. It starts in about a tenth of a second, stays light with large files open, and responds to every keystroke and scroll at once.

Winc is pronounced /wɪŋk/, like *wink*. 

A blink takes 100–400 ms; Winc goes from a cold start to its first frame in 95 ms, ready in the wink of an eye.

| Measure | Result |
| --- | --- |
| Cold start to first frame | 95 ms |
| Memory with a 100 MB file open | 35 MB |
| Opening a 3.9 GB file with 41 million lines | 154 ms |
| Keystroke to frame | 1.0 ms |
| Frame time while scrolling | 0.6 ms |

Measured on macOS; results vary with hardware and system load.

## Features

| Area | Capabilities |
| --- | --- |
| Editing | Multiple cursors, find and replace, split panes, native input methods, smooth scrolling in gigabyte-sized files, interactive color picker, and a Vim mode that also works in previews, the file tree, and Git logs |
| Syntax | Highlighting for common programming, markup, data, and configuration languages, with lightweight go-to-definition and find usages that need no language server |
| LSP | Language Server Protocol support with completions, hover, diagnostics, inlay hints, go-to-definition, find references, rename, and code actions, using built-in or project-selected servers |
| Formatting | Whole-file formatting through rustfmt, Prettier, Black, Ruff, gofmt, and other external tools |
| Preview | Live-editable Markdown with outline, math, and Mermaid diagrams, plus images, SVG, PDF and LaTeX (macOS and Windows, and PDF on Linux with poppler-utils), Word documents, and spreadsheets, with the source one click away |
| Git | Multi-repository support, worktrees, side-by-side diffs with word-level highlights, all uncommitted changes in one tab, staging area or checkbox commits, hunk staging, push, commit graph with branch tree and working-tree comparison, and blame |
| Project | A file tree, quick open, and project search that follows `.gitignore` and `files.exclude`, in the sidebar or a dialog, with results as a list or a tree |
| Terminal | An integrated terminal with split panes, tab groups, independent light/dark theme, and automatic project Python environments; save run configurations in `.winc/run.json`, or run the current Python or shell script in the terminal |
| Remote | SSH remote: edit, search, format, use Git, and open terminals in folders on Linux, macOS and Windows hosts; on Windows, open folders in WSL distributions |
| Plugins | Extensible plugin system for custom commands, themes, languages, and language servers |
| Interface | Built-in light and dark themes, custom themes from JSON files, and a complete interface in English, Simplified Chinese, and Traditional Chinese |
| Modules | Git, the terminal, SSH remote, LSP, and plugins can each be turned off; the start page sets up appearance, theme, language, and modules on first launch |
| Updates | Signed in-app updates on all three platforms, with the release notes shown after each update |

On touchscreens, tap to press buttons and place the caret, double-tap to select a word, swipe to scroll, drag scrollbars and dividers, and hold for 500 ms to open the context menu. On Windows, the title bar and window edges also respond to touch, with the same snapping as the mouse.

Image, SVG, and PDF previews zoom with Ctrl (⌘ on macOS) and the wheel, a pinch, or Ctrl/⌘ with `+`, `-`, and `0`, keeping the point under the pointer in place. Scroll or drag to pan, and double-click to fit the window again.

To use Pyright for Python in one project, put `{"lsp":{"select":{"python":"pyright-langserver"}}}` in that folder’s `.winc/config.json`. Choose a program name from the language’s configured commands, or from its built-in servers if no commands are configured. To use the server installed in the project’s own environment (`.venv`, `node_modules/.bin`, and similar), use `"environment"` as the value. Winc asks for confirmation before starting the selected server. If the name isn’t recognised, Winc falls back to the default server and shows a warning.

Open **Settings › Plugins › Browse** to get the official Winc plugin list. Winc downloads the listed commit from GitHub, verifies the selected plugin’s files, and installs only that plugin. Updates follow the versions in the list.

For manual installation, choose **Add Plugin** and select a Git URL, a folder or a ZIP archive. A repository keeps its plugins in `plugins/<directory>/plugin.json`. You can select the repository, its `plugins/` folder or an individual plugin folder. GitHub source ZIPs are also supported. When a source contains several plugins, choose which ones to install. Plugins installed from a Git URL check for updates on the repository’s default branch. Folder and ZIP installations are updated by installing a new copy.

## Platforms

| Platform | Requirements | Package |
| --- | --- | --- |
| macOS | macOS 11 or later, Apple silicon or Intel | Disk image, Homebrew |
| Linux | x86_64 or ARM64, glibc 2.28 or later, X11 or Wayland | AppImage, deb, rpm, Arch repository |
| Windows | Windows 10 1809 or later, x86_64 or ARM64 | NSIS, MSI, portable ZIP, winget, Scoop |

Download winc from [winc.si](https://winc.si/downloads); every version is on [GitHub Releases](https://github.com/DEEIX-AI/Winc/releases). winc is developed and tested mainly on macOS.

This repository publishes its own releases: every version is on
[GitHub Releases](https://github.com/xinggaoya/winc/releases), and the release notes are taken from
the commit log.

On macOS, winc is also available through Homebrew, and Homebrew installs update in the app.

```sh
brew install --cask winc
```

On Windows, winc is also available through winget and Scoop. winget installs update in the app; Scoop installs update with `scoop update winc`.

```powershell
winget install DEEIX-AI.Winc
scoop bucket add extras; scoop install extras/winc
```

On Arch Linux and Arch-based distributions such as CachyOS and Omarchy (x86_64), install winc from the official repository; it then updates with `sudo pacman -Syu`.

```bash
sudo pacman -S winc
```

To use the signed winc repository instead, which also serves Arch Linux ARM (aarch64), run this command. It adds the repository ahead of the others so that pacman installs and updates winc from it; running it again reorders an earlier setup.

```bash
curl --proto '=https' --tlsv1.2 -fLO https://winc.si/releases/arch/install-arch.sh && sudo bash install-arch.sh
```

The portable ZIP keeps settings and state in the `data` folder beside `winc.exe`. Without that folder, they are kept in the user profile.

## Command Line

```bash
winc .                  # open the current folder
winc -a .               # add the current folder to the current window
winc file.rs:12:5       # open a file at a line and column
winc file.rs 12 5       # line and column as separate arguments (existing paths take priority)
winc --wait file        # wait until the tab closes, for example as the Git editor
cargo build 2>&1 | winc -   # read standard input
```

Homebrew, the Windows installers, winget, Scoop, and the deb, rpm, and Arch packages put `winc` on `PATH`; the portable ZIP does not. On macOS, choose **Winc → Install winc Command…** in the menu bar or run **Shell Command: Install winc Command** from the command palette; for the AppImage, use the command palette.

On macOS the app is launched by the system and does not inherit the environment of your shell. Run `winc --new-instance` to keep it.

## Building from Source

winc builds with Rust 1.99.1; `rust-toolchain.toml` selects the toolchain automatically. On Windows
the [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) are needed as well
(the "Desktop development with C++" workload, with MSVC v143 and the Windows SDK).

```bash
cargo run --release                 # build and run
cargo run --release -- <path>       # open a file or folder
```

For versioning, signing configuration and release workflows, see [Releasing winc](release/README.md);
for how this repository releases (raise `VERSION`, tag, push the tag) and how it syncs with the
upstream, see [UPSTREAM.md](./UPSTREAM.md).

## Development

```bash
cargo xtask test                    # test the crates changed since HEAD on macOS and Linux
cargo xtask test --all              # test the whole workspace on macOS and Linux
cargo clippy --workspace --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo xtask bench                   # measure startup, memory, and scrolling against budgets
```

On Windows, use `cargo test --workspace --locked --no-fail-fast` to test the whole workspace.

The interface is written in Rust. Windows come from winit, and rendering is done on the CPU by [CPUI](https://github.com/DEEIX-AI/cpui)'s renderer, `cpui-render`. On macOS, frames are written directly to an IOSurface.

The workspace is split into crates by responsibility:

| Crate | Responsibility |
| --- | --- |
| `winc-core` | Text, editing, undo, and diffing, independent of the interface |
| `winc-syntax` | Syntax highlighting: built-in `limn` grammars and runtime hybrid-DFA language definitions |
| `winc-search` | Project search, `.gitignore` and `files.exclude` filtering, and background search workers |
| `winc-lsp` | Language Server Protocol client, server lifecycle, and protocol types |
| `winc-editor` | Editor logic: documents, file tree, Git, and formatting |
| `winc-emoji` | Emoji metadata and lookup tables |
| `winc-vim` | Vim mode without the interface: key notation, the command table, parsing, and evaluation |
| `winc-backend` | File system access for local paths and for paths on remote hosts |
| `winc-server` | The server process that runs on a remote host and serves file operations over SSH |
| `winc-watch` | Watches folders on the machine that holds them (WSL distributions, remote hosts) |
| `winc-preview` | Previews for images, SVG, Markdown, PDF, Word documents, and spreadsheets |
| `winc-typeset` | Layout for the Markdown preview |
| `winc-pty` | Terminal emulation and the pseudo-terminal helper process |
| `winc-config` | Configuration and state files |
| `winc-i18n` | Interface strings (Fluent bundles) |
| `winc-version` | The product version, read from the `VERSION` file |
| `winc-app` | The application: windows, events, and views |
| `winc` | The executable's entry point, which only calls into `winc-app` |
| `xtask` | Development automation: tests, benchmarks, and packaging |

The secondary development is concentrated in these places:

| Location | Contents |
| --- | --- |
| `crates/winc-config/src/config/panels.rs` | The panel kinds and the default arrangement of the two columns |
| `crates/winc-app/src/layout/columns.rs` | The geometry of the panels inside a column |
| `crates/winc-app/src/app/workspace/columns.rs` | Which column a panel is in, the focus, and the right column's switch |
| `crates/winc-app/src/app/workspace/workspaces.rs` | The workspace registry and the state of each workspace |
| `crates/winc-app/src/app/workspace/switch.rs` | Switching, closing, and adding workspaces |
| `crates/winc-app/src/app/workspace/bar.rs` | The workspace tabs at the top of the left column |
| `crates/winc-app/src/app/settings/panels.rs` | The actions of the Panels settings page |
| `crates/winc-app/src/layout/settings/panels.rs` | The geometry of the Panels settings page |
| `crates/winc-app/src/view/workspace/columns.rs` | Drawing the two side columns |

## Syncing with upstream

This repository keeps the upstream history. The `upstream` remote points at the official repository
and `origin` at this one. The sync steps, the areas where conflicts are likely, and the branch
conventions are in **[UPSTREAM.md](./UPSTREAM.md)**.

```bash
git remote -v                       # origin: this repository; upstream: DEEIX-AI/Winc
git fetch upstream
git merge upstream/dev              # bring the upstream changes in
```

## Contributing

The upstream contribution guide is in [.github/CONTRIBUTING.md](.github/CONTRIBUTING.md); the
upstream project develops on the `dev` branch, this repository on `main`. The changes here are
described in the commit messages and in [CHANGELOG.md](./CHANGELOG.md). All contributors sign the
[Contributor License Agreement](.github/CLA.md) and follow the [Code of Conduct](.github/CODE_OF_CONDUCT.md). To report a vulnerability, see [SECURITY.md](.github/SECURITY.md).

## Sponsorship

Winc is free and open source. Thank you to every sponsor: your support goes into developing and maintaining Winc.

- **Individuals:** monthly on Afdian, or once with WeChat Pay
- **Companies:** open to sponsorship and partnerships; please say what you have in mind when you write
- **Infrastructure:** CI runners, servers and other resources

To sponsor as an individual, visit [winc.si/sponsor](https://winc.si/sponsor), or:

<details>
<summary>Afdian and WeChat Pay</summary>
<br>

Afdian: [afdian.com/a/chenyme](https://afdian.com/a/chenyme)

<img src="https://winc.si/sponsor/wechat.jpg" alt="WeChat Pay QR code" width="220">

</details>

For company or infrastructure sponsorship, write to [support@deeix.com](mailto:support@deeix.com) or [chenyme03@gmail.com](mailto:chenyme03@gmail.com).

Windows code signing is provided by [SignPath.io](https://signpath.io), with a certificate by the [SignPath Foundation](https://signpath.org). See our [Code Signing Policy](.github/SECURITY.md#code-signing-policy).

Want to be listed as a sponsor? Email [support@deeix.com](mailto:support@deeix.com) your name, and a message if you like.

## Contact

- Upstream website: <https://winc.si>
- Upstream email: <support@deeix.com>
- Telegram: <t.me/deeix_chat>
- Discord: <https://discord.gg/6jd567tUkH>
- QQ group: 260867503
- X: [@DEEIX_AI](https://x.com/DEEIX_AI)

<img src="./.github/assets/qq-group.jpg" alt="QR code for QQ group 260867503" width="200" />

## Links

- This repository: <https://github.com/xinggaoya/winc>
- Upstream project: <https://github.com/DEEIX-AI/Winc>
- [CPUI](https://github.com/DEEIX-AI/cpui)
- [Rust](https://www.rust-lang.org)
- [DEEIX AI](https://deeix.com)
- [LINUX DO](https://linux.do)

## License

winc is licensed under the [GNU General Public License, version 3](LICENSE) or (at your option) any later version. Versions before 0.2.0 were released under the Apache License, Version 2.0. See [NOTICE](NOTICE). This
repository is a secondary development of the upstream project, keeps the same license, and preserves
the upstream copyright notices.
