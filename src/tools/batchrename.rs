//! batchrename — 批量重命名 (v0.3 4.7)
//!
//! 变换管线 (顺序固定, 预览与执行共用同一纯函数):
//! 主名替换 → 主名大小写 → 序号插入 → 前缀/后缀; 扩展名保留原样
//! (含多点文件名只认最后一个点; 点开头文件如 .gitignore 无扩展名)。
//!
//! 冲突检测: 目标已存在 (不在批内移动源中) / 多项映射同一目标 /
//! 仅大小写变化 / 与批内另一源互换或链式 (两阶段临时名执行, 可行)。
//!
//! 执行: 两阶段 MoveFileExW (源 → 临时名 → 最终名) 同目录进行,
//! 天然处理互换/链式/仅大小写; 任一失败回滚该项临时名, 其余继续,
//! 失败逐项报告。成功批次入撤销栈: 按逆序反向重命名恢复。

use std::collections::{HashMap, HashSet};

// =====================================================================
// 规则与变换 (纯逻辑)
// =====================================================================

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum CaseMode {
    #[default]
    Keep,
    Lower,
    Upper,
}

impl CaseMode {
    pub fn from_index(i: usize) -> Self {
        match i {
            1 => CaseMode::Lower,
            2 => CaseMode::Upper,
            _ => CaseMode::Keep,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SeqPos {
    /// 序号置于主名尾部 (扩展名前)
    #[default]
    Tail,
    /// 序号置于主名头部 (前缀之后)
    Head,
}

#[derive(Clone, Debug, Default)]
pub struct Rules {
    pub prefix: String,
    pub suffix: String,
    pub replace_from: String,
    pub replace_to: String,
    pub case_mode: CaseMode,
    pub use_seq: bool,
    pub seq_start: u32,
    pub seq_width: usize, // 0 = 不补零
    pub seq_pos: SeqPos,
}

/// 拆主名/扩展名: 最后一个点之后为扩展 (含点); 点在首位 (隐藏文件) 不算扩展
pub fn split_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(0) | None => (name, ""),
        Some(i) => (&name[..i], &name[i..]),
    }
}

/// 路径最后一段 (兼容 \ 与 /)
pub fn base_name(path: &str) -> String {
    match path.rfind(['\\', '/']) {
        // 末尾分隔符 (如 C:\dir\) 取倒数第二段
        Some(i) if i + 1 >= path.len() => path[..i]
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(path)
            .to_string(),
        Some(i) => path[i + 1..].to_string(),
        None => path.to_string(),
    }
}

/// 目录前缀 (含末尾分隔符, 可为空)
fn dir_prefix(path: &str) -> String {
    match path.rfind(['\\', '/']) {
        Some(i) => path[..=i].to_string(),
        None => String::new(),
    }
}

/// 不区分大小写比较 (完整 Unicode 小写折叠)
fn eq_ci(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// 变换单个文件名: seq 为该文件序号 (调用方决定起始/步进)
pub fn transform_name(old: &str, seq: u32, rules: &Rules) -> String {
    let (stem, ext) = split_ext(old);
    let mut s = stem.to_string();
    if !rules.replace_from.is_empty() {
        s = s.replace(&rules.replace_from, &rules.replace_to);
    }
    s = match rules.case_mode {
        CaseMode::Keep => s,
        CaseMode::Lower => s.to_lowercase(),
        CaseMode::Upper => s.to_uppercase(),
    };
    if rules.use_seq {
        let num = format!("{:0width$}", seq, width = rules.seq_width.min(10));
        s = match rules.seq_pos {
            SeqPos::Tail => format!("{s}{num}"),
            SeqPos::Head => format!("{num}{s}"),
        };
    }
    format!("{}{}{}{}", rules.prefix, s, rules.suffix, ext)
}

const RESERVED: [&str; 14] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1",
];

/// 校验新文件名合法性 (Windows 规则子集): 空 / . / .. / 非法字符 /
/// 控制字符 / 首尾空格点 / 保留设备名 (含带扩展名形式如 CON.txt)
pub fn validate_new_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("新名为空".into());
    }
    if name == "." || name == ".." {
        return Err("新名不能为 . 或 ..".into());
    }
    if name.starts_with(' ') || name.ends_with(' ') || name.ends_with('.') {
        return Err("新名不能以空格开头或以空格/点结尾".into());
    }
    for c in name.chars() {
        if (c as u32) < 0x20 || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            return Err(format!("新名含非法字符 '{c}'"));
        }
    }
    let base = split_ext(name).0;
    let base_upper = base.to_uppercase();
    // LPT2..9 与 COM1..9: 前缀匹配数字收尾
    let reserved =
        RESERVED.contains(&base_upper.as_str()) || (2..=9).any(|n| base_upper == format!("LPT{n}"));
    if reserved {
        return Err("与 Windows 保留设备名冲突".into());
    }
    Ok(())
}

