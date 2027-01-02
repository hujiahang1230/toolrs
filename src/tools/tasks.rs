//! tasks — 计划任务 (登录/启动触发) 枚举与启用/禁用
//!
//! 状态读取: TaskCache 注册表不含启用位, Task Scheduler 在任务 XML 的
//! `<Settings>` 段内写入 `<Enabled>false</Enabled>` 表示禁用 (触发器上的
//! Enabled 是另一回事)。文件位于 `System32\Tasks`, 通常为 UTF-16 BOM。
//! 启用/禁用/删除通过 `schtasks.exe` 完成 (参数与语言环境无关)。

use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct TaskInfo {
    /// `\文件夹\任务名` (schtasks /tn 参数格式)
    pub path: String,
    pub name: String,
    pub author: String,
    /// "登录" / "启动" / "登录/启动"
    pub trigger: String,
    pub enabled: bool,
}

/// 枚举含登录/启动触发器的任务 (best-effort, 无权限的子树跳过)
pub fn collect() -> Vec<TaskInfo> {
    let Some(root) = tasks_root() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    walk(&root, &root, &mut out, 0);
    out
}

fn tasks_root() -> Option<String> {
    std::env::var("SystemRoot")
        .ok()
        .map(|r| format!("{r}\\System32\\Tasks"))
}

fn walk(root: &str, dir: &str, out: &mut Vec<TaskInfo>, depth: usize) {
    if depth > 24 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let path_str = path.to_string_lossy().to_string();
        if path.is_dir() {
            walk(root, &path_str, out, depth + 1);
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let xml = decode_task_bytes(&bytes);
        let Some(trigger) = trigger_of(&xml) else {
            continue; // 非登录/启动触发 — 不属于开机自启范畴
        };
        let rel = path_str
            .strip_prefix(root)
            .unwrap_or(&path_str)
            .trim_start_matches('\\');
        if rel.is_empty() {
            continue;
        }
        out.push(TaskInfo {
            path: format!("\\{rel}"),
            name: entry.file_name().to_string_lossy().to_string(),
            author: author_of(&xml),
            trigger,
            enabled: settings_enabled(&xml),
        });
    }
}

/// 解码任务文件: UTF-16 BOM / UTF-8 (含 BOM) 均可
pub(crate) fn decode_task_bytes(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        let body = if bytes.len() >= 3 && &bytes[..3] == b"\xEF\xBB\xBF" {
            &bytes[3..]
        } else {
            bytes
        };
        String::from_utf8_lossy(body).into_owned()
    }
}

/// 极简 XML 标签解析，只处理任务 XML 需要的标签结构。
/// 不引入 XML 依赖，同时兼容空白、属性、命名空间前缀和自闭合标签。
#[derive(Clone, Copy)]
struct XmlTag<'a> {
    name: &'a str,
    end: usize,
    closing: bool,
    self_closing: bool,
}

fn is_xml_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b':' | b'-' | b'.')
}

