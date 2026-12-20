//! 通用工具：宽字符串转换、错误格式化、表格输出、时间/大小格式化

use crate::ffi;
use std::io::Write;

// ---------------------------------------------------------------------------
// 宽字符串 (UTF-16)
// ---------------------------------------------------------------------------

/// 将 &str 编码为带结尾 NUL 的 UTF-16 缓冲
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 从裸指针读取以 NUL 结尾的 UTF-16 字符串
/// # Safety
/// `p` 必须指向合法的、以 NUL 结尾的 UTF-16 数据
pub unsafe fn wstr(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *p.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
}

/// 从缓冲区读取指定长度的 UTF-16
pub fn wbuf(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

// ---------------------------------------------------------------------------
// 错误处理
// ---------------------------------------------------------------------------

/// 取出最近一次 Win32 错误码并转为可读文本
pub fn last_error() -> String {
    let code = std::io::Error::last_os_error()
        .raw_os_error()
        .unwrap_or(0);
    os_error(code as u32)
}

/// 将错误码转为可读文本（FormatMessageW）
pub fn os_error(code: u32) -> String {
    if code == 0 {
        return "操作成功".into();
    }
    let mut buf = [0u16; 1024];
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
        return format!("错误码 {code}");
    }
    let mut msg = wbuf(&buf[..n as usize]);
    while msg.ends_with(['\r', '\n', ' ']) {
        msg.pop();
    }
    format!("{msg} (错误码 {code})")
}

/// 打印错误并退出
pub fn fail(msg: &str) -> ! {
    let mut err = std::io::stderr();
    let _ = writeln!(err, "\x1b[31m错误:\x1b[0m {msg}");
    std::process::exit(1)
}

// ---------------------------------------------------------------------------
// 表格输出
// ---------------------------------------------------------------------------

/// 计算字符显示宽度（中日韩全角字符按 2 列计）
fn char_width(c: char) -> usize {
    let cp = c as u32;
    // 常见全角/CJK 区段
    let wide_ranges = [
        0x1100..=0x115F,
        0x2E80..=0x303E,
        0x3041..=0x33FF,
        0x3400..=0x4DBF,
        0x4E00..=0x9FFF,
        0xA000..=0xA4CF,
        0xAC00..=0xD7A3,
        0xF900..=0xFAFF,
        0xFE30..=0xFE4F,
        0xFF00..=0xFF60,
        0xFFE0..=0xFFE6,
        0x1F300..=0x1F64F,
        0x1F900..=0x1F9FF,
        0x20000..=0x3FFFD,
    ];
    if wide_ranges.iter().any(|r| r.contains(&cp)) {
        2
    } else {
        1
    }
}

pub fn display_width(s: &str) -> usize {
    s.chars().map(char_width).sum()
}

/// 按显示宽度右侧填充到 `width` 列
fn pad_right(s: &str, width: usize) -> String {
    let w = display_width(s);
    if w >= width {
        s.to_string()
    } else {
        format!("{s}{}", " ".repeat(width - w))
    }
}

/// 按显示宽度左侧填充到 `width` 列
fn pad_left(s: &str, width: usize) -> String {
    let w = display_width(s);
    if w >= width {
        s.to_string()
    } else {
        format!("{}{}", " ".repeat(width - w), s)
    }
}

/// 打印对齐表格。`right_align` 中的列右对齐（数字列）
pub fn print_table(header: &[&str], rows: &[Vec<String>], right_align: &[usize]) {
    let cols = header.len();
    let mut widths: Vec<usize> = header.iter().map(|h| display_width(h)).collect();
    for row in rows {
        for (i, cell) in row.iter().enumerate().take(cols) {
            widths[i] = widths[i].max(display_width(cell));
        }
    }
    // 表头
    let mut line = String::new();
    for (i, h) in header.iter().enumerate() {
        if i > 0 {
            line.push_str("  ");
        }
        line.push_str(&pad_right(h, widths[i]));
    }
    println!("{}", line.trim_end());
    // 分隔线
    let total: usize = widths.iter().sum::<usize>() + (cols - 1) * 2;
    println!("{}", "-".repeat(total.min(120)));
    // 数据行
    for row in rows {
        let mut line = String::new();
        for i in 0..cols {
            if i > 0 {
                line.push_str("  ");
            }
            let cell = row.get(i).map(String::as_str).unwrap_or("");
            if right_align.contains(&i) {
                line.push_str(&pad_left(cell, widths[i]));
            } else {
                line.push_str(&pad_right(cell, widths[i]));
            }
        }
        println!("{}", line.trim_end());
    }
}

