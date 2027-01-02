//! cliphist — 剪贴板历史 (3.9)
//!
//! 隐私红线 (§1.9):
//! - **只存内存**: `VecDeque` 上限 50 条 × 4KB, 进程退出即消失, 绝不写盘/写日志内容。
//! - **仅文本** (CF_UNICODETEXT), 跳过图片/文件列表等一切其他格式。
//! - **排除格式检测** (顺序固定): `ExcludeClipboardContentFromMonitorProcessing`
//!   (存在即排除) → `Clipboard Viewer Ignore` (存在即排除) →
//!   `CanIncludeInClipboardHistory` (DWORD==0 或读不出 → 排除)。
//!   日志只记"触发的格式名", 绝不记内容。
//! - **防自身写入循环**: 自己 SetClipboardData 成功后 `mark_own_write()`,
//!   WM_CLIPBOARDUPDATE 到达时先消耗该标记；失败不留下标记。
//! - 隐私清理 (清空剪贴板) 时历史同清 (`clear_and_empty`)。

use crate::platform::windows::ffi;
use crate::util::wide;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

pub const MAX_ITEMS: usize = 50;
pub const MAX_ITEM_BYTES: usize = 4096; // 4KB (UTF-8 字节; 超长截断存省略号)

fn store() -> &'static Mutex<VecDeque<String>> {
    static S: OnceLock<Mutex<VecDeque<String>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(VecDeque::new()))
}

/// 自己写入剪贴板的计数 (UI 线程写入 +1, 更新事件到达 -1)
fn own_writes() -> &'static AtomicUsize {
    static O: AtomicUsize = AtomicUsize::new(0);
    &O
}

/// 自己已成功写入剪贴板: 计数 +1 (clipboard::set_text 调用)
pub fn mark_own_write() {
    own_writes().fetch_add(1, Ordering::SeqCst);
}

/// 排除格式 id (首次用时注册; 注册失败=0 表示该检测不可用)
fn fmt_ids() -> &'static [u32; 3] {
    static IDS: OnceLock<[u32; 3]> = OnceLock::new();
    IDS.get_or_init(|| unsafe {
        [
            ffi::RegisterClipboardFormatW(
                wide("ExcludeClipboardContentFromMonitorProcessing").as_ptr(),
            ),
            ffi::RegisterClipboardFormatW(wide("Clipboard Viewer Ignore").as_ptr()),
            ffi::RegisterClipboardFormatW(wide("CanIncludeInClipboardHistory").as_ptr()),
        ]
    })
}

/// 排除判定 (纯函数, 单测; capture 实际调用): 固定顺序
/// - `ex` Exclude 格式存在 → 排除
/// - `vi` ViewerIgnore 存在 → 排除
/// - `ci` CanInclude 状态: None=不存在, Some(None)=存在但读不出 → 排除,
///   Some(Some(v)): v==0 → 排除, v==1 → 放行
pub fn excluded_by(ex: bool, vi: bool, ci: Option<Option<u32>>) -> Option<&'static str> {
    if ex {
        return Some("ExcludeClipboardContentFromMonitorProcessing");
    }
    if vi {
        return Some("Clipboard Viewer Ignore");
    }
    match ci {
        Some(None) => Some("CanIncludeInClipboardHistory(无法解析)"),
        Some(Some(0)) => Some("CanIncludeInClipboardHistory=0"),
        _ => None,
    }
}

/// 在已知内存长度内解码 UTF-16 前缀。最多读取 max_units+1 个代码单元，
/// 用于判断是否需要省略号，绝不越过调用方提供的 GlobalSize 边界。
fn decode_utf16_prefix(units: &[u16], max_units: usize) -> (String, bool) {
    let content_end = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    let truncated =
        content_end > max_units || (content_end == units.len() && units.len() > max_units);
    let keep = content_end.min(max_units);
    (String::from_utf16_lossy(&units[..keep]), truncated)
}

