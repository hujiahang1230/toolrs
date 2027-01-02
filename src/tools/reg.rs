//! reg — 注册表：浏览子键与值 / 写入 / 删除

use crate::platform::windows::ffi;
use crate::util::*;

pub struct RegView {
    pub subkeys: Vec<String>,
    /// (名称, 类型, 数据)
    pub values: Vec<(String, String, String)>,
}

/// 解析根键前缀，返回 (HKEY, 剩余子路径)
fn parse_hive(path: &str) -> Result<(ffi::HKEY, String), String> {
    let p = path.trim().replace('/', "\\");
    let lower = p.to_lowercase();
    const HIVES: [(&str, ffi::HKEY); 10] = [
        ("hkey_local_machine", ffi::HKEY_LOCAL_MACHINE),
        ("hkey_current_user", ffi::HKEY_CURRENT_USER),
        ("hkey_classes_root", ffi::HKEY_CLASSES_ROOT),
        ("hkey_users", ffi::HKEY_USERS),
        ("hkey_current_config", ffi::HKEY_CURRENT_CONFIG),
        ("hklm", ffi::HKEY_LOCAL_MACHINE),
        ("hkcu", ffi::HKEY_CURRENT_USER),
        ("hkcr", ffi::HKEY_CLASSES_ROOT),
        ("hku", ffi::HKEY_USERS),
        ("hkcc", ffi::HKEY_CURRENT_CONFIG),
    ];
    for (root, hive) in HIVES {
        // 根键本身是合法输入；只有后续子路径才要求反斜杠分隔，
        // 避免把 “上级” 回到根键时误判为无法识别的根键。
        if lower == root {
            return Ok((hive, String::new()));
        }
        let prefix = format!("{root}\\");
        if lower.starts_with(&prefix) {
            return Ok((hive, p[prefix.len()..].to_string()));
        }
    }
    Err(format!(
        "无法识别的根键: “{path}”\n支持: HKLM / HKCU / HKCR / HKU / HKCC (或全称 HKEY_…)"
    ))
}

/// 规范化路径 (全大写根键前缀 + 反斜杠)
pub fn normalize_path(path: &str) -> Result<String, String> {
    let (hive, sub) = parse_hive(path)?;
    // 地址栏只保存规范路径；尾部/重复分隔符会让“上级”和子键拼接出错。
    let sub = sub.trim_matches('\\');
    let root = if hive == ffi::HKEY_LOCAL_MACHINE {
        "HKEY_LOCAL_MACHINE"
    } else if hive == ffi::HKEY_CURRENT_USER {
        "HKEY_CURRENT_USER"
    } else if hive == ffi::HKEY_CLASSES_ROOT {
        "HKEY_CLASSES_ROOT"
    } else if hive == ffi::HKEY_USERS {
        "HKEY_USERS"
    } else {
        "HKEY_CURRENT_CONFIG"
    };
    if sub.is_empty() {
        Ok(root.to_string())
    } else {
        Ok(format!("{root}\\{sub}"))
    }
}

fn open_key(hive: ffi::HKEY, sub: &str, create: bool) -> Result<ffi::HKEY, String> {
    let s = wide(sub);
    let sub_ptr = if sub.is_empty() {
        std::ptr::null()
    } else {
        s.as_ptr()
    };
    let mut key: ffi::HKEY = 0;
    let access = if create {
        ffi::KEY_READ | ffi::KEY_WRITE | ffi::KEY_WOW64_64KEY
    } else {
        ffi::KEY_READ | ffi::KEY_WOW64_64KEY
    };
    if create && !sub.is_empty() {
        let st = unsafe {
            ffi::RegCreateKeyExW(
                hive,
                s.as_ptr(),
                0,
                std::ptr::null(),
                0,
                access,
                std::ptr::null(),
                &mut key,
                std::ptr::null_mut(),
            )
        };
        if st != 0 {
            return Err(format!("创建/打开键失败: {}", os_error(st as u32)));
        }
    } else {
        // 根键本身已经存在；不能用 RegCreateKeyExW 的空子键语义代替打开它，
        // 也不能在写入根键时只申请 KEY_READ。
        let st = unsafe { ffi::RegOpenKeyExW(hive, sub_ptr, 0, access, &mut key) };
        if st != 0 {
            return Err(format!("打开键失败: {}", os_error(st as u32)));
        }
    }
    Ok(key)
}

