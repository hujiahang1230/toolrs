//! log — 运行日志 (2.3): %TEMP%\toolrs\log.txt, 1MB 轮转, 不记录敏感内容
//!
//! 隐私红线 (§1.9): 不记录剪贴板内容 / 密码 / hosts 内容;
//! 路径中的用户名脱敏为 `C:\Users\*\...`。报错弹窗 (ctl::error) 同步写日志,
//! panic 钩子也写日志 (main.rs)。

use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::OnceLock;

const MAX_BYTES: u64 = 1_000_000; // 1MB 轮转

/// 当前页面上下文 (show_page 时由 gui 设置; 错误日志自动带页名)
fn context() -> &'static Mutex<String> {
    static CTX: OnceLock<Mutex<String>> = OnceLock::new();
    CTX.get_or_init(|| Mutex::new(String::new()))
}

pub fn set_context(page: &str) {
    if let Ok(mut g) = context().lock() {
        g.clear();
        g.push_str(page);
    }
}

pub fn log_path() -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push("toolrs");
    p.push("log.txt");
    p
}

/// 路径用户名脱敏 (纯函数, 单测覆盖): `C:\Users\alice\...` → `C:\Users\*\...`
pub fn sanitize(msg: &str) -> String {
    let mut out = String::with_capacity(msg.len());
    let bytes = msg.as_bytes();
    let mut i = 0usize;
    // 匹配 "Users\" 或 "users/" 后的一段 (非分隔符) → 替换为 *
    while i < bytes.len() {
        let rest = &msg[i..];
        let lower_hit = rest
            .get(..5)
            .map(|s| s.eq_ignore_ascii_case("users"))
            .unwrap_or(false)
            && rest
                .as_bytes()
                .get(5)
                .map(|&c| c == b'\\' || c == b'/')
                .unwrap_or(false);
        if lower_hit {
            out.push_str(&rest[..6]); // "Users\" 原样保留
            let mut j = i + 6;
            while j < bytes.len() && bytes[j] != b'\\' && bytes[j] != b'/' {
                j += 1;
            }
            out.push('*');
            i = j;
        } else {
            // 按字符边界推进
            let ch_len = rest.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            out.push_str(&rest[..ch_len]);
            i += ch_len;
        }
    }
    out
}

/// 是否需要轮转 (纯函数): 超过 1MB
pub fn should_rotate(len: u64) -> bool {
    len >= MAX_BYTES
}

fn now_stamp() -> String {
    // 本地时间戳 (无第三方依赖): 用 SystemTime + 手工日期换算过于繁琐,
    // 采用 UTC 简化格式 YYYY-MM-DD HH:MM:SS UTC
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let days = d / 86_400;
    let secs = d % 86_400;
    let (y, m, dd) = civil_from_days(days as i64);
    format!(
        "{y:04}-{m:02}-{dd:02} {:02}:{:02}:{:02}Z",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

/// days since epoch → (y, m, d) — Howard Hinnant 的 civil_from_days 算法
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn rotate_if_needed(path: &std::path::Path) {
    if let Ok(meta) = std::fs::metadata(path) {
        if should_rotate(meta.len()) {
            let mut old = path.to_path_buf();
            old.set_extension("old.txt");
            let _ = std::fs::remove_file(&old);
            let _ = std::fs::rename(path, &old);
        }
    }
}

/// 写一行日志: `时间 [级别] [页面] 消息` (内容先脱敏)
pub fn write_line(level: &str, msg: &str) {
    let path = log_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    rotate_if_needed(&path);
    let ctx = context().lock().map(|g| g.clone()).unwrap_or_default();
    let ctx = if ctx.is_empty() { "-".to_string() } else { ctx };
    let line = format!("{} [{level}] [{}] {}\n", now_stamp(), ctx, sanitize(msg));
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = f.write_all(line.as_bytes());
    }
}

/// 错误日志 (报错弹窗处调用, 与 MessageBox 同步)
pub fn error(msg: &str) {
    write_line("ERROR", msg);
}

/// 信息日志 (关键操作留痕, 不含敏感数据)
pub fn info(msg: &str) {
    write_line("INFO", msg);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_windows_user() {
        assert_eq!(
            sanitize(r"打开 C:\Users\alice\AppData\Roaming\x 失败"),
            r"打开 C:\Users\*\AppData\Roaming\x 失败"
        );
    }

    #[test]
    fn sanitize_multiple_and_plain() {
        assert_eq!(
            sanitize(r"C:\Users\bob\a.log 与 C:\Users\carol\b.log"),
            r"C:\Users\*\a.log 与 C:\Users\*\b.log"
        );
        // 无用户名路径原样保留
        assert_eq!(sanitize(r"D:\tools\run.exe"), r"D:\tools\run.exe");
    }

    #[test]
    fn sanitize_no_partial_hit() {
        // "Users" 后必须紧跟分隔符才算命中
        assert_eq!(sanitize("UsersX\\abc"), "UsersX\\abc");
        assert_eq!(sanitize("users/zhang"), "users/*");
    }

    #[test]
    fn rotate_threshold() {
        assert!(!should_rotate(999_999));
        assert!(should_rotate(1_000_000));
        assert!(should_rotate(2_000_000));
    }

    #[test]
    fn civil_date_known_values() {
        // 2026-12-23 ≈ epoch days 20778
        let (y, m, d) = civil_from_days(20_810); // 2026-12-23
        assert_eq!((y, m, d), (2026, 12, 23));
        let (y, m, d) = civil_from_days(0);
        assert_eq!((y, m, d), (1970, 1, 1));
    }
}
