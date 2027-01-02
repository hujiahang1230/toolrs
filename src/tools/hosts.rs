//! hosts — Hosts 规则管理 (3.10)
//!
//! - **保留原始行与注释**: 解析只做标注, 渲染时原样输出 (除启停的 `#` 前缀)。
//! - 行首 `#` = 停用; 分组标题形如 `# [group:名称]` (不参与启停语义)。
//! - 写入需管理员 (页面按 2.2 置灰) + 写入成功后 `DnsFlushResolverCache`。
//! - 帮助页注明: Defender `HostsFileHijack` 规则可能拦截非标准写入。

use crate::platform::windows::ffi;
use std::path::PathBuf;

/// hosts 中的一行
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub raw: String,   // 原始整行 (渲染时优先使用)
    pub enabled: bool, // 是否未被行首 # 停用
    pub group: String, // 所属分组 (空 = 默认组)
    pub addr: String,  // IP (注释行为空)
    pub host: String,  // 主机名
    pub is_rule: bool, // 是否为 IP+host 规则行 (false = 纯注释/空行)
}

fn hosts_path() -> PathBuf {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let mut p = PathBuf::from(root);
    p.push("System32\\drivers\\etc\\hosts");
    p
}

/// 首 token 是否形如 IP (IPv4 含 `.` / IPv6 含 `:`; 且字符全在 hex+`.:` 内)
/// — 用于区分规则行与普通注释 (如 "# Copyright (c) Microsoft Corp.")
fn is_ip_token(tok: &str) -> bool {
    !tok.is_empty()
        && tok
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == '.' || c == ':')
        && (tok.contains('.') || tok.contains(':'))
}

/// 解析 hosts 文本 (纯函数): 保留 raw, 标注 enabled/group/addr/host
pub fn parse(text: &str) -> Vec<Entry> {
    let mut group = String::new();
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        // 分组标题: # [group:xxx]
        if let Some(rest) = trimmed.strip_prefix('#') {
            let r = rest.trim();
            if let Some(g) = r.strip_prefix("[group:").and_then(|s| s.strip_suffix(']')) {
                group = g.to_string();
                out.push(Entry {
                    raw: line.to_string(),
                    enabled: true, // 标题行不参与启停
                    group: group.clone(),
                    addr: String::new(),
                    host: String::new(),
                    is_rule: false,
                });
                continue;
            }
        }
        let is_rule = {
            let t = trimmed.trim_start_matches('#').trim();
            let first = t.split_whitespace().next().unwrap_or("");
            !t.is_empty()
                && t.split_whitespace().count() >= 2
                && !t.starts_with(';')
                && is_ip_token(first)
        };
        if is_rule {
            let no_hash = trimmed.trim_start_matches('#').trim();
            let mut parts = no_hash.split_whitespace();
            let addr = parts.next().unwrap_or("").to_string();
            let host = parts.next().unwrap_or("").to_string();
            out.push(Entry {
                raw: line.to_string(),
                enabled: !trimmed.starts_with('#'),
                group: group.clone(),
                addr,
                host,
                is_rule: true,
            });
        } else {
            // 注释/空行: enabled 语义对非规则行无意义, 记原样
            out.push(Entry {
                raw: line.to_string(),
                enabled: true,
                group: group.clone(),
                addr: String::new(),
                host: String::new(),
                is_rule: false,
            });
        }
    }
    out
}

