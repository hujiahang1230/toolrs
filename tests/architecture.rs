//! 分层门禁（plan-3 P1-4/A5）：以 CI 测试把分层约定变成机器可执行规则。
//!
//! - `src/ui/**` 禁止直接 `use crate::tools::`（页面须经 services 门面或 app_state）；
//! - `src/tools/**` 禁止依赖 egui/eframe 与 ui 层（保持纯数据层）。
//!
//! 现状基线：以下 14 个页面文件历史上直连 tools（多为结果类型引用），列入白名单豁免；
//! 白名单只减不增——新增文件直连 tools 会让 CI 变红，迁移文件时从白名单移除一行。
//! 本 crate 为纯二进制形态（无 lib target），故以源码文本扫描实现。

use std::path::{Path, PathBuf};

const KNOWN_UI_TOOLS_FILES: &[&str] = &[
    "src/ui/pages/page_cliphist.rs",
    "src/ui/pages/page_du.rs",
    "src/ui/pages/page_files.rs",
    "src/ui/pages/page_finder.rs",
    "src/ui/pages/page_hosts.rs",
    "src/ui/pages/page_network_tools.rs",
    "src/ui/pages/page_performance.rs",
    "src/ui/pages/page_privacy.rs",
    "src/ui/pages/page_rename.rs",
    "src/ui/pages/page_screenshot.rs",
    "src/ui/pages/page_startup.rs",
    "src/ui/pages/page_texttool.rs",
    "src/ui/pages/page_unlock.rs",
    "src/ui/pages/page_users.rs",
];

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("读取 {} 失败：{e}", dir.display()));
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs(&path, out);
        } else if path.extension() == Some(std::ffi::OsStr::new("rs")) {
            out.push(path);
        }
    }
}

fn rel(path: &Path) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("读取 {} 失败：{e}", path.display()))
}

#[test]
fn ui_must_not_import_tools_directly() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
    let mut files = Vec::new();
    collect_rs(&root, &mut files);
    let mut offending = Vec::new();
    for f in &files {
        let r = rel(f);
        if read(f).contains("crate::tools::") && !KNOWN_UI_TOOLS_FILES.contains(&r.as_str()) {
            offending.push(r);
        }
    }
    assert!(
        offending.is_empty(),
        "UI 绕过 services 直连 tools（新增违规，请改经 services/app_state，或说明理由后加入基线白名单）: {offending:?}"
    );
}

#[test]
fn tools_must_not_depend_on_egui() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tools");
    let mut files = Vec::new();
    collect_rs(&root, &mut files);
    let mut offending = Vec::new();
    for f in &files {
        let src = read(f);
        if src.contains("eframe") || src.contains("egui::") || src.contains("crate::ui") {
            offending.push(rel(f));
        }
    }
    assert!(
        offending.is_empty(),
        "tools 数据层禁止依赖 egui/eframe/ui（保持纯数据 API）: {offending:?}"
    );
}