fn type_name(t: ffi::DWORD) -> &'static str {
    match t {
        ffi::REG_SZ => "SZ",
        ffi::REG_EXPAND_SZ => "EXPAND_SZ",
        ffi::REG_BINARY => "BINARY",
        ffi::REG_DWORD => "DWORD",
        ffi::REG_DWORD_BIG_ENDIAN => "DWORD_BE",
        ffi::REG_LINK => "LINK",
        ffi::REG_MULTI_SZ => "MULTI_SZ",
        ffi::REG_QWORD => "QWORD",
        ffi::REG_NONE => "NONE",
        _ => "OTHER",
    }
}

/// 将注册表数据渲染为可读文本
fn render_data(ty: ffi::DWORD, data: &[u8]) -> String {
    match ty {
        ffi::REG_SZ | ffi::REG_EXPAND_SZ | ffi::REG_LINK => {
            let units: Vec<u16> = data
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let s = wbuf(&units);
            if s.is_empty() {
                "(空)".into()
            } else {
                s
            }
        }
        ffi::REG_DWORD => {
            if data.len() >= 4 {
                let v = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
                hex_u32(v)
            } else {
                "(数据损坏)".into()
            }
        }
        ffi::REG_DWORD_BIG_ENDIAN => {
            if data.len() >= 4 {
                let v = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
                hex_u32(v)
            } else {
                "(数据损坏)".into()
            }
        }
        ffi::REG_QWORD => {
            if data.len() >= 8 {
                let mut b = [0u8; 8];
                b.copy_from_slice(&data[..8]);
                hex_u64(u64::from_le_bytes(b))
            } else {
                "(数据损坏)".into()
            }
        }
        ffi::REG_MULTI_SZ => {
            let units: Vec<u16> = data
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            // REG_MULTI_SZ 含多个以 NUL 分隔的字符串和最后一个 NUL；
            // wbuf 会在第一个 NUL 停止，必须保留完整 UTF-16 缓冲再拆分。
            let text = String::from_utf16_lossy(&units);
            let items: Vec<&str> = text.split('\0').filter(|s| !s.is_empty()).collect();
            if items.is_empty() {
                "(空)".into()
            } else {
                items.join(" | ")
            }
        }
        _ => {
            if data.is_empty() {
                "(空)".into()
            } else {
                hex_dump(data, 32)
            }
        }
    }
}