/// 渲染回文本 (纯函数): 规则行按 enabled 加/去行首 `#`, 其余原样保留
pub fn render(entries: &[Entry]) -> String {
    let mut out = String::new();
    for (i, e) in entries.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if !e.is_rule {
            out.push_str(&e.raw);
            continue;
        }
        let body = e.raw.trim_start();
        let body = body.trim_start_matches('#');
        let body = body.trim_start();
        if e.enabled {
            out.push_str(body);
        } else if e.raw.trim_start().starts_with('#') {
            out.push_str(&e.raw); // 原样保留 (含 "# " 等原始间距 — 往返一致)
        } else {
            out.push('#');
            out.push_str(body);
        }
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// 切换某条规则的启停 (纯函数返回新列表)
pub fn toggle(entries: &[Entry], index: usize) -> Vec<Entry> {
    let mut v = entries.to_vec();
    if let Some(e) = v.get_mut(index) {
        if e.is_rule {
            e.enabled = !e.enabled;
        }
    }
    v
}

/// 读取系统 hosts
pub fn read_hosts() -> Result<String, String> {
    let p = hosts_path();
    std::fs::read_to_string(&p).map_err(|e| format!("读取 {} 失败: {e}", p.display()))
}

/// 写入系统 hosts + 刷新 DNS 解析缓存 (需管理员)
pub fn save_hosts(text: &str) -> Result<(), String> {
    let p = hosts_path();
    crate::core::atomic_write::write(&p, text.as_bytes())
        .map_err(|e| format!("写入 {} 失败: {e}", p.display()))?;
    if unsafe { ffi::DnsFlushResolverCache() } == 0 {
        return Err(format!(
            "hosts 文件已写入，但 DNS 缓存刷新失败: {}",
            crate::util::last_error()
        ));
    }
    crate::tools::log::info("Hosts 规则已保存, DNS 缓存已刷新");
    Ok(())
}

/// 当前进程是否可写 hosts (提权检测的便捷封装)
pub fn can_write() -> bool {
    crate::tools::admin::is_elevated()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r"# Copyright (c) Microsoft Corp.
# [group:开发]
127.0.0.1 localhost
#10.0.0.5 old-staging
# 192.168.1.10 router.local
";

    #[test]
    fn parse_preserves_and_classifies() {
        let e = parse(SAMPLE);
        assert_eq!(e.len(), 5); // 5 行: 版权/分组/localhost/#10/# 192
        assert!(!e[0].is_rule); // 版权注释
        assert!(e[1].raw.contains("[group:开发]"));
        assert_eq!(e[1].group, "开发");
        // 127.0.0.1 localhost
        assert!(e[2].is_rule && e[2].enabled);
        assert_eq!(e[2].addr, "127.0.0.1");
        assert_eq!(e[2].host, "localhost");
        assert_eq!(e[2].group, "开发"); // 继承分组
                                        // #10.0.0.5 old-staging → 停用
        assert!(e[3].is_rule && !e[3].enabled);
        assert_eq!(e[3].host, "old-staging");
        // "# 192.168.1.10 router.local" (# 后有空格) → 也是停用规则
        assert!(e[4].is_rule && !e[4].enabled);
    }

    #[test]
    fn render_roundtrip_and_toggle() {
        let mut e = parse(SAMPLE);
        // 原样渲染 = 原文 (规范换行)
        let text = render(&e);
        assert_eq!(text, SAMPLE); // SAMPLE 已以 \n 结尾
                                  // 启用旧条目
        e = toggle(&e, 3);
        assert!(e[3].enabled);
        let text = render(&e);
        assert!(text.contains("10.0.0.5 old-staging"));
        assert!(!text.contains("#10.0.0.5"));
        // 停用 localhost
        e = toggle(&e, 3); // 恢复
        e = toggle(&e, 2);
        let text = render(&e);
        assert!(text.contains("#127.0.0.1 localhost"));
        // 非规则行不受影响
        assert!(text.contains("# Copyright (c) Microsoft Corp."));
        assert!(text.contains("# [group:开发]"));
    }

    #[test]
    fn toggle_out_of_range_safe() {
        let e = parse("1.2.3.4 x\n");
        let v = toggle(&e, 99);
        assert_eq!(v, e);
    }

    #[test]
    fn last_error_shape() {
        // 仅确保 API 可用 (Linux 下返回空串或平台错误, 不 panic)
        let _ = crate::util::last_error();
    }
}
