//! du — 文件夹占用分析 (v0.3 4.2): 基于统一扫描器的栈式聚合
//!
//! 口径 (在 scan §2.5 约定之上):
//! - **自有大小 own**: 直接位于该目录的文件逻辑大小之云占位也计入逻辑口径, 另记 cloud_bytes)
//! - **累计大小 total**: own + 全部子目录 total (自底向上聚合)
//! - 「云端 N 个 / 无法读取 N 个 / 无权限 N 个」为全局标注 (stats), 目录级另标 unreadable
//! - 分配大小 (size_alloc) 按需收集, 仅作参考列 (alloc_known 为分母)

use crate::tools::scan::{self, FileEntry, Options, Stats};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;

/// 单目录聚合
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DirAgg {
    pub path: String,
    pub name: String,
    pub own: u64,
    pub total: u64,
    /// 分配大小合计 (仅成功取得者; 口径分母见 alloc_known)
    pub alloc: u64,
    pub alloc_known: usize,
    pub files: usize,
    pub cloud: usize,
    pub cloud_bytes: u64,
    /// 该目录自身枚举失败 (不可读)
    pub unreadable: bool,
    pub depth: usize,
}

/// 树节点
#[derive(Debug, Clone)]
pub struct Node {
    pub agg: DirAgg,
    pub children: Vec<Node>,
}

/// 分析结果
#[derive(Debug, Clone)]
pub struct Analysis {
    pub root: Node,
    pub stats: Stats,
}

impl Analysis {
    pub fn root_total(&self) -> u64 {
        self.root.agg.total
    }
}

fn parent_of(path: &str) -> Option<String> {
    let p = path.trim_end_matches('\\');
    match p.rfind('\\') {
        Some(i) if i > 0 || p[..1].contains(':') => {
            // "C:\x" → "C:"; "\\srv\s" → "\\srv"; "C:" → None
            let par = &p[..i];
            if par.ends_with(':') && par.len() == 2 {
                Some(par.to_string())
            } else if !par.is_empty() {
                Some(par.to_string())
            } else {
                None
            }
        }
        _ => None,
    }
}

fn name_of(path: &str) -> String {
    let p = path.trim_end_matches('\\');
    match p.rfind('\\') {
        Some(i) => p[i + 1..].to_string(),
        None => p.to_string(),
    }
}

/// 聚合构建器 (纯逻辑 — 扫描回调喂入, 测试可直接驱动)
#[derive(Default)]
pub struct Builder {
    dirs: HashMap<String, DirAgg>,
    root: String,
}

impl Builder {
    pub fn new(root: &str) -> Self {
        let root = root.trim_end_matches('\\').to_string();
        let mut dirs = HashMap::new();
        dirs.insert(
            root.clone(),
            DirAgg {
                path: root.clone(),
                name: name_of(&root),
                depth: 0,
                ..Default::default()
            },
        );
        Self { dirs, root }
    }

    /// 目录回调 (来自 scan::on_dir)
    pub fn on_dir(&mut self, path: &str, ok: bool) {
        let path = path.trim_end_matches('\\').to_string();
        if path == self.root {
            if !ok {
                if let Some(d) = self.dirs.get_mut(&path) {
                    d.unreadable = true;
                }
            }
            return;
        }
        let depth = self.depth_of(&path);
        let e = self.dirs.entry(path.clone()).or_insert_with(|| DirAgg {
            path: path.clone(),
            name: name_of(&path),
            depth,
            ..Default::default()
        });
        if !ok {
            e.unreadable = true;
        }
    }

    /// 文件回调 (来自 scan::on_file)
    pub fn on_file(&mut self, e: &FileEntry) {
        let parent = e.parent.trim_end_matches('\\').to_string();
        let depth = self.depth_of(&parent);
        let agg = self
            .dirs
            .entry(parent.clone())
            .or_insert_with(|| DirAgg {
                path: parent.clone(),
                name: name_of(&parent),
                depth,
                ..Default::default()
            });
        agg.own += e.size_logical;
        if let Some(a) = e.size_alloc {
            agg.alloc += a;
            agg.alloc_known += 1;
        }
        agg.files += 1;
        if e.is_cloud {
            agg.cloud += 1;
            agg.cloud_bytes += e.size_logical;
        }
    }

    fn depth_of(&self, path: &str) -> usize {
        let root = self.root.trim_end_matches('\\');
        let p = path.trim_end_matches('\\');
        if p.len() <= root.len() {
            return 0;
        }
        let rest = &p[root.len()..];
        rest.trim_start_matches('\\').matches('\\').count() + 1
    }

