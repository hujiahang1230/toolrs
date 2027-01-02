//! dns — DNS 记录查询 (DnsQuery_W)

use crate::platform::windows::ffi;
use crate::util::{ipv6_string, wstr};

/// 可查询的记录类型
pub const TYPES: [(&str, u16); 5] = [
    ("A", ffi::DNS_TYPE_A),
    ("AAAA", ffi::DNS_TYPE_AAAA),
    ("CNAME", ffi::DNS_TYPE_CNAME),
    ("MX", ffi::DNS_TYPE_MX),
    ("TXT", ffi::DNS_TYPE_TXT),
];

fn dns_err(st: u32) -> String {
    let hint = match st {
        9501 => "域名不存在 (NXDOMAIN)",
        9001 => "DNS 服务器返回 SERVFAIL",
        9003 => "无法与 DNS 服务器通信",
        9005 => "DNS 服务器拒绝查询",
        9505 => "查询被拒绝",
        _ => "",
    };
    if hint.is_empty() {
        format!("DNS 查询失败 (错误码 {st})")
    } else {
        format!("DNS 查询失败: {hint} (错误码 {st})")
    }
}

/// 查询指定类型记录, 返回 (类型标签, 数据, TTL)
pub fn query(name: &str, ty: u16) -> Result<Vec<(String, String, String)>, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("请输入要查询的域名".into());
    }
    let w = crate::util::wide(name);
    let mut results: *mut ffi::DNS_RECORDW = std::ptr::null_mut();
    let st = unsafe {
        ffi::DnsQuery_W(
            w.as_ptr(),
            ty,
            ffi::DNS_QUERY_BYPASS_CACHE,
            std::ptr::null_mut(),
            &mut results,
            std::ptr::null_mut(),
        )
    };
    if st != 0 {
        // API 通常在错误时不返回链表，但防御性释放非空结果，避免异常响应泄漏。
        if !results.is_null() {
            unsafe { ffi::DnsRecordListFree(results, ffi::DNS_FREE_RECORD_LIST) };
        }
        return Err(dns_err(st));
    }
    if results.is_null() {
        return Ok(Vec::new());
    }

    let mut out: Vec<(String, String, String)> = Vec::new();
    let mut cur = results;
    let mut guard = 0;
    while !cur.is_null() && guard < 512 {
        guard += 1;
        let rec = unsafe { &*cur };
        let label = type_label(rec.wType);
        let data: Option<String> = unsafe {
            match rec.wType {
                ffi::DNS_TYPE_A => {
                    let ip = rec.Data.a;
                    // 网络字节序 DWORD → 点分十进制 (小端读取即得线上字节)
                    let b = ip.to_le_bytes();
                    Some(format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3]))
                }
                ffi::DNS_TYPE_AAAA => {
                    let bytes = rec.Data.aaaa;
                    Some(ipv6_string(&bytes))
                }
                ffi::DNS_TYPE_CNAME => Some(wstr(rec.Data.host)),
                ffi::DNS_TYPE_TXT => {
                    // WinDNS.h 的 DNS_TXT_DATAW含有内联 PWSTR[]，并不是
                    // `PWSTR *`。这里借用原记录中的字段，确保 add(i)访
                    // 问的是记录数据里的后续指针，而不是字符串内容。
                    let txt = &rec.Data.txt;
                    if txt.dwStringCount == 0 {
                        Some(String::new())
                    } else {
                        let mut parts = Vec::new();
                        let strings = txt.pStringArray.as_ptr();
                        for i in 0..txt.dwStringCount.min(64) as usize {
                            let sp = *strings.add(i);
                            if !sp.is_null() {
                                parts.push(wstr(sp));
                            }
                        }
                        Some(parts.join(" "))
                    }
                }
                ffi::DNS_TYPE_MX => {
                    let mx = rec.Data.mx;
                    Some(format!("{} {}", mx.wPreference, wstr(mx.pNameExchange)))
                }
                _ => None,
            }
        };
        if let Some(d) = data {
            out.push((label.to_string(), d, rec.dwTtl.to_string()));
        }
        cur = rec.pNext;
    }
    unsafe { ffi::DnsRecordListFree(results, ffi::DNS_FREE_RECORD_LIST) };
    Ok(out)
}

fn type_label(t: u16) -> &'static str {
    match t {
        ffi::DNS_TYPE_A => "A",
        ffi::DNS_TYPE_AAAA => "AAAA",
        ffi::DNS_TYPE_CNAME => "CNAME",
        ffi::DNS_TYPE_MX => "MX",
        ffi::DNS_TYPE_TXT => "TXT",
        ffi::DNS_TYPE_PTR => "PTR",
        ffi::DNS_TYPE_NS => "NS",
        _ => "其他",
    }
}
