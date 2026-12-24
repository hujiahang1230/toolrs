//! env — 环境变量

use crate::platform::windows::ffi;
use crate::util::*;

/// 收集环境变量，返回 (名称, 值) 列表，可选按子串过滤
pub fn collect(filter: Option<&str>) -> Vec<(String, String)> {
    let block = unsafe { ffi::GetEnvironmentStringsW() };
    if block.is_null() {
        return vec![(
            "错误".to_string(),
            format!("读取环境变量失败: {}", last_error()),
        )];
    }
    let mut items: Vec<(String, String)> = Vec::new();
    unsafe {
        let mut p = block;
        while *p != 0 {
            let mut len = 0;
            while *p.add(len) != 0 {
                len += 1;
            }
            let entry = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
            p = p.add(len + 1);
            if let Some((k, v)) = entry.split_once('=') {
                items.push((k.to_string(), v.to_string()));
            }
        }
        ffi::FreeEnvironmentStringsW(block);
    }
    items.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    if let Some(f) = filter {
        let f = f.to_lowercase();
        items.retain(|(k, v)| {
            k.to_lowercase().contains(&f) || v.to_lowercase().contains(&f)
        });
    }
    items
}