// ---------------------------------------------------------------------------
// 格式化
// ---------------------------------------------------------------------------

/// 人类可读的字节大小
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut idx = 0usize;
    let mut v = bytes as f64;
    while v >= 1024.0 && idx < UNITS.len() - 1 {
        v /= 1024.0;
        idx += 1;
    }
    if v.fract() < 0.05 {
        format!("{} {}", v.round() as u64, UNITS[idx])
    } else {
        format!("{v:.1} {}", UNITS[idx])
    }
}

/// 简单的运行时长格式化
pub fn human_uptime(secs: u64) -> String {
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    let s = secs % 60;
    if days > 0 {
        format!("{days} 天 {hours} 小时 {mins} 分")
    } else if hours > 0 {
        format!("{hours} 小时 {mins} 分 {s} 秒")
    } else if mins > 0 {
        format!("{mins} 分 {s} 秒")
    } else {
        format!("{s} 秒")
    }
}

/// Unix 秒 → (年,月,日,时,分,秒) —— 基于算法的日期换算（无外部库）
fn civil_from_unix(t: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = t.div_euclid(86_400);
    let rem = t.rem_euclid(86_400);
    let (h, mi, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);

    // Howard Hinnant 的 civil_from_days 算法
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d, h as u32, mi as u32, s as u32)
}

/// 当前本地时间的 FILETIME（用于计算开机时间等）
pub fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Unix 秒 → 本地时间字符串（经 SystemTimeToTzSpecificLocalTime 换算）
pub fn local_time_string(unix: i64) -> String {
    let (y, mo, d, h, mi, s) = civil_from_unix(unix);
    let utc = ffi::SYSTEMTIME {
        wYear: y as u16,
        wMonth: mo as u16,
        wDay: d as u16,
        wHour: h as u16,
        wMinute: mi as u16,
        wSecond: s as u16,
        ..Default::default()
    };
    let mut local = ffi::SYSTEMTIME::default();
    if unsafe { ffi::SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) } != 0 {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute, local.wSecond
        )
    } else {
        format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02} UTC")
    }
}

// ---------------------------------------------------------------------------
// 网络地址格式化
// ---------------------------------------------------------------------------

/// IPv4: DWORD（网络字节序）→ 点分十进制
pub fn ipv4_string(addr: u32) -> String {
    let b = addr.to_le_bytes();
    format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3])
}

/// IPv6 字节数组 → 文本（带 :: 压缩）
pub fn ipv6_string(addr: &[u8; 16]) -> String {
    let mut groups = [0u16; 8];
    for (i, g) in groups.iter_mut().enumerate() {
        *g = u16::from_be_bytes([addr[i * 2], addr[i * 2 + 1]]);
    }
    // 找最长的连续 0 段（长度 ≥ 2）
    let (mut best_start, mut best_len) = (usize::MAX, 0);
    let mut i = 0;
    while i < 8 {
        if groups[i] == 0 {
            let start = i;
            while i < 8 && groups[i] == 0 {
                i += 1;
            }
            if i - start > best_len {
                best_start = start;
                best_len = i - start;
            }
        } else {
            i += 1;
        }
    }
    if best_len < 2 {
        return groups.iter().map(|g| format!("{g:x}")).collect::<Vec<_>>().join(":");
    }
    // 空串标记 "::"，邻段不再额外补冒号
    let mut segs: Vec<String> = Vec::new();
    let mut i = 0;
    while i < 8 {
        if i == best_start {
            segs.push(String::new());
            i += best_len;
        } else {
            segs.push(format!("{:x}", groups[i]));
            i += 1;
        }
    }
    let mut out = String::new();
    for seg in &segs {
        if seg.is_empty() {
            out.push_str("::");
        } else {
            if !out.is_empty() && !out.ends_with(':') {
                out.push(':');
            }
            out.push_str(seg);
        }
    }
    out
}