    /// 自底向上计算 total 并组装树 (子节点按 total 降序)
    pub fn finish(self) -> Node {
        // 1) 补齐缺失父目录链 (孤儿文件父目录已由 on_file 建; 中间层若缺则建)
        let mut all: Vec<DirAgg> = self.dirs.into_values().collect();
        // 2) 按路径长度升序保证子先于父处理? — total 需要子完成 → 按 depth 降序处理
        all.sort_by(|a, b| b.depth.cmp(&a.depth).then(a.path.cmp(&b.path)));
        // path → total 累加表
        let mut totals: HashMap<String, u64> = HashMap::new();
        let mut allocs: HashMap<String, u64> = HashMap::new();
        let mut alloc_known: HashMap<String, usize> = HashMap::new();
        for d in &all {
            totals.insert(d.path.clone(), d.own);
            allocs.insert(d.path.clone(), d.alloc);
            alloc_known.insert(d.path.clone(), d.alloc_known);
        }
        // depth 降序: 子的 total 已就绪, 加到父
        for d in &all {
            if d.depth == 0 {
                continue;
            }
            if let Some(par) = parent_of(&d.path) {
                let t = totals[&d.path];
                *totals.entry(par.clone()).or_insert(0) += t;
                let a = allocs[&d.path];
                *allocs.entry(par.clone()).or_insert(0) += a;
                let k = alloc_known[&d.path];
                *alloc_known.entry(par).or_insert(0) += k;
            }
        }
        // 3) 写回 total
        for d in &mut all {
            d.total = totals.get(&d.path).copied().unwrap_or(d.own);
            d.alloc = allocs.get(&d.path).copied().unwrap_or(d.alloc);
            d.alloc_known = alloc_known.get(&d.path).copied().unwrap_or(d.alloc_known);
        }
        // 4) 组树
        let mut by_path: HashMap<String, DirAgg> = all
            .into_iter()
            .map(|d| (d.path.clone(), d))
            .collect();
        let mut children_map: HashMap<String, Vec<String>> = HashMap::new();
        let paths: Vec<String> = by_path.keys().cloned().collect();
        for p in &paths {
            if *p == self.root {
                continue;
            }
            let par = parent_of(p).filter(|q| by_path.contains_key(q));
            let par = match par {
                Some(q) => q,
                None => self.root.clone(), // 挂到根下
            };
            children_map.entry(par).or_default().push(p.clone());
        }
        // 递归组装
        fn build(
            path: &str,
            by_path: &mut HashMap<String, DirAgg>,
            children_map: &mut HashMap<String, Vec<String>>,
        ) -> Node {
            let agg = by_path
                .remove(path)
                .unwrap_or_else(|| DirAgg {
                    path: path.to_string(),
                    name: name_of(path),
                    ..Default::default()
                });
            let mut kids: Vec<Node> = children_map
                .remove(path)
                .unwrap_or_default()
                .iter()
                .map(|c| build(c, by_path, children_map))
                .collect();
            kids.sort_by(|a, b| b.agg.total.cmp(&a.agg.total)); // 大小降序
            Node { agg, children: kids }
        }
        build(&self.root, &mut by_path, &mut children_map)
    }
}

/// 分析入口: 统一扫描 (双口径 collect_alloc=true) + 聚合
pub fn analyze(
    root: &str,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(String),
) -> Result<Analysis, String> {
    let opts = Options {
        collect_alloc: true, // 双口径
        ..Options::default()
    };
    let b = std::cell::RefCell::new(Builder::new(root));
    let stats = scan::scan(
        root,
        &opts,
        cancel,
        progress,
        &mut |e| {
            b.borrow_mut().on_file(&e);
            true
        },
        &mut |p, ok| b.borrow_mut().on_dir(p, ok),
    )?;
    let b = b.into_inner();
    let node = b.finish();
    Ok(Analysis {
        root: node,
        stats,
    })
}

/// 摘要行 (页面/导出共用): 口径 + 三个计数
pub fn summary_line(a: &Analysis) -> String {
    let s = &a.stats;
    format!(
        "累计 {} · 文件 {} · 云端 {} 个 ({} B) · 无法读取 {} · 无权限 {} · reparse 跳过 {}{}",
        crate::util::human_size(a.root_total()),
        s.files,
        s.cloud,
        s.bytes_cloud,
        s.denied_share,
        s.denied_acl,
        s.reparse,
        if s.cancelled { " · [已取消, 部分结果]" } else { "" }
    )
}

