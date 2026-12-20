//! reg — 注册表：读取 / 列举 / 写入 / 删除

use crate::ffi;
use crate::util::*;

/// 解析根键前缀，返回 (HKEY, 剩余子路径)
fn parse_hive(path: &str) -> (ffi::HKEY, String) {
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
            return (hive, p[prefix.len()..].to_string());
        }
    }
    fail(&format!(
        "无法识别的根键: “{path}”\n支持: HKLM / HKCU / HKCR / HKU / HKCC (或全称 HKEY_…)"
    ))
}

fn open_key(hive: ffi::HKEY, sub: &str, create: bool) -> ffi::HKEY {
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
            fail(&format!("创建/打开键失败: {}", os_error(st as u32)));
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
            fail(&format!("打开键失败: {}", os_error(st as u32)));
        }
    }
    key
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
        ffi::RegQueryValueExW(key, n.as_ptr(), std::ptr::null_mut(), &mut ty, std::ptr::null_mut(), &mut size)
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

pub fn run(args: &[String]) {
    let cmd = args.first().map(String::as_str).unwrap_or("get");
    match cmd {
        "get" => {
            let path = args.get(1).unwrap_or_else(|| {
                fail("用法: toolrs reg get <键路径> [值名称]\n      例: toolrs reg get HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion ProductName")
            });
            let value = args.get(2);
            get(path, value.map(String::as_str))
        }
        "ls" | "list" => {
            let path = args
                .get(1)
                .unwrap_or_else(|| fail("用法: toolrs reg ls <键路径>"));
            list(path)
        }
        "set" => {
            // reg set <键> <值名> <数据> [类型]
            let path = args.get(1).unwrap_or_else(|| {
                fail("用法: toolrs reg set <键路径> <值名称> <数据> [sz|expand_sz|dword|qword|multi|binary]")
            });
            let name = args.get(2).unwrap_or_else(|| fail("缺少值名称"));
            let data = args.get(3).unwrap_or_else(|| fail("缺少数据"));
            let ty = args.get(4).map(String::as_str);
            set(path, name, data, ty)
        }
        "del" | "delete" => {
            let path = args.get(1).unwrap_or_else(|| {
                fail("用法: toolrs reg del <键路径> [值名称]\n      带值名称删除该值；不带则删除整个键 (需无子键)")
            });
            let value = args.get(2);
            del(path, value.map(String::as_str))
        }
        _ => fail("用法: toolrs reg [get|ls|set|del] …  (toolrs help reg 查看详情)"),
    }
}

fn get(path: &str, value: Option<&str>) {
    let (hive, sub) = parse_hive(path);
    let key = open_key(hive, &sub, false);
    match value {
        None => {
            // 列出该键下所有值
            println!();
            println!("\x1b[1m== {path} ==\x1b[0m");
            print_values(key);
        }
        Some(name) => {
            if name.is_empty() {
                // 默认值
                match read_value(key, "") {
                    Some((ty, data)) => {
                        println!();
                        println!("\x1b[1m== {path} ==\x1b[0m");
                        println!("  (默认)  [{}]  {}", type_name(ty), render_data(ty, &data));
                    }
                    None => fail("该键没有默认值"),
                }
            } else {
                match read_value(key, name) {
                    Some((ty, data)) => {
                        println!();
                        println!("\x1b[1m== {path} ==\x1b[0m");
                        println!("  {name}  [{}]  {}", type_name(ty), render_data(ty, &data));
                    }
                    None => fail(&format!("值 “{name}” 不存在或无法读取")),
                }
            }
        }
    }
    unsafe { ffi::RegCloseKey(key) };
    println!();
}

