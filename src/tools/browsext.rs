//! browsext — Chrome / Edge 浏览器扩展枚举 (只读)
//!
//! 扫描 `<UserData>\{Default|Profile N}\Extensions\<id>\<版本>\manifest.json`,
//! 解析名称与版本; `__MSG_*` 键回退到 `_locales/{zh_CN,en}` 的 messages.json。
//! 启用/禁用由浏览器自身管理 (状态存于受完整性保护的 Preferences), 此处仅展示。

pub struct ExtInfo {
    pub browser: &'static str,
    pub profile: String,
    pub name: String,
    pub version: String,
    /// 版本目录 (可打开定位)
    pub dir: String,
}

const BROWSERS: [(&str, &str); 2] = [
    ("Chrome", "Google\\Chrome\\User Data"),
    ("Edge", "Microsoft\\Edge\\User Data"),
];

/// 枚举已安装扩展 (best-effort, 目录缺失/无权限则跳过)
pub fn collect() -> Vec<ExtInfo> {
    let Some(local) = std::env::var("LOCALAPPDATA").ok() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (browser, base) in BROWSERS {
        let user_data = format!("{local}\\{base}");
        let Ok(profiles) = std::fs::read_dir(&user_data) else {
            continue;
        };
        for p in profiles.flatten() {
            let pname = p.file_name().to_string_lossy().to_string();
            if pname != "Default" && !pname.starts_with("Profile ") {
                continue;
            }
            let ext_root = p.path().join("Extensions");
            let Ok(ids) = std::fs::read_dir(&ext_root) else {
                continue;
            };
            for id in ids.flatten() {
                let Ok(vers) = std::fs::read_dir(id.path()) else {
                    continue;
                };
                // 取版本号最高的目录
                let mut best: Option<(Vec<u32>, std::path::PathBuf)> = None;
                for v in vers.flatten() {
                    let vname = v.file_name().to_string_lossy().to_string();
                    let key = version_key(&vname);
                    if key.is_empty() {
                        continue;
                    }
                    if best.as_ref().map(|(k, _)| &*k < &key).unwrap_or(true) {
                        best = Some((key, v.path()));
                    }
                }
                let Some((_, dir)) = best else { continue };
                let mf = dir.join("manifest.json");
                let Ok(text) = std::fs::read_to_string(&mf) else {
                    continue;
                };
                let raw_name = json_string(&text, "name");
                if raw_name.is_empty() {
                    continue;
                }
                let dir_s = dir.to_string_lossy().to_string();
                let name = resolve_locale_name(&dir_s, &raw_name);
                out.push(ExtInfo {
                    browser,
                    profile: pname.clone(),
                    name,
                    version: json_string(&text, "version"),
                    dir: dir_s,
                });
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// "1.2.10" → [1,2,10] (非数字段按0); 空 → []
fn version_key(v: &str) -> Vec<u32> {
    if !v.starts_with(|c: char| c.is_ascii_digit()) {
        return Vec::new();
    }
    v.split('.')
        .map(|p| {
            p.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u32>()
                .unwrap_or(0)
        })
        .collect()
}

/// 从 JSON 文本取第一个 `"key": "value"` (支持转义)
pub(crate) fn json_string(text: &str, key: &str) -> String {
    let needle = format!("\"{key}\"");
    let Some(i) = text.find(&needle) else {
        return String::new();
    };
    let rest = &text[i + needle.len()..];
    let Some(colon) = rest.find(':') else {
        return String::new();
    };
    let bytes = rest.as_bytes();
    let mut j = colon + 1;
    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
        j += 1;
    }
    if j >= bytes.len() || bytes[j] != b'"' {
        return String::new();
    }
    j += 1;
    let mut out = String::new();
    while j < bytes.len() {
        match bytes[j] {
            b'"' => break,
            b'\\' => {
                j += 1;
                if j >= bytes.len() {
                    break;
                }
                match bytes[j] {
                    b'n' => {
                        out.push('\n');
                        j += 1;
                    }
                    b't' => {
                        out.push('\t');
                        j += 1;
                    }
                    b'r' => {
                        out.push('\r');
                        j += 1;
                    }
                    b'u' => {
                        if j + 5 <= bytes.len() {
                            let hex = String::from_utf8_lossy(&bytes[j + 1..j + 5]);
                            if let Some(ch) = u32::from_str_radix(&hex, 16)
                                .ok()
                                .and_then(char::from_u32)
                            {
                                out.push(ch);
                            }
                            j += 5;
                        } else {
                            j += 1;
                        }
                    }
                    _ => {
                        // \" \\ \/ 及其他转义字节
                        let ch = rest[j..].chars().next().unwrap_or('?');
                        out.push(ch);
                        j += ch.len_utf8();
                    }
                }
            }
            _ => {
                let ch = rest[j..].chars().next().unwrap_or('?');
                out.push(ch);
                j += ch.len_utf8();
            }
        }
    }
    out
}

/// `__MSG_xxx_` → 查 `_locales\{zh_CN,en}\messages.json`; 失败返回原键
fn resolve_locale_name(ext_dir: &str, raw: &str) -> String {
    let Some(key) = raw
        .strip_prefix("__MSG_")
        .and_then(|s| s.strip_suffix('_'))
    else {
        return raw.to_string();
    };
    for loc in ["zh_CN", "en"] {
        let path = format!("{ext_dir}\\_locales\\{loc}\\messages.json");
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        // 找 "key" 键, 再在其后取 "message" 值
        let needle = format!("\"{key}\"");
        if let Some(i) = text.find(&needle) {
            let tail = &text[i..];
            if let Some(mi) = tail.find("\"message\"") {
                let name = json_string(&tail[mi..], "message");
                if !name.is_empty() {
                    return name;
                }
            }
        }
    }
    raw.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_name_version() {
        let mf = r#"{
  "manifest_version": 3,
  "name": "AdBlock \u2014 最佳拦截",
  "version": "1.2.10",
  "short_name": "AB"
}"#;
        assert_eq!(json_string(mf, "name"), "AdBlock — 最佳拦截");
        assert_eq!(json_string(mf, "version"), "1.2.10");
        assert_eq!(json_string(mf, "short_name"), "AB");
        assert_eq!(json_string(mf, "missing"), "");
        // "name" 不应命中 "short_name"
        let only_short = r#"{"short_name": "X", "version": "1.0"}"#;
        assert_eq!(json_string(only_short, "name"), "");
    }

    #[test]
    fn version_sort_key() {
        assert!(version_key("2.0.1") > version_key("1.9.99"));
        assert!(version_key("1.10.0") > version_key("1.9.0"));
        assert!(version_key("not-a-version").is_empty());
    }
}