/// 展平 (导出用): (深度, 节点) 前序
pub fn flatten<'a>(node: &'a Node, depth: usize, out: &mut Vec<(usize, &'a DirAgg)>) {
    out.push((depth, &node.agg));
    for c in &node.children {
        flatten(c, depth + 1, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::scan::FileEntry;

    fn entry(path: &str, parent: &str, size: u64, cloud: bool) -> FileEntry {
        let name = path.rsplit('\\').next().unwrap_or(path).to_string();
        FileEntry {
            path: path.to_string(),
            full: format!(r"\\?\{path}"),
            name,
            parent: parent.to_string(),
            size_logical: size,
            size_alloc: None,
            attrs: 0,
            is_cloud: cloud,
        }
    }

    #[test]
    fn parent_and_name_derivation() {
        assert_eq!(parent_of(r"C:\a\b"), Some(r"C:\a".to_string()));
        assert_eq!(parent_of(r"C:\a"), Some("C:".to_string()));
        assert_eq!(parent_of("C:"), None);
        assert_eq!(parent_of(r"\srv\share"), Some(r"\srv".to_string())); // 挂到根下兜底
        assert_eq!(name_of(r"C:\a\docs"), "docs");
        assert_eq!(name_of("C:"), "C:");
    }

    #[test]
    fn aggregation_own_and_total() {
        //  C: (root)
        //   ├ a\  file1=100, file2=50
        //   │  └ deep\ file3=30
        //   └ b\  file4=20 (cloud)
        let mut b = Builder::new(r"C:\");
        b.on_dir(r"C:", true);
        b.on_dir(r"C:\a", true);
        b.on_dir(r"C:\a\deep", true);
        b.on_dir(r"C:\b", true);
        b.on_file(&entry(r"C:\a\file1", r"C:\a", 100, false));
        b.on_file(&entry(r"C:\a\file2", r"C:\a", 50, false));
        b.on_file(&entry(r"C:\a\deep\file3", r"C:\a\deep", 30, false));
        b.on_file(&entry(r"C:\b\file4", r"C:\b", 20, true));
        let root = b.finish();

        assert_eq!(root.agg.total, 200);
        assert_eq!(root.agg.own, 0);
        assert_eq!(root.agg.files, 0);
        assert_eq!(root.children.len(), 2);
        // 降序: a(180) > b(20)
        let a = &root.children[0];
        assert_eq!(a.agg.path, r"C:\a");
        assert_eq!(a.agg.own, 150);
        assert_eq!(a.agg.total, 180);
        assert_eq!(a.children[0].agg.total, 30);
        let bd = &root.children[1];
        assert_eq!(bd.agg.path, r"C:\b");
        assert_eq!(bd.agg.cloud, 1);
        assert_eq!(bd.agg.cloud_bytes, 20);
        assert_eq!(bd.agg.total, 20);
    }

    #[test]
    fn unreadable_dir_flagged() {
        let mut b = Builder::new(r"D:\");
        b.on_dir(r"D:", true);
        b.on_dir(r"D:\secret", false);
        b.on_file(&entry(r"D:\ok.txt", r"D:", 10, false));
        let root = b.finish();
        assert_eq!(root.children.len(), 1);
        assert!(root.children[0].agg.unreadable);
        assert_eq!(root.children[0].agg.total, 0);
        assert_eq!(root.agg.total, 10);
    }

    #[test]
    fn depth_and_orphan_parent() {
        let mut b = Builder::new("X:");
        b.on_dir("X:", true);
        b.on_dir(r"X:\ghost", true);
        b.on_dir(r"X:\ghost\sub", true);
        b.on_file(&entry(r"X:\ghost\sub\f.txt", r"X:\ghost\sub", 5, false));
    }

    #[test]
    fn flatten_preorder() {
        let mut b = Builder::new(r"C:\");
        b.on_dir(r"C:", true);
        b.on_dir(r"C:\a", true);
        b.on_file(&entry(r"C:\a\f", r"C:\a", 7, false));
        let root = b.finish();
        let mut v = Vec::new();
        flatten(&root, 0, &mut v);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].0, 0);
        assert_eq!(v[0].1.path, r"C:");
        assert_eq!(v[1].0, 1);
        assert_eq!(v[1].1.total, 7);
    }

    #[test]
    fn summary_contains_counts() {
        let mut b = Builder::new(r"C:\");
        b.on_dir(r"C:", true);
        let mut root = b.finish();
        root.agg.total = 1024;
        let a = Analysis {
            root,
            stats: Stats::default(),
        };
        let s = summary_line(&a);
        assert!(s.contains("云端 0 个"));
        assert!(s.contains("无法读取 0"));
        assert!(s.contains("无权限 0"));
    }
}