fn read_value(key: ffi::HKEY, name: &str) -> Option<(ffi::DWORD, Vec<u8>)> {
    let n = wide(name);
    let mut ty: ffi::DWORD = 0;
    let mut size: ffi::DWORD = 0;
    let st = unsafe {
        ffi::RegQueryValueExW(
            key,
            n.as_ptr(),
            std::ptr::null_mut(),
            &mut ty,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if st != 0 {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    let st = unsafe {
        ffi::RegQueryValueExW(
            key,
            n.as_ptr(),
            std::ptr::null_mut(),
            &mut ty,
            if data.is_empty() {
                std::ptr::null_mut()
            } else {
                data.as_mut_ptr()
            },
            &mut size,
        )
    };
    if st != 0 {
        return None;
    }
    data.truncate(size as usize);
    Some((ty, data))
}

/// 浏览一个键: 返回子键列表与值列表
pub fn browse(path: &str) -> Result<RegView, String> {
    let (hive, sub) = parse_hive(path)?;
    let key = open_key(hive, &sub, false)?;

    // 子键
    let mut subkeys: Vec<String> = Vec::new();
    let mut index: ffi::DWORD = 0;
    loop {
        let mut name_buf = [0u16; 16384];
        let mut name_len = name_buf.len() as ffi::DWORD;
        let st = unsafe {
            ffi::RegEnumKeyExW(
                key,
                index,
                name_buf.as_mut_ptr(),
                &mut name_len,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if st as u32 == ffi::ERROR_NO_MORE_ITEMS {
            break;
        }
        if st != 0 {
            unsafe { ffi::RegCloseKey(key) };
            return Err(format!("枚举子键失败: {}", os_error(st as u32)));
        }
        subkeys.push(wbuf(&name_buf[..name_len as usize]));
        index += 1;
    }
    subkeys.sort();

    // 值
    let mut values: Vec<(String, String, String)> = Vec::new();
    let mut vindex: ffi::DWORD = 0;
    loop {
        let mut name_buf = [0u16; 16384];
        let mut name_len = name_buf.len() as ffi::DWORD;
        let st = unsafe {
            ffi::RegEnumValueW(
                key,
                vindex,
                name_buf.as_mut_ptr(),
                &mut name_len,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if st as u32 == ffi::ERROR_NO_MORE_ITEMS {
            break;
        }
        if st != 0 {
            unsafe { ffi::RegCloseKey(key) };
            return Err(format!("枚举值失败: {}", os_error(st as u32)));
        }
        let name = wbuf(&name_buf[..name_len as usize]);
        let display = if name.is_empty() {
            "(默认)".to_string()
        } else {
            name.clone()
        };
        match read_value(key, &name) {
            Some((ty, data)) => {
                values.push((display, type_name(ty).into(), render_data(ty, &data)))
            }
            None => values.push((display, "?".into(), "(无法读取)".into())),
        }
        vindex += 1;
    }
    unsafe { ffi::RegCloseKey(key) };

    Ok(RegView { subkeys, values })
}

/// 删除一个值
pub fn delete_value(path: &str, name: &str) -> Result<(), String> {
    let (hive, sub) = parse_hive(path)?;
    let key = open_key(hive, &sub, false)?;
    let n = wide(name);
    let st = unsafe { ffi::RegDeleteValueW(key, n.as_ptr()) };
    unsafe { ffi::RegCloseKey(key) };
    if st != 0 {
        return Err(format!("删除值失败: {}", os_error(st as u32)));
    }
    Ok(())
}

/// 删除一个键 (需无子键)
#[allow(dead_code)]
pub fn delete_key(path: &str) -> Result<(), String> {
    let (hive, sub) = parse_hive(path)?;
    if sub.is_empty() {
        return Err("不能删除根键".into());
    }
    let key = open_key(hive, &sub, false)?; // 校验存在
    unsafe { ffi::RegCloseKey(key) };
    let n = wide(&sub);
    let st = unsafe { ffi::RegDeleteKeyW(hive, n.as_ptr()) };
    if st != 0 {
        return Err(format!(
            "删除键失败 (若存在子键需先删除子键): {}",
            os_error(st as u32)
        ));
    }
    Ok(())
}

/// 写入值; ty: None/Some("sz")=字符串, Some("dword"), Some("qword"), Some("binary"), Some("multi")
pub fn set_value(path: &str, name: &str, data: &str, ty: Option<&str>) -> Result<(), String> {
    let (hive, sub) = parse_hive(path)?;
    let ty_str = ty.unwrap_or("sz").to_lowercase();
    let (reg_ty, bytes): (ffi::DWORD, Vec<u8>) = match ty_str.as_str() {
        "sz" | "string" => (ffi::REG_SZ, wide_trim_nul(data)),
        "expand_sz" | "expand" => (ffi::REG_EXPAND_SZ, wide_trim_nul(data)),
        "dword" => {
            let v = parse_dword(data)?;
            (ffi::REG_DWORD, v.to_le_bytes().to_vec())
        }
        "qword" => {
            let v = parse_int(data)?;
            (ffi::REG_QWORD, v.to_le_bytes().to_vec())
        }
        "multi" => {
            let mut out: Vec<u8> = Vec::new();
            for item in data.split(';') {
                out.extend(wide(item.trim()).iter().flat_map(|u| u.to_le_bytes()));
            }
            out.extend_from_slice(&[0, 0]);
            (ffi::REG_MULTI_SZ, out)
        }
        "binary" | "hex" => {
            let clean: String = data
                .chars()
                .filter(|c| !c.is_whitespace() && *c != '-')
                .collect();
            if !clean.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err("binary 数据只允许十六进制字符 (0-9, a-f, A-F)".into());
            }
            if clean.len() % 2 != 0 {
                return Err("binary 数据必须是偶数个十六进制字符".into());
            }
            let mut out = Vec::with_capacity(clean.len() / 2);
            for pair in clean.as_bytes().chunks_exact(2) {
                let s = std::str::from_utf8(pair).map_err(|_| "无效数据".to_string())?;
                out.push(u8::from_str_radix(s, 16).map_err(|_| "无效十六进制".to_string())?);
            }
            (ffi::REG_BINARY, out)
        }
        other => {
            return Err(format!(
                "未知类型 “{other}”，支持: sz, expand_sz, dword, qword, multi, binary"
            ))
        }
    };

    let key = open_key(hive, &sub, true)?;
    let n = wide(name);
    let st = unsafe {
        ffi::RegSetValueExW(
            key,
            n.as_ptr(),
            0,
            reg_ty,
            bytes.as_ptr(),
            bytes.len() as ffi::DWORD,
        )
    };
    unsafe { ffi::RegCloseKey(key) };
    if st != 0 {
        return Err(format!("写入失败: {}", os_error(st as u32)));
    }
    Ok(())
}

/// &str → REG_SZ/REG_EXPAND_SZ 字节（UTF-16LE，含 terminating NUL）
fn wide_trim_nul(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(|u| u.to_le_bytes())
        .collect()
}

fn parse_int(s: &str) -> Result<u64, String> {
    let t = s.trim();
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u64::from_str_radix(h, 16).map_err(|_| format!("无法解析十六进制数: {s}"))
    } else {
        t.parse::<u64>().map_err(|_| format!("无法解析整数: {s}"))
    }
}

fn parse_dword(s: &str) -> Result<u32, String> {
    let value = parse_int(s)?;
    u32::try_from(value).map_err(|_| format!("DWORD 数值超出 32 位范围: {s}"))
}

#[cfg(test)]
mod tests {
    use super::{normalize_path, parse_dword, render_data, wide_trim_nul};
    use crate::platform::windows::ffi;

    #[test]
    fn normalizes_root_and_nested_hives() {
        for (input, expected) in [
            ("HKCU", "HKEY_CURRENT_USER"),
            ("HKEY_CURRENT_USER", "HKEY_CURRENT_USER"),
            (
                "hkcu\\Software\\ToolRS",
                "HKEY_CURRENT_USER\\Software\\ToolRS",
            ),
            (
                "HKEY_LOCAL_MACHINE/SOFTWARE",
                "HKEY_LOCAL_MACHINE\\SOFTWARE",
            ),
            (" HKEY_USERS\\S-1-5-18 ", "HKEY_USERS\\S-1-5-18"),
            ("HKLM\\", "HKEY_LOCAL_MACHINE"),
            ("HKCU\\Software\\", "HKEY_CURRENT_USER\\Software"),
            ("HKCU\\\\Software", "HKEY_CURRENT_USER\\Software"),
        ] {
            assert_eq!(normalize_path(input).unwrap(), expected, "input: {input}");
        }
    }

    #[test]
    fn rejects_unknown_or_malformed_hives() {
        assert!(normalize_path("HKCU2\\Software").is_err());
        assert!(normalize_path("Software\\ToolRS").is_err());
        assert!(normalize_path("").is_err());
    }

    #[test]
    fn string_and_multi_string_data_use_win32_terminators() {
        assert_eq!(wide_trim_nul("A"), vec![b'A', 0, 0, 0]);
        let mut data = wide_trim_nul("one");
        data.extend(wide_trim_nul("two"));
        data.extend_from_slice(&[0, 0]);
        assert_eq!(render_data(ffi::REG_MULTI_SZ, &data), "one | two");
    }

    #[test]
    fn dword_rejects_overflow() {
        assert_eq!(parse_dword("0xffffffff").unwrap(), u32::MAX);
        assert!(parse_dword("4294967296").is_err());
        assert!(parse_dword("0x100000000").is_err());
    }
}