fn parse_xml_tag(xml: &str, open: usize) -> Option<XmlTag<'_>> {
    let bytes = xml.as_bytes();
    if open >= bytes.len() || bytes[open] != b'<' {
        return None;
    }
    let mut i = open + 1;
    let closing = if i < bytes.len() && bytes[i] == b'/' {
        i += 1;
        true
    } else {
        false
    };
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let name_start = i;
    while i < bytes.len() && is_xml_name_byte(bytes[i]) {
        i += 1;
    }
    if i == name_start {
        return None;
    }
    let name = &xml[name_start..i];
    let mut quote = 0u8;
    while i < bytes.len() {
        let b = bytes[i];
        if quote != 0 {
            if b == quote {
                quote = 0;
            }
        } else {
            match b {
                b'\'' | b'"' => quote = b,
                b'>' => {
                    let mut j = i;
                    while j > open && bytes[j - 1].is_ascii_whitespace() {
                        j -= 1;
                    }
                    let self_closing = j > open && bytes[j - 1] == b'/';
                    return Some(XmlTag {
                        name,
                        end: i + 1,
                        closing,
                        self_closing,
                    });
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn next_xml_tag(xml: &str, from: usize) -> Option<(usize, XmlTag<'_>)> {
    let mut pos = from;
    while pos < xml.len() {
        let open = pos + xml[pos..].find('<')?;
        let rest = &xml[open..];
        // 注释、CDATA、处理指令中的标签不是真实 XML 元素，必须跳过。
        if rest.starts_with("<!--") {
            let end = rest.find("-->")?;
            pos = open + end + 3;
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            let end = rest.find("]]>")?;
            pos = open + end + 3;
            continue;
        }
        if rest.starts_with("<?") {
            let end = rest.find("?>")?;
            pos = open + end + 2;
            continue;
        }
        if rest.starts_with("<!") {
            let end = rest.find('>')?;
            pos = open + end + 1;
            continue;
        }
        if let Some(tag) = parse_xml_tag(xml, open) {
            return Some((open, tag));
        }
        pos = open + 1;
    }
    None
}

fn local_xml_name(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// 返回元素内部文本；同名嵌套标签会按深度匹配，避免截断到第一个结束标签。
fn find_xml_element<'a>(xml: &'a str, wanted: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some((_, tag)) = next_xml_tag(xml, from) {
        from = tag.end;
        if tag.closing || tag.self_closing || local_xml_name(tag.name) != wanted {
            continue;
        }
        let content_start = tag.end;
        let mut depth = 1usize;
        let mut scan = content_start;
        while let Some((close_open, inner)) = next_xml_tag(xml, scan) {
            scan = inner.end;
            if local_xml_name(inner.name) != wanted {
                continue;
            }
            if inner.closing {
                depth -= 1;
                if depth == 0 {
                    return Some(&xml[content_start..close_open]);
                }
            } else if !inner.self_closing {
                depth += 1;
            }
        }
        return None;
    }
    None
}

fn has_xml_element(xml: &str, wanted: &str) -> bool {
    let mut from = 0;
    while let Some((_, tag)) = next_xml_tag(xml, from) {
        from = tag.end;
        if !tag.closing && local_xml_name(tag.name) == wanted {
            return true;
        }
    }
    false
}

/// 任务整体是否启用: 仅看 `<Settings>` 内的 `<Enabled>` (缺省 = 启用)
pub(crate) fn settings_enabled(xml: &str) -> bool {
    let Some(settings) = find_xml_element(xml, "Settings") else {
        return true;
    };
    let Some(enabled) = find_xml_element(settings, "Enabled") else {
        return true;
    };
    !enabled.trim().eq_ignore_ascii_case("false")
}

/// 登录/启动触发器 → Some(标签); 其他任务 → None
pub(crate) fn trigger_of(xml: &str) -> Option<String> {
    // 只在真正的 Triggers 段内识别，避免注释或其它字段造成误判。
    let triggers = find_xml_element(xml, "Triggers")?;
    let logon = has_xml_element(triggers, "LogonTrigger")
        || has_xml_element(triggers, "LogonOrBootTrigger");
    let boot =
        has_xml_element(triggers, "BootTrigger") || has_xml_element(triggers, "LogonOrBootTrigger");
    match (logon, boot) {
        (true, true) => Some("登录/启动".into()),
        (true, false) => Some("登录".into()),
        (false, true) => Some("启动".into()),
        _ => None,
    }
}

pub(crate) fn author_of(xml: &str) -> String {
    let raw = find_xml_element(xml, "Author").unwrap_or("").trim();
    unescape_xml(raw)
}

fn unescape_xml(s: &str) -> String {
    // 单次扫描，避免 &amp;lt; 被连续替换成 < 的二次解码。
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let entity = &rest[i..];
        let Some(end) = entity.find(';') else {
            out.push_str(entity);
            return out;
        };
        let replacement = match &entity[1..end] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => None,
        };
        if let Some(c) = replacement {
            out.push(c);
        } else {
            out.push_str(&entity[..=end]);
        }
        rest = &entity[end + 1..];
    }
    out.push_str(rest);
    out
}

/// 启用/禁用任务 (schtasks /change)
pub fn set_enabled(path: &str, enable: bool) -> Result<(), String> {
    run(&[
        "/change",
        "/tn",
        path,
        if enable { "/enable" } else { "/disable" },
    ])
}

/// 删除任务 (schtasks /delete /f)
pub fn delete(path: &str) -> Result<(), String> {
    run(&["/delete", "/tn", path, "/f"])
}

fn run(args: &[&str]) -> Result<(), String> {
    let mut cmd = Command::new("schtasks.exe");
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("启动 schtasks.exe 失败: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "schtasks 退出码 {} (受保护的系统任务或需要管理员权限)",
            out.status.code().unwrap_or(-1)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISABLED: &str = r#"<?xml version="1.0"?>
<Task xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><Enabled>true</Enabled></LogonTrigger></Triggers>
  <Settings><Enabled>false</Enabled><IdleSettings/></Settings>
</Task>"#;

    const ENABLED_TRIGGER_OFF: &str = r#"<Task><Triggers><BootTrigger><Enabled>false</Enabled>
</BootTrigger></Triggers><Settings><AllowHardTerminate>true</AllowHardTerminate></Settings></Task>"#;

    const NO_SETTINGS: &str = r#"<Task><Triggers><LogonTrigger/></Triggers></Task>"#;

    #[test]
    fn task_settings_enabled() {
        assert!(!settings_enabled(DISABLED), "Settings 内 false → 禁用");
        assert!(
            settings_enabled(ENABLED_TRIGGER_OFF),
            "仅触发器上的 false 不算禁用"
        );
        assert!(settings_enabled(NO_SETTINGS), "无 Settings → 启用");
        assert!(settings_enabled(
            "<Settings><Enabled>true</Enabled></Settings>"
        ));
    }

    #[test]
    fn task_trigger_detection() {
        assert_eq!(trigger_of(DISABLED).as_deref(), Some("登录"));
        assert_eq!(
            trigger_of("<Task><Triggers><BootTrigger/></Triggers></Task>").as_deref(),
            Some("启动")
        );
        assert_eq!(
            trigger_of("<Task><Triggers><TimeTrigger/></Triggers></Task>"),
            None,
            "纯定时任务不算开机自启"
        );
        assert_eq!(
            trigger_of("<Task><Triggers><LogonOrBootTrigger/></Triggers></Task>").as_deref(),
            Some("登录/启动")
        );
    }

    #[test]
    fn task_xml_handles_namespaces_whitespace_and_comments() {
        let xml = r#"<Task xmlns:t="urn:test"><t:Triggers><!-- <t:BootTrigger/> --><t:LogonTrigger description="1 > 0" /></t:Triggers><t:Settings><t:Enabled> false </t:Enabled></t:Settings><t:Author>A &amp;lt; B</t:Author></Task>"#;
        assert!(!settings_enabled(xml));
        assert_eq!(trigger_of(xml).as_deref(), Some("登录"));
        assert_eq!(author_of(xml), "A &lt; B");

        let commented =
            r#"<Task><Triggers><!-- <LogonTrigger/> --><TimeTrigger/></Triggers></Task>"#;
        assert_eq!(trigger_of(commented), None);
    }

    #[test]
    fn task_bytes_decode() {
        let text = "<Task>登录任务✓</Task>";
        let mut utf16 = vec![0xFF, 0xFE];
        for u in text.encode_utf16() {
            utf16.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(decode_task_bytes(&utf16), text);
        assert_eq!(decode_task_bytes(text.as_bytes()), text);
        assert_eq!(
            decode_task_bytes(&[0xEF, 0xBB, 0xBF, b'a', b'b'],),
            "ab",
            "UTF-8 BOM 剥离"
        );
    }
}
