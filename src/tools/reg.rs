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
    let p = path.replace('/', "\\");
    let lower = p.to_lowercase();
    const HIVES: [(&str, ffi::HKEY); 10] = [
        ("hkey_local_machine\\", ffi::HKEY_LOCAL_MACHINE),
        ("hkey_current_user\\", ffi::HKEY_CURRENT_USER),
        ("hkey_classes_root\\", ffi::HKEY_CLASSES_ROOT),
        ("hkey_users\\", ffi::HKEY_USERS),
        ("hkey_current_config\\", ffi::HKEY_CURRENT_CONFIG),
        ("hklm\\", ffi::HKEY_LOCAL_MACHINE),
        ("hkcu\\", ffi::HKEY_CURRENT_USER),
        ("hkcr\\", ffi::HKEY_CLASSES_ROOT),
        ("hku\\", ffi::HKEY_USERS),
        ("hkcc\\", ffi::HKEY_CURRENT_CONFIG),
    ];
    for (prefix, hive) in HIVES {
        if lower.starts_with(prefix) {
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
    let mut key: ffi::HKEY = 0;
    if create {
        let st = unsafe {
            ffi::RegCreateKeyExW(
                hive,
                s.as_ptr(),
                0,
                std::ptr::null(),
                0,
                ffi::KEY_READ | ffi::KEY_WRITE | ffi::KEY_WOW64_64KEY,
                std::ptr::null(),
                &mut key,
                std::ptr::null_mut(),
            )
        };
        if st != 0 {
            return Err(format!("创建/打开键失败: {}", os_error(st as u32)));
        }
    } else {
        let st = unsafe {
            ffi::RegOpenKeyExW(
                hive,
                s.as_ptr(),
                0,
                ffi::KEY_READ | ffi::KEY_WOW64_64KEY,
                &mut key,
            )
        };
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
            let text = wbuf(&units);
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
        if st != 0 {
            break;
        }
        subkeys.push(wbuf(&name_buf[..name_len as usize + 1]));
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
            break;
        }
        let name = wbuf(&name_buf[..name_len as usize + 1]);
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
    open_key(hive, &sub, false)?; // 校验存在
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
            let v = parse_int(data)?;
            (ffi::REG_DWORD, v.to_le_bytes()[..4].to_vec())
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

/// &str → REG_SZ 字节 (UTF-16LE, 不含结尾 NUL)
fn wide_trim_nul(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()
}

fn parse_int(s: &str) -> Result<u64, String> {
    let t = s.trim();
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u64::from_str_radix(h, 16).map_err(|_| format!("无法解析十六进制数: {s}"))
    } else {
        t.parse::<u64>().map_err(|_| format!("无法解析整数: {s}"))
    }
}