// =====================================================================
// 计划与冲突分类 (纯逻辑, exists 由调用方注入便于测试)
// =====================================================================

#[derive(Clone, Debug, PartialEq)]
pub enum PlanStatus {
    /// 就绪
    Ready,
    /// 新名与旧名完全相同 (跳过)
    Unchanged,
    /// 仅大小写不同 (Windows 可改, 执行经临时名)
    CaseOnly,
    /// 目标已存在且不在批内移动源中 (跳过)
    Exists,
    /// 与批内另一项映射到同一目标 (跳过)
    Duplicate,
    /// 目标是批内另一移动源的当前名 (互换/链式; 两阶段执行可行)
    InBatch,
    /// 新名不合法 (跳过)
    Invalid(String),
}

impl PlanStatus {
    pub fn is_executable(&self) -> bool {
        matches!(
            self,
            PlanStatus::Ready | PlanStatus::CaseOnly | PlanStatus::InBatch
        )
    }
}

pub fn status_text(s: &PlanStatus) -> String {
    match s {
        PlanStatus::Ready => "就绪".into(),
        PlanStatus::Unchanged => "不变 (跳过)".into(),
        PlanStatus::CaseOnly => "仅大小写变化".into(),
        PlanStatus::Exists => "✕ 目标已存在".into(),
        PlanStatus::Duplicate => "✕ 目标重复".into(),
        PlanStatus::InBatch => "批内互换/链式 (两阶段执行)".into(),
        PlanStatus::Invalid(r) => format!("✕ 无效: {r}"),
    }
}

#[derive(Clone, Debug)]
pub struct PlanItem {
    pub src: String, // 完整源路径 (原样保留分隔符风格)
    pub old_name: String,
    pub new_name: String,
    pub target: String, // 同目录完整目标路径
    pub status: PlanStatus,
}

/// 构建重命名计划: `exists` 判定完整目标路径是否已存在于磁盘
pub fn build_plan(paths: &[String], rules: &Rules, exists: &dyn Fn(&str) -> bool) -> Vec<PlanItem> {
    let mut items: Vec<PlanItem> = Vec::with_capacity(paths.len());
    for (i, src) in paths.iter().enumerate() {
        let old_name = base_name(src);
        let seq = rules.seq_start.wrapping_add(i as u32);
        let new_name = transform_name(&old_name, seq, rules);
        let target = format!("{}{}", dir_prefix(src), new_name);
        let status = match validate_new_name(&new_name) {
            Err(r) => PlanStatus::Invalid(r),
            Ok(()) => {
                if new_name == old_name {
                    PlanStatus::Unchanged
                } else if eq_ci(&new_name, &old_name) {
                    PlanStatus::CaseOnly
                } else {
                    PlanStatus::Ready // Exists/Duplicate/InBatch 第二遍定
                }
            }
        };
        items.push(PlanItem {
            src: src.clone(),
            old_name,
            new_name,
            target,
            status,
        });
    }

    // 批内移动源 (仅 Ready/CaseOnly): 目标落在其中视为互换/链式
    let moving: HashSet<String> = items
        .iter()
        .filter(|it| matches!(it.status, PlanStatus::Ready | PlanStatus::CaseOnly))
        .map(|it| it.src.to_lowercase())
        .collect();

    // 重复目标计数 (仅就绪类之间; 不变名不参与争抢——它由 Exists 路径处理)
    let mut counts: HashMap<String, usize> = HashMap::new();
    for it in &items {
        if it.status.is_executable() {
            *counts.entry(it.target.to_lowercase()).or_insert(0) += 1;
        }
    }

    for it in &mut items {
        if !it.status.is_executable() || it.status == PlanStatus::CaseOnly {
            continue;
        }
        let key = it.target.to_lowercase();
        if counts.get(&key).copied().unwrap_or(0) > 1 {
            it.status = PlanStatus::Duplicate;
        } else if exists(&it.target) {
            if moving.contains(&key) {
                it.status = PlanStatus::InBatch;
            } else {
                it.status = PlanStatus::Exists;
            }
        }
    }
    items
}

