//! 产品版本号。
//!
//! 版本号写在仓库根目录的 `VERSION` 文件里，编译时嵌入；发布脚本读的是同一个文件
//! （`release/common/version.mjs`）。各 crate 的包版本（`CARGO_PKG_VERSION`）不随发布变化：
//! 包版本参与编译产物的散列，一变所有 crate 都要从头重新编译，旧产物留在 `target` 里。

/// 产品版本号，例如 `0.1.592`。
pub const VERSION: &str = include_str!("../../../VERSION").trim_ascii();

/// 本仓库同步到的上游版本：插件清单中的 `winc` 兼容范围与插件脚手架按它判断（本仓库的发布
/// 版本号见 [`VERSION`]，两者分开计数）。同步上游后随上游版本更新。
pub const UPSTREAM_VERSION: &str = "0.3.601";