/// 读取剪贴板文本 (仅 CF_UNICODETEXT; 返回前做排除检测)
/// 返回: Ok(None) = 应跳过 (排除格式/无文本/自身写入), Ok(Some(text)) = 应记录
pub fn capture() -> Result<Option<String>, String> {
    // 1) 自身写入 → 消耗标记, 跳过
    let own = own_writes();
    let prev = own.load(Ordering::SeqCst);
    if prev > 0 {
        own.fetch_sub(1, Ordering::SeqCst);
        return Ok(None);
    }
    unsafe {
        if ffi::OpenClipboard(0) == 0 {
            return Err("OpenClipboard 失败".into());
        }
        // 2) 排除格式检测 (顺序: Exclude → ViewerIgnore → CanInclude)
        let [f_ex, f_vi, f_ci] = *fmt_ids();
        let (mut ex, mut vi, mut ci_seen) = (false, false, false);
        let mut fmt = 0u32;
        loop {
            fmt = ffi::EnumClipboardFormats(fmt);
            if fmt == 0 {
                break;
            }
            if f_ex != 0 && fmt == f_ex {
                ex = true;
            } else if f_vi != 0 && fmt == f_vi {
                vi = true;
            } else if f_ci != 0 && fmt == f_ci {
                ci_seen = true;
            }
        }
        let ci = if !ci_seen {
            None
        } else {
            // 读 CanInclude 的 DWORD: 读不出 → Some(None) (视为排除)
            let h = if f_ci != 0 {
                ffi::GetClipboardData(f_ci)
            } else {
                0
            };
            let size = if h != 0 { ffi::GlobalSize(h) } else { 0 };
            let p = if h != 0 && size >= 4 {
                ffi::GlobalLock(h)
            } else {
                std::ptr::null_mut()
            };
            let v = if p.is_null() {
                None
            } else {
                let v = Some(std::ptr::read_unaligned(p as *const u32));
                ffi::GlobalUnlock(h);
                v
            };
            Some(v)
        };
        if let Some(name) = excluded_by(ex, vi, ci) {
            // 只记格式名, 绝不记内容
            crate::tools::log::write_line("INFO", &format!("剪贴板条目按排除格式跳过: {name}"));
            ffi::CloseClipboard();
            return Ok(None);
        }
        // 3) 读文本：GlobalSize 是唯一可信边界，先于任何解引用。
        let h = ffi::GetClipboardData(ffi::CF_UNICODETEXT);
        if h == 0 {
            ffi::CloseClipboard();
            return Ok(None); // 非文本: 跳过 (不记日志, 避免刷屏)
        }
        let size = ffi::GlobalSize(h);
        if size < 2 {
            ffi::CloseClipboard();
            return Err("剪贴板 Unicode 文本内存长度无效".into());
        }
        let p = ffi::GlobalLock(h);
        if p.is_null() {
            ffi::CloseClipboard();
            return Ok(None);
        }
        let available_units = size / 2;
        let inspect_units = available_units.min(MAX_ITEM_BYTES / 2 + 1);
        let units = std::slice::from_raw_parts(p as *const u16, inspect_units);
        let (mut text, truncated) = decode_utf16_prefix(units, MAX_ITEM_BYTES / 2);
        if truncated {
            text.push('…'); // 超长截断标记 (只存内存)
        }
        ffi::GlobalUnlock(h);
        ffi::CloseClipboard();
        if text.trim().is_empty() {
            return Ok(None);
        }
        Ok(Some(text))
    }
}

/// 记录一条 (去重: 相同文本提到最新; 上限 50)
pub fn push(text: String) {
    if let Ok(mut g) = store().lock() {
        g.retain(|x| *x != text);
        g.push_front(text);
        while g.len() > MAX_ITEMS {
            g.pop_back();
        }
    }
}