// =====================================================================
// 执行层 (两阶段临时名; 撤销)
//
// 返回值: (成功移动 [(源, 目标)], 失败 [(源, 错误文本)])
// =====================================================================

/// 一次执行批次的撤销记录 ((源, 目标) 对, 执行序)
#[derive(Clone, Debug, Default)]
pub struct UndoEntry {
    pub pairs: Vec<(String, String)>,
}

/// 执行计划中可执行项; 不可执行项 (冲突/不变) 直接跳过不报告
pub fn execute(items: &[PlanItem]) -> (Vec<(String, String)>, Vec<(String, String)>) {
    let pairs: Vec<(String, String)> = items
        .iter()
        .filter(|it| it.status.is_executable())
        .map(|it| (it.src.clone(), it.target.clone()))
        .collect();
    move_pairs(&pairs)
}

/// 撤销一批: 逆序反向重命名; 返回 (已恢复 [(现名, 原名)], 失败 [(现名, 错误)])
pub fn undo(entry: &UndoEntry) -> (Vec<(String, String)>, Vec<(String, String)>) {
    let pairs: Vec<(String, String)> = entry
        .pairs
        .iter()
        .rev()
        .map(|(src, dst)| (dst.clone(), src.clone()))
        .collect();
    move_pairs(&pairs)
}

#[cfg(windows)]
fn move_pairs(pairs: &[(String, String)]) -> (Vec<(String, String)>, Vec<(String, String)>) {
    use crate::platform::windows::ffi;
    use crate::util::{last_error, wide};
    let mut failures: Vec<(String, String)> = Vec::new();
    let mut staged: Vec<(String, String, String)> = Vec::new(); // (src, dst, tmp)

    // 第一阶段: 全部源移到临时名 (同目录, 必不存在)
    for (i, (src, dst)) in pairs.iter().enumerate() {
        let dir = dir_prefix(src);
        let mut tmp = String::new();
        for k in 0..100u32 {
            let cand = format!("{dir}.toolrs-tmp-{i}-{k}");
            if std::path::Path::new(&crate::tools::scan::api_path(&cand))
                .symlink_metadata()
                .is_err()
                && !pairs.iter().any(|(s, _)| eq_ci(s, &cand))
            {
                tmp = cand;
                break;
            }
        }
        if tmp.is_empty() {
            failures.push((src.clone(), "找不到空闲临时名".into()));
            continue;
        }
        let (w_old, w_tmp) = (
            wide(&crate::tools::scan::api_path(src)),
            wide(&crate::tools::scan::api_path(&tmp)),
        );
        let ok =
            unsafe { ffi::MoveFileExW(w_old.as_ptr(), w_tmp.as_ptr(), ffi::MOVEFILE_COPY_ALLOWED) };
        if ok != 0 {
            staged.push((src.clone(), dst.clone(), tmp));
        } else {
            failures.push((src.clone(), last_error()));
        }
    }

    // 第二阶段: 临时名 → 最终名; 失败则回滚回源路径
    let mut done: Vec<(String, String)> = Vec::new();
    for (src, dst, tmp) in staged {
        let (w_tmp, w_dst) = (
            wide(&crate::tools::scan::api_path(&tmp)),
            wide(&crate::tools::scan::api_path(&dst)),
        );
        let ok =
            unsafe { ffi::MoveFileExW(w_tmp.as_ptr(), w_dst.as_ptr(), ffi::MOVEFILE_COPY_ALLOWED) };
        if ok != 0 {
            done.push((src, dst));
        } else {
            let err = last_error();
            let (w_src2, w_tmp2) = (
                wide(&crate::tools::scan::api_path(&src)),
                wide(&crate::tools::scan::api_path(&tmp)),
            );
            let back = unsafe {
                ffi::MoveFileExW(w_tmp2.as_ptr(), w_src2.as_ptr(), ffi::MOVEFILE_COPY_ALLOWED)
            };
            if back == 0 {
                failures.push((
                    src.clone(),
                    format!("{err}; 回滚失败, 文件滞留临时名 {tmp}"),
                ));
            } else {
                failures.push((src, format!("{err} (已回滚)")));
            }
        }
    }
    (done, failures)
}