/// MIB 端口（网络字节序存于 DWORD 低 16 位）→ 主机序端口
pub fn mib_port(port_dw: DWORD) -> u16 {
    let b = port_dw.to_le_bytes();
    u16::from_be_bytes([b[0], b[1]])
}

use crate::ffi::DWORD;

// ---------------------------------------------------------------------------
// 十六进制
// ---------------------------------------------------------------------------

pub fn hex_dump(data: &[u8], max: usize) -> String {
    let take = data.len().min(max);
    let mut s: Vec<String> = data[..take].iter().map(|b| format!("{b:02X}")).collect();
    if data.len() > max {
        s.push(format!("… (共 {} 字节)", data.len()));
    }
    s.join(" ")
}

pub fn hex_u32(v: u32) -> String {
    format!("0x{v:08X} ({v})")
}

pub fn hex_u64(v: u64) -> String {
    format!("0x{v:016X} ({v})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_date() {
        let (y, mo, d, h, mi, s) = civil_from_unix(0);
        assert_eq!((y, mo, d, h, mi, s), (1970, 1, 1, 0, 0, 0));
    }

    #[test]
    fn known_timestamp() {
        // 2023-11-14 22:13:20 UTC
        let (y, mo, d, h, mi, s) = civil_from_unix(1_700_000_000);
        assert_eq!((y, mo, d, h, mi, s), (2023, 11, 14, 22, 13, 20));
    }

    #[test]
    fn leap_day() {
        // 2024-02-29 00:00:00 UTC
        let (y, mo, d, ..) = civil_from_unix(1_709_164_800);
        assert_eq!((y, mo, d), (2024, 2, 29));
    }

    #[test]
    fn ipv4_from_mib_dword() {
        // MIB 中 192.168.1.7 的网络序 DWORD（内存字节 192,168,1,7）
        let dw = u32::from_le_bytes([192, 168, 1, 7]);
        assert_eq!(ipv4_string(dw), "192.168.1.7");
        assert_eq!(ipv4_string(0), "0.0.0.0");
        assert_eq!(ipv4_string(u32::from_le_bytes([127, 0, 0, 1])), "127.0.0.1");
    }

    #[test]
    fn mib_port_conversion() {
        // 网络字节序 0x1F90 (8080) 存入内存 → LE u32 → 还原 8080
        let dw = u32::from_le_bytes([0x1F, 0x90, 0, 0]);
        assert_eq!(mib_port(dw), 8080);
    }

    #[test]
    fn ipv6_formatting() {
        assert_eq!(ipv6_string(&[0u8; 16]), "::");
        let mut a = [0u8; 16];
        a[15] = 1;
        assert_eq!(ipv6_string(&a), "::1");
        let mut b = [0u8; 16];
        b[0] = 0x20;
        b[1] = 0x01;
        b[15] = 1;
        assert_eq!(ipv6_string(&b), "2001::1");
        let mut c = [0u8; 16];
        c[0] = 0xfe;
        c[1] = 0x80;
        c[15] = 2;
        assert_eq!(ipv6_string(&c), "fe80::2");
    }

    #[test]
    fn human_sizes() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1024), "1 KB");
        assert_eq!(human_size(1_048_576), "1 MB");
        assert_eq!(human_size(1_073_741_824), "1 GB");
        assert_eq!(human_size(1_536), "1.5 KB");
    }

    #[test]
    fn uptime_format() {
        assert_eq!(human_uptime(45), "45 秒");
        assert_eq!(human_uptime(3661), "1 小时 1 分 1 秒");
        assert_eq!(human_uptime(90_061), "1 天 1 小时 1 分");
    }

    #[test]
    fn wide_roundtrip() {
        let w = wide("你好 abc");
        assert_eq!(wbuf(&w), "你好 abc");
        assert_eq!(*w.last().unwrap(), 0); // NUL 结尾
    }
}