/// WM_CLIPBOARDUPDATE 入口 (UI 线程)
pub fn on_update() {
    match capture() {
        Ok(Some(text)) => push(text),
        Ok(None) => {}
        Err(e) => crate::tools::log::write_line("INFO", &format!("剪贴板读取失败: {e}")),
    }
}

/// 历史快照 (UI 展示用)
pub fn items() -> Vec<String> {
    store()
        .lock()
        .map(|g| g.iter().cloned().collect())
        .unwrap_or_default()
}

pub fn clear() {
    if let Ok(mut g) = store().lock() {
        g.clear();
    }
}

/// 隐私清理联动: 清历史 + 清空系统剪贴板。
/// 历史先清空是合理的降级行为，但任何系统剪贴板错误都必须返给调用方，
/// 不能再记录“已清空”导致用户误以为敏感内容已删除。
pub fn clear_and_empty() -> Result<(), String> {
    clear();
    unsafe {
        if ffi::OpenClipboard(0) == 0 {
            return Err(format!(
                "剪贴板被其他程序占用 (历史已清): {}",
                crate::util::last_error()
            ));
        }
        let ok = ffi::EmptyClipboard() != 0;
        let error = if ok {
            String::new()
        } else {
            crate::util::last_error()
        };
        ffi::CloseClipboard();
        if ok {
            crate::tools::log::info("隐私清理: 剪贴板历史与剪贴板已清空");
            Ok(())
        } else {
            Err(format!("清空剪贴板失败 (历史已清): {error}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exclude_order_fixed() {
        // Exclude 优先于一切
        assert_eq!(
            excluded_by(true, true, Some(Some(1))),
            Some("ExcludeClipboardContentFromMonitorProcessing")
        );
        // ViewerIgnore 次之
        assert_eq!(
            excluded_by(false, true, Some(Some(0))),
            Some("Clipboard Viewer Ignore")
        );
        // CanInclude=0 排除; =1 放行; 存在但读不出 → 排除; 不存在 → 放行
        assert_eq!(
            excluded_by(false, false, Some(Some(0))),
            Some("CanIncludeInClipboardHistory=0")
        );
        assert_eq!(excluded_by(false, false, Some(Some(1))), None);
        assert_eq!(
            excluded_by(false, false, Some(None)),
            Some("CanIncludeInClipboardHistory(无法解析)")
        );
        assert_eq!(excluded_by(false, false, None), None);
    }

    #[test]
    fn utf16_prefix_is_bounded_and_marks_truncation() {
        let (text, truncated) = decode_utf16_prefix(&[b'a' as u16, 0, b'b' as u16], 1);
        assert_eq!(text, "a");
        assert!(!truncated);
        let (text, truncated) = decode_utf16_prefix(&[b'a' as u16, b'b' as u16, 0], 1);
        assert_eq!(text, "a");
        assert!(truncated);
        let (text, truncated) = decode_utf16_prefix(&[b'a' as u16], 1);
        assert_eq!(text, "a");
        assert!(!truncated);
    }

    #[test]
    fn store_cap_and_dedup() {
        clear();
        push("a".into());
        push("b".into());
        push("a".into()); // 去重提到最新
        assert_eq!(items(), vec!["a".to_string(), "b".to_string()]);
        for i in 0..60 {
            push(format!("i{i}"));
        }
        assert_eq!(items().len(), MAX_ITEMS);
        // 最新在前
        assert_eq!(items()[0], "i59");
        clear();
        assert!(items().is_empty());
    }

    #[test]
    fn own_write_counter_pairs() {
        // mark/capture 配对逻辑: mark 后第一次 capture 应消耗并返回 None
        // (此测试只验证计数不为负 — 真实 capture 需要 Win32 环境)
        mark_own_write();
        let n = own_writes().load(Ordering::SeqCst);
        assert!(n >= 1);
        own_writes().fetch_sub(1, Ordering::SeqCst);
    }
}