#[cfg(not(windows))]
fn move_pairs(pairs: &[(String, String)]) -> (Vec<(String, String)>, Vec<(String, String)>) {
    (
        Vec::new(),
        pairs
            .iter()
            .map(|(s, _)| (s.clone(), "批量重命名仅支持 Windows".to_string()))
            .collect(),
    )
}

// =====================================================================
// 测试 (纯逻辑)
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Rules {
        Rules::default()
    }

    #[test]
    fn transform_pipeline() {
        let mut r = rules();
        r.prefix = "X-".into();
        r.suffix = "-s".into();
        r.replace_from = "old".into();
        r.replace_to = "new".into();
        r.case_mode = CaseMode::Upper;
        r.use_seq = true;
        r.seq_start = 7;
        r.seq_width = 3;
        // old file.txt → 替换为 "new file" → 大写 NEW FILE + 序号 007 + 前后缀 + .txt
        assert_eq!(transform_name("old file.txt", 7, &r), "X-NEW FILE007-s.txt");
        // 替换仅主名: 扩展名 .old 不动
        r.case_mode = CaseMode::Keep;
        assert_eq!(transform_name("old.old", 7, &r), "X-new007-s.old");
    }

    #[test]
    fn seq_head_and_width0() {
        let mut r = rules();
        r.use_seq = true;
        r.seq_start = 1;
        r.seq_width = 0;
        r.seq_pos = SeqPos::Head;
        assert_eq!(transform_name("a.txt", 12, &r), "12a.txt");
        r.seq_pos = SeqPos::Tail;
        r.seq_width = 4;
        assert_eq!(transform_name("a.txt", 12, &r), "a0012.txt");
    }

    #[test]
    fn split_ext_cases() {
        assert_eq!(split_ext("a.tar.gz"), ("a.tar", ".gz"));
        assert_eq!(split_ext(".gitignore"), (".gitignore", ""));
        assert_eq!(split_ext("noext"), ("noext", ""));
        assert_eq!(split_ext("a."), ("a", "."));
    }

    #[test]
    fn validate_cases() {
        assert!(validate_new_name("ok.txt").is_ok());
        assert!(validate_new_name("").is_err());
        assert!(validate_new_name("..").is_err());
        assert!(validate_new_name("a<b.txt").is_err());
        assert!(validate_new_name("a:b.txt").is_err());
        assert!(validate_new_name("trailing.").is_err());
        assert!(validate_new_name("trailing ").is_err());
        assert!(validate_new_name("CON").is_err());
        assert!(validate_new_name("con.txt").is_err());
        assert!(validate_new_name("COM3.log").is_err());
        assert!(validate_new_name("LPT9").is_err());
        assert!(validate_new_name("console.txt").is_ok()); // 非保留同前缀
        assert!(validate_new_name("COM10").is_ok());
    }

    #[test]
    fn plan_classification() {
        let mut r = rules();
        r.replace_from = "a".into();
        r.replace_to = "b".into();
        let paths = vec![
            r"C:\d\a1.txt".to_string(), // → b1
            r"C:\d\a1.log".to_string(), // → b1.log
            r"C:\d\xx.txt".to_string(), // 无 a → 不变
            r"C:\d\a2.txt".to_string(), // 目标存在(外部)
        ];
        let existing = HashSet::from([r"C:\d\b2.txt".to_string()]);
        let plan = build_plan(&paths, &r, &|p| existing.contains(p));
        assert_eq!(plan[0].status, PlanStatus::Ready);
        assert_eq!(plan[2].status, PlanStatus::Unchanged);
        assert_eq!(plan[3].status, PlanStatus::Exists);
    }

    #[test]
    fn plan_case_only_and_duplicate() {
        let mut r = rules();
        r.case_mode = CaseMode::Upper;
        let paths = vec![r"C:\d\abc.txt".to_string()];
        let plan = build_plan(&paths, &r, &|_| false);
        assert_eq!(plan[0].status, PlanStatus::CaseOnly);
        assert_eq!(plan[0].new_name, "ABC.txt"); // 大小写只作用主名, 扩展名保留

        // 两个不同源映射到同一目标 → 都 Duplicate
        let mut r2 = rules();
        r2.replace_from = ".txt".into(); // 主名替换不含扩展, 用前缀制造重复:
        r2.replace_from = String::new();
        r2.prefix = "P-".into();
        let paths2 = vec![r"C:\d\P-a.txt".to_string(), r"C:\d\a.txt".to_string()];
        // 第二个: P-a.txt 与第一个源同名但不变? 第一个 → P-P-a.txt; 第二个 → P-a.txt == 第一个源当前名且它在移动 → InBatch
        let plan2 = build_plan(&paths2, &r2, &|p| p == r"C:\d\P-a.txt");
        assert_eq!(plan2[0].status, PlanStatus::Ready);
        assert_eq!(plan2[1].status, PlanStatus::InBatch);
    }

    #[test]
    fn plan_duplicate_targets() {
        // 替换使 b1/a1 都指向同一新名 → Duplicate
        let mut r = rules();
        r.replace_from = "a".into();
        r.replace_to = String::new();
        let paths = vec![r"C:\d\a1.txt".to_string(), r"C:\d\1.txt".to_string()];
        // a1 → 1.txt; 1.txt 不变 — 不变者不参与, 直接 Exists? 目标存在且不变源不在移动集
        let plan = build_plan(&paths, &r, &|p| p == r"C:\d\1.txt");
        assert_eq!(plan[0].status, PlanStatus::Exists);
        assert_eq!(plan[1].status, PlanStatus::Unchanged);

        // 两项都移动且互撞 → Duplicate
        let mut r2 = rules();
        r2.prefix = "N".into();
        r2.case_mode = CaseMode::Lower;
        let paths2 = vec![r"C:\d\A.txt".to_string(), r"C:\d\a.txt".to_string()];
        let plan2 = build_plan(&paths2, &r2, &|_| false);
        assert_eq!(plan2[0].new_name, "Na.txt");
        assert_eq!(plan2[1].new_name, "Na.txt");
        assert_eq!(plan2[0].status, PlanStatus::Duplicate);
        assert_eq!(plan2[1].status, PlanStatus::Duplicate);
    }

    #[test]
    fn undo_reverses_pairs() {
        let e = UndoEntry {
            pairs: vec![
                ("C:\\a".into(), "C:\\b".into()),
                ("C:\\b".into(), "C:\\c".into()),
            ],
        };
        // 非 Windows 全部失败, 但顺序构造可验 (pairs 逆序交换)
        let (_, fails) = undo(&e);
        #[cfg(not(windows))]
        {
            assert_eq!(fails.len(), 2);
            assert_eq!(fails[0].0, "C:\\c"); // 先撤销最后一项: 现名 C:\c
        }
        #[cfg(windows)]
        {
            let _ = fails;
        }
    }
}
