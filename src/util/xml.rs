//! 小型、只读的 XML 文本提取辅助。
//!
//! 不引入 XML 依赖，也不把整个文档暴露给调用方：仅在需要时按本地标签名
//! 返回元素内部文本。支持命名空间前缀、属性、注释、CDATA 和处理指令。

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

pub(crate) fn has_element(xml: &str, wanted: &str) -> bool {
    let mut from = 0;
    while let Some((_, tag)) = next_xml_tag(xml, from) {
        from = tag.end;
        if !tag.closing && local_xml_name(tag.name) == wanted {
            return true;
        }
    }
    false
}

/// 返回元素内部文本；同名嵌套标签会按深度匹配，避免截断到第一个结束标签。
pub(crate) fn find_element<'a>(xml: &'a str, wanted: &str) -> Option<&'a str> {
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

fn numeric_entity(name: &str) -> Option<char> {
    let (radix, digits) =
        if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
            (16, hex)
        } else if let Some(decimal) = name.strip_prefix('#') {
            (10, decimal)
        } else {
            return None;
        };
    if digits.is_empty() {
        return None;
    }
    let value = u32::from_str_radix(digits, radix).ok()?;
    // XML 不允许 NUL、代理对或超出 Unicode 的数字引用。
    if value == 0 || (0xD800..=0xDFFF).contains(&value) {
        return None;
    }
    char::from_u32(value)
}

/// 解码 XML 的五个预定义实体及十进制/十六进制数字实体，只解码一次。
pub(crate) fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let entity = &rest[i..];
        let Some(end) = entity.find(';') else {
            out.push_str(entity);
            return out;
        };
        let name = &entity[1..end];
        let replacement = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => numeric_entity(name),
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

/// 将简单文本元素或单个 CDATA 元素转换为文本。嵌套标签/混合内容会拒绝，
/// 避免把 XML 标记误当成密码。正常实体在普通文本中解码；CDATA 内容保持原样。
pub(crate) fn text_content(raw: &str) -> Option<String> {
    if raw.contains('<') {
        let prefix = "<![CDATA[";
        let suffix = "]]>";
        if !raw.starts_with(prefix)
            || !raw.ends_with(suffix)
            || raw.len() < prefix.len() + suffix.len()
        {
            return None;
        }
        let content = &raw[prefix.len()..raw.len() - suffix.len()];
        if content.contains("]]>") || content.contains("<![CDATA[") {
            return None;
        }
        return Some(content.to_string());
    }
    Some(unescape(raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_namespaced_elements_and_decodes_entities_once() {
        let xml = r#"<root xmlns:w="urn:test"><w:sharedKey><w:keyMaterial>p&amp;ss&lt;&#x21;&#33;</w:keyMaterial></w:sharedKey></root>"#;
        let shared = find_element(xml, "sharedKey").unwrap();
        let raw = find_element(shared, "keyMaterial").unwrap();
        assert_eq!(text_content(raw).unwrap(), "p&ss<!!");
        assert_eq!(unescape("&amp;lt;"), "&lt;");
    }

    #[test]
    fn text_content_accepts_one_cdata_and_rejects_nested_markup() {
        assert_eq!(
            text_content("<![CDATA[p&ss<word>]]>").unwrap(),
            "p&ss<word>"
        );
        assert!(text_content("before<![CDATA[secret]]>").is_none());
        assert!(text_content("<b>secret</b>").is_none());
    }
}
