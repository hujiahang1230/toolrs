//! errcode — 系统错误代码查询 (3.7)
//!
//! - Win32 错误码 / `0x8007xxxx` HRESULT 剥低 16 位 → FormatMessageW
//! - NTSTATUS (`0xC000xxxx` 等) → ntdll!RtlNtStatusToDosError → FormatMessageW
//!   (NTSTATUS 路径 **待真机实测**, 见 README 未验证标注)
//! - 小表补常见代码的中文说明 (FormatMessage 本身已带系统语言文本)

use crate::platform::windows::ffi;
use crate::util::{wide, wbuf};

/// 常见代码中文小表 (优先于 FormatMessage — 更口语化)
const TABLE: &[(u32, &str)] = &[
    (0, "操作成功完成"),
    (2, "系统找不到指定的文件"),
    (3, "系统找不到指定的路径"),
    (5, "拒绝访问"),
    (6, "句柄无效"),
    (32, "另一个程序正在使用此文件, 进程无法访问"),
    (67, "网络路径找不到"),
    (123, "文件名、目录名或卷标语法不正确"),
    (183, "当文件已存在时, 无法创建该文件"),
    (1223, "操作已被用户取消 (UAC 选了“否”)"),
    (1300, "未向该帐户分配所需的权限"),
    (1450, "系统资源不足, 无法完成请求的服务"),
    (2250, "网络位置无法访问"),
];

/// 解析用户输入: "5" / "0x80070005" / "2147942405" → u32
pub fn parse_input(s: &str) -> Result<u32, String> {
    let t = s.trim().trim_start_matches("0x").trim_start_matches("0X");
    if t.is_empty() {
        return Err("请输入错误代码, 如 5 或 0x80070005".into());
    }
    if s.trim().starts_with("0x") || s.trim().starts_with("0X") {
        u32::from_str_radix(t, 16).map_err(|_| format!("无法解析十六进制代码: {s}"))
    } else {
        // 允许十进制; 也允许直接粘贴无前缀十六进制 (含 A-F)
        if t.chars().any(|c| matches!(c, 'a'..='f' | 'A'..='F')) {
            u32::from_str_radix(t, 16).map_err(|_| format!("无法解析代码: {s}"))
        } else {
            t.parse::<u32>().map_err(|_| format!("无法解析代码: {s}"))
        }
    }
}

/// 分类 (纯函数): 供 UI 展示类别
pub fn classify(code: u32) -> &'static str {
    match code {
        c if c & 0xFFFF_0000 == 0x8007_0000 => "HRESULT (Win32 封装)",
        c if c & 0xFFFF_0000 == 0x8000_0000 => "HRESULT",
        c if c & 0xC000_0000 == 0xC000_0000 => "NTSTATUS",
        c if c <= 0xFFFF => "Win32 错误码",
        _ => "其他代码",
    }
}

/// 剥出真正要查的 Win32 码 (纯函数):
/// - HRESULT_FROM_WIN32 (0x8007xxxx) → 低 16 位
/// - 纯 Win32 → 原值
/// - NTSTATUS → 原值 (走 ntdll 转换)
pub fn effective_win32(code: u32) -> u32 {
    if code & 0xFFFF_0000 == 0x8007_0000 {
        code & 0xFFFF
    } else {
        code
    }
}

fn format_message(code: u32) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    let n = unsafe {
        ffi::FormatMessageW(
            ffi::FORMAT_MESSAGE_FROM_SYSTEM | ffi::FORMAT_MESSAGE_IGNORE_INSERTS,
            std::ptr::null(),
            code,
            0,
            buf.as_mut_ptr(),
            buf.len() as u32,
            std::ptr::null_mut(),
        )
    };
    if n == 0 {
        return None;
    }
    let mut s = wbuf(&buf);
    while s.ends_with(['\r', '\n', ' ']) {
        s.pop();
    }
    Some(s)
}

/// NTSTATUS → Win32: ntdll!RtlNtStatusToDosError (GetProcAddress 动态解析)
fn ntstatus_to_win32(status: u32) -> Option<u32> {
    unsafe {
        let ntdll = ffi::GetModuleHandleW(wide("ntdll.dll").as_ptr());
        if ntdll == 0 {
            return None;
        }
        let name = b"RtlNtStatusToDosError\0";
        let p = ffi::GetProcAddress(ntdll, name.as_ptr() as *const ffi::CHAR);
        if p.is_null() {
            return None;
        }
        type F = unsafe extern "system" fn(u32) -> u32;
        let f: F = std::mem::transmute(p);
        Some(f(status))
    }
}

/// 查询: 返回 (类别, 生效码, 说明文本)
pub fn lookup(code: u32) -> (String, u32, String) {
    let cat = classify(code).to_string();
    // 中文小表 (对生效 Win32 码)
    let win32 = effective_win32(code);
    if let Some((_, text)) = TABLE.iter().find(|(c, _)| *c == win32) {
        return (cat, win32, format!("{text} (小表)"));
    }
    let msg = if classify(code) == "NTSTATUS" {
        ntstatus_to_win32(code)
            .and_then(format_message)
            .map(|m| format!("{m} [经 ntdll 转换 — 待真机实测]"))
            .or_else(|| format_message(win32))
    } else {
        format_message(win32)
    };
    match msg {
        Some(m) => (cat, win32, m),
        None => (cat, win32, "系统未提供该代码的说明文本".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_plain_and_hex() {
        assert_eq!(parse_input("5").unwrap(), 5);
        assert_eq!(parse_input("0x80070005").unwrap(), 0x8007_0005);
        assert_eq!(parse_input("0X80070005").unwrap(), 0x8007_0005);
        assert_eq!(parse_input("80070005").unwrap(), 80_070_005); // 无前缀纯数字→十进制 (十六进制请带 0x)
        assert_eq!(parse_input("DEADBEEF").unwrap(), 0xDEAD_BEEF); // 无前缀含字母→hex
        assert!(parse_input("").is_err());
        assert!(parse_input("xyz").is_err());
    }

    #[test]
    fn classify_kinds() {
        assert_eq!(classify(5), "Win32 错误码");
        assert_eq!(classify(0x8007_0005), "HRESULT (Win32 封装)");
        assert_eq!(classify(0xC000_0022), "NTSTATUS");
        assert_eq!(classify(0x8000_4005), "HRESULT");
    }

    #[test]
    fn strip_hresult_low16() {
        assert_eq!(effective_win32(0x8007_0005), 5);
        assert_eq!(effective_win32(0x8007_0490), 0x0490);
        assert_eq!(effective_win32(5), 5);
        assert_eq!(effective_win32(0xC000_0022), 0xC000_0022);
    }

    #[test]
    fn small_table_hit() {
        let (cat, win32, text) = lookup(5);
        assert_eq!(cat, "Win32 错误码");
        assert_eq!(win32, 5);
        assert!(text.contains("拒绝访问"));
        // HRESULT 路径同样命中
        let (_, _, t2) = lookup(0x8007_0005);
        assert!(t2.contains("拒绝访问"));
    }
}
