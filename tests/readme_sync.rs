//! 文档同步测试（plan-3 P0-1/A2）：README 功能表行数必须与 `PageId::ALL`
//! 条目数一致，页面增删后忘记同步 README 时 CI 即红。
//!
//! 本 crate 为纯二进制形态（无 lib target），故以源码文本解析计数，
//! 与 tests/architecture.rs 共用同一手法。

fn manifest_file(rel: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("读取 {} 失败：{e}", path.display()))
}

fn count_all_pages(app_state_src: &str) -> usize {
    let start = app_state_src
        .find("pub const ALL")
        .expect("PageId::ALL 定义缺失");
    let after = &app_state_src[start..];
    let end = after.find("];").expect("PageId::ALL 未闭合");
    after[..end].matches("PageId::").count()
}

fn count_readme_feature_rows(readme: &str) -> usize {
    let start = readme
        .find("## 界面与功能")
        .expect("README 界面与功能章节缺失");
    let after = &readme[start..];
    let end = after.find("### plan-2 增量").unwrap_or(after.len());
    after[..end]
        .lines()
        .filter(|l| l.starts_with("| **") && l.contains(" | "))
        .count()
}

#[test]
fn readme_feature_table_matches_page_count() {
    let app_state = manifest_file("src/app_state.rs");
    let readme = manifest_file("README.md");
    let pages = count_all_pages(&app_state);
    let rows = count_readme_feature_rows(&readme);
    assert_eq!(
        rows, pages,
        "README 功能表行数（{rows}）与 PageId::ALL（{pages}）不一致，请同步更新 README 功能表"
    );
    assert!(
        readme.contains(&format!("{pages} 个页面")),
        "README 应声明「{pages} 个页面」"
    );
}