fn print_values(key: ffi::HKEY) {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut index: ffi::DWORD = 0;
    loop {
        let mut name_buf = [0u16; 16384];
        let mut name_len = name_buf.len() as ffi::DWORD;
        let st = unsafe {
            ffi::RegEnumValueW(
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
            break;
        }
        let name = wbuf(&name_buf[..name_len as usize + 1]);
        match read_value(key, &name) {
            Some((ty, data)) => {
                let display = if name.is_empty() {
                    "(默认)".into()
                } else {
                    name
                };
                rows.push(vec![display, type_name(ty).into(), render_data(ty, &data)]);
            }
            None => rows.push(vec![name, "?".into(), "(无法读取)".into()]),
        }
        index += 1;
    }
    if rows.is_empty() {
        println!("  (无值)");
    } else {
        print_table(&["名称", "类型", "数据"], &rows, &[]);
    }
}

fn list(path: &str) {
    let (hive, sub) = parse_hive(path);
    let key = open_key(hive, &sub, false);

    println!();
    println!("\x1b[1m== {path} ==\x1b[0m");

    // 子键
    let mut subkeys: Vec<String> = Vec::new();
    let mut index: ffi::DWORD = 0;
    loop {
        // Windows 子键名最长 255 字符，16384 缓冲不会溢出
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
    if !subkeys.is_empty() {
        subkeys.sort();
        println!("\x1b[36m子键 ({}):\x1b[0m", subkeys.len());
        for sk in &subkeys {
            println!("  [{sk}]");
        }
    }

    // 值
    println!("\x1b[36m值:\x1b[0m");
    print_values(key);
    unsafe { ffi::RegCloseKey(key) };
    println!();
}

fn set(path: &str, name: &str, data: &str, ty_arg: Option<&str>) {
    let (hive, sub) = parse_hive(path);
    // 若 data 是纯数字且未指定类型 → 默认按 dword 处理更直观？保持显式：
    let ty_str = ty_arg.unwrap_or("sz").to_lowercase();
    let (ty, bytes): (ffi::DWORD, Vec<u8>) = match ty_str.as_str() {
        "sz" | "string" => (ffi::REG_SZ, wide_trim_nul(data)),
        "expand_sz" | "expand" => (ffi::REG_EXPAND_SZ, wide_trim_nul(data)),
        "dword" => {
            let v = parse_int(data);
            (ffi::REG_DWORD, v.to_le_bytes().to_vec())
        }
        "qword" => {
            let v = parse_int(data);
            (ffi::REG_QWORD, v.to_le_bytes().to_vec())
        }
        "multi" => {
            let mut out: Vec<u8> = Vec::new();
            for item in data.split(';') {
                out.extend(
                    wide(item.trim())
                        .iter()
                        .flat_map(|u| u.to_le_bytes()),
                );
            }
            out.extend_from_slice(&[0, 0]); // 双 NUL 结尾
            (ffi::REG_MULTI_SZ, out)
        }
        "binary" | "hex" => {
            let clean: String = data.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
            if !clean.chars().all(|c| c.is_ascii_hexdigit()) {
                fail("binary 数据只允许十六进制字符 (0-9, a-f, A-F)");
            }
            if clean.len() % 2 != 0 {
                fail("binary 数据必须是偶数个十六进制字符");
            }
            // 上面已校验纯 ASCII 十六进制，此处解析必然成功
            let mut out = Vec::with_capacity(clean.len() / 2);
            for pair in clean.as_bytes().chunks_exact(2) {
                let s = std::str::from_utf8(pair).expect("hex is ascii");
                out.push(u8::from_str_radix(s, 16).expect("validated hex"));
            }
            (ffi::REG_BINARY, out)
        }
        other => fail(&format!(
            "未知类型 “{other}”，支持: sz, expand_sz, dword, qword, multi, binary"
        )),
    };

    let key = open_key(hive, &sub, true);
    let n = wide(name);
    let st = unsafe {
        ffi::RegSetValueExW(
            key,
            n.as_ptr(),
            0,
            ty,
            bytes.as_ptr(),
            bytes.len() as ffi::DWORD,
        )
    };
    unsafe { ffi::RegCloseKey(key) };
    if st != 0 {
        fail(&format!("写入失败: {}", os_error(st as u32)));
    }
    println!("已写入 {path} ← {name} [{}]", type_name(ty));
}

fn del(path: &str, value: Option<&str>) {
    let (hive, sub) = parse_hive(path);
    let key = open_key(hive, &sub, false);
    match value {
        Some(name) => {
            let n = wide(name);
            let st = unsafe { ffi::RegDeleteValueW(key, n.as_ptr()) };
            unsafe { ffi::RegCloseKey(key) };
            if st != 0 {
                fail(&format!("删除值失败: {}", os_error(st as u32)));
            }
            println!("已删除值 {path} ← {name}");
        }
        None => {
            unsafe { ffi::RegCloseKey(key) };
            let n = wide(&sub);
            let st = unsafe { ffi::RegDeleteKeyW(hive, n.as_ptr()) };
            if st != 0 {
                fail(&format!(
                    "删除键失败 (若存在子键需先删除子键): {}",
                    os_error(st as u32)
                ));
            }
            println!("已删除键 {path}");
        }
    }
}

/// &str → REG_SZ 字节（UTF-16LE，不含结尾 NUL，API 会自动补）
fn wide_trim_nul(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect()
}

fn parse_int(s: &str) -> u64 {
    let t = s.trim();
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u64::from_str_radix(h, 16).unwrap_or_else(|_| fail(&format!("无法解析十六进制数: {s}")))
    } else {
        t.parse::<u64>()
            .unwrap_or_else(|_| fail(&format!("无法解析整数: {s}")))
    }
}
