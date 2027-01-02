//! 新增功能服务（plan.md §12）：硬件信息中心与系统诊断中心。
//!
//! 红线：
//! - 只读取真实接口数据；不可获取项明确标记“未获取到”，绝不虚构数值；
//! - 健康评分由可解释规则计算（`health_score`：严重 -15 / 警告 -5，其余 0 分）；
//! - 诊断只读，绝不修改任何系统设置。

use crate::core::events::{DiagnosticItem, DiagnosticLevel, HardwareRow};
use crate::core::settings::UserPreferences;
use std::sync::atomic::{AtomicBool, Ordering};

fn row(
    group: &str,
    item: impl Into<String>,
    value: impl Into<String>,
    available: bool,
) -> HardwareRow {
    HardwareRow {
        group: group.to_string(),
        item: item.into(),
        value: value.into(),
        available,
    }
}

fn reg_value(rows: &mut Vec<HardwareRow>, group: &str, path: &str, name: &str, label: &str) {
    match crate::tools::reg::browse(path) {
        Ok(view) => {
            if let Some((_, _, data)) = view
                .values
                .iter()
                .find(|(n, _, _)| n.eq_ignore_ascii_case(name))
            {
                rows.push(row(group, label, data.clone(), true));
            } else {
                rows.push(row(group, label, "未获取到（注册表无此项）", false));
            }
        }
        Err(e) => rows.push(row(
            group,
            label,
            format!("未获取到（读取失败: {e}）"),
            false,
        )),
    }
}

/// 解析 reg 的 QWORD 渲染文本 "0x00000000DEADBEEF (123456)" 取十进制部分
fn parse_qword_text(s: &str) -> Option<u64> {
    let start = s.find('(')?;
    let end = s.find(')')?;
    if end <= start + 1 {
        return None;
    }
    s[start + 1..end].trim().parse::<u64>().ok()
}

/// 采集硬件信息（在后台任务线程调用；接口不可用时逐项标注）
pub fn hardware_info() -> Vec<HardwareRow> {
    let mut rows: Vec<HardwareRow> = Vec::new();

    // —— 系统与处理器/内存（复用 sysinfo 一手采集）——
    for (k, v) in crate::tools::sysinfo::collect() {
        let group = match k.as_str() {
            "处理器" | "CPU 架构" => "处理器",
            "内存" | "提交内存" | "虚拟内存" => "内存",
            _ => "系统",
        };
        rows.push(row(group, k, v, true));
    }
    if let Some((total, avail, _load)) = crate::tools::sysinfo::memory_status() {
        rows.push(row(
            "内存",
            "物理内存总量",
            crate::util::human_size(total),
            true,
        ));
        rows.push(row(
            "内存",
            "物理内存可用",
            crate::util::human_size(avail),
            true,
        ));
    } else {
        rows.push(row(
            "内存",
            "物理内存",
            "未获取到（GlobalMemoryStatusEx 失败）",
            false,
        ));
    }

    // —— 主板与 BIOS（HARDWARE\\DESCRIPTION\\System\\BIOS）——
    let bios_path = r"HKEY_LOCAL_MACHINE\HARDWARE\DESCRIPTION\System\BIOS";
    for (name, label) in [
        ("SystemManufacturer", "系统厂商"),
        ("SystemProductName", "系统型号"),
        ("BaseBoardManufacturer", "主板厂商"),
        ("BaseBoardProduct", "主板型号"),
        ("BIOSVersion", "BIOS 版本"),
        ("BIOSReleaseDate", "BIOS 日期"),
        ("SystemVersion", "系统版本"),
    ] {
        reg_value(&mut rows, "主板与 BIOS", bios_path, name, label);
    }

    // —— 显卡（显示适配器类键 DriverDesc / HardwareInformation.qwMemorySize）——
    let gpu_root = r"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    match crate::tools::reg::browse(gpu_root) {
        Ok(root) => {
            let mut gpu_idx = 0usize;
            for sub in &root.subkeys {
                if sub.eq_ignore_ascii_case("Properties") {
                    continue;
                }
                let path = format!("{gpu_root}\\{sub}");
                let view = match crate::tools::reg::browse(&path) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                let get = |n: &str| -> Option<String> {
                    view.values
                        .iter()
                        .find(|(x, _, _)| x.eq_ignore_ascii_case(n))
                        .map(|(_, _, d)| d.clone())
                };
                let Some(desc) = get("DriverDesc") else {
                    continue;
                };
                gpu_idx += 1;
                let provider = get("ProviderName").unwrap_or_default();
                let model = if provider.is_empty() {
                    desc.clone()
                } else {
                    format!("{desc}（{provider}）")
                };
                rows.push(row("显卡", format!("GPU {gpu_idx}"), model, true));
                match get("HardwareInformation.qwMemorySize").and_then(|s| parse_qword_text(&s)) {
                    Some(bytes) if bytes > 0 => rows.push(row(
                        "显卡",
                        format!("GPU {gpu_idx} 显存"),
                        crate::util::human_size(bytes),
                        true,
                    )),
                    _ => rows.push(row(
                        "显卡",
                        format!("GPU {gpu_idx} 显存"),
                        "未获取到（注册表未提供）",
                        false,
                    )),
                }
            }
            if gpu_idx == 0 {
                rows.push(row("显卡", "GPU", "未获取到（未枚举到显示适配器）", false));
            }
        }
        Err(e) => rows.push(row(
            "显卡",
            "GPU",
            format!("未获取到（读取失败: {e}）"),
            false,
        )),
    }

    // —— 存储：逻辑驱动器真实数据；物理型号/SMART 未接入时明确标注 ——
    for r in crate::tools::disk::collect() {
        if r.len() >= 7 {
            let avail = r[5] != "-";
            rows.push(row(
                "逻辑驱动器",
                r[0].clone(),
                format!(
                    "{} · 文件系统 {} · 卷标 {} · 总容量 {} · 可用 {} · 已用 {}",
                    r[1], r[2], r[3], r[4], r[5], r[6]
                ),
                avail,
            ));
        }
    }
    rows.push(row(
        "物理磁盘",
        "型号与健康（SMART）",
        "未获取到（当前版本未接入物理设备 IOCTL/SMART 接口）",
        false,
    ));

    // —— 显示器 ——
    let monitors = crate::tools::shot::monitors();
    if monitors.is_empty() {
        rows.push(row("显示器", "显示器", "未获取到（枚举为空）", false));
    } else {
        for (i, m) in monitors.iter().enumerate() {
            let w = m.rect.right - m.rect.left;
            let h = m.rect.bottom - m.rect.top;
            rows.push(row(
                "显示器",
                format!("显示器 {}", i + 1),
                format!(
                    "{}（{}×{}，{}）",
                    m.device,
                    w,
                    h,
                    if m.primary {
                        "主显示器"
                    } else {
                        "扩展显示器"
                    }
                ),
                true,
            ));
        }
    }

    // —— 电池（桌面机通常无电池，明确标注）——
    #[cfg(windows)]
    {
        let mut collector = crate::tools::perf::Collector::new();
        let b = collector.battery();
        if b.present {
            if let (Some(design), Some(full)) = (b.design_mwh, b.full_mwh) {
                rows.push(row("电池", "设计容量", format!("{} mWh", design), true));
                rows.push(row("电池", "满充容量", format!("{} mWh", full), true));
            } else {
                rows.push(row("电池", "容量", "未获取到（电池 IOCTL 不可用）", false));
            }
            if let Some(cycles) = b.cycles {
                rows.push(row("电池", "循环次数", cycles.to_string(), true));
            }
            if let Some(health) = b.health {
                rows.push(row("电池", "健康度", format!("{health:.0}%"), true));
            }
        } else {
            rows.push(row(
                "电池",
                "电池",
                "未检测到电池（桌面机或接口不可用）",
                false,
            ));
        }
    }

    rows
}

fn item(
    category: &str,
    name: impl Into<String>,
    level: DiagnosticLevel,
    result: impl Into<String>,
    basis: impl Into<String>,
    suggestion: impl Into<String>,
) -> DiagnosticItem {
    DiagnosticItem {
        category: category.to_string(),
        name: name.into(),
        level,
        result: result.into(),
        basis: basis.into(),
        suggestion: suggestion.into(),
    }
}

/// 执行只读诊断（后台任务调用；cancel 置位时返回已完成的检查项）
pub fn run_diagnostics(
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(String),
    prefs: &UserPreferences,
) -> Vec<DiagnosticItem> {
    let mut prefs = prefs.clone();
    prefs.normalized();
    let mut items: Vec<DiagnosticItem> = Vec::new();
    let cancelled = || cancel.load(Ordering::SeqCst);
    if cancelled() {
        return items;
    }

    // —— 系统 ——
    progress("检查系统…".into());
    let sys = crate::tools::sysinfo::collect();
    let os_line = sys
        .iter()
        .find(|(k, _)| k == "操作系统")
        .map(|(_, v)| v.clone())
        .unwrap_or_else(|| "未知".into());
    items.push(item(
        "系统",
        "操作系统",
        DiagnosticLevel::Info,
        os_line.clone(),
        "sysinfo::collect（RtlGetVersion + 注册表 CurrentVersion）",
        "—",
    ));
    let up_secs = crate::tools::sysinfo::uptime_secs();
    let up_days = up_secs / 86400;
    if up_days > prefs.uptime_warn_days as u64 {
        items.push(item(
            "系统",
            "运行时间",
            DiagnosticLevel::Warn,
            format!("已运行 {} 天", up_days),
            format!("GetTickCount64 = {} 秒", up_secs),
            "长时间未重启可能累积驱动/更新残留，建议择机重启一次。",
        ));
    } else {
        items.push(item(
            "系统",
            "运行时间",
            DiagnosticLevel::Pass,
            crate::util::human_uptime(up_secs),
            format!("GetTickCount64 = {} 秒", up_secs),
            "—",
        ));
    }
    if cancelled() {
        return items;
    }

    // —— 内存 ——
    progress("检查内存…".into());
    match crate::tools::sysinfo::memory_status() {
        Some((total, avail, load)) => {
            let crit = (prefs.mem_warn_pct + 10).min(99);
            let (level, suggestion) = if load > crit {
                (
                    DiagnosticLevel::Critical,
                    format!("内存已用超过 {crit}%，请关闭不必要的程序或考虑扩容。"),
                )
            } else if load > prefs.mem_warn_pct {
                (
                    DiagnosticLevel::Warn,
                    format!(
                        "内存占用高于 {}%，留意大内存进程（性能页 Top10）。",
                        prefs.mem_warn_pct
                    ),
                )
            } else {
                (DiagnosticLevel::Pass, "—".to_string())
            };
            items.push(item(
                "硬件",
                "物理内存占用",
                level,
                format!(
                    "已用 {}%（{} / {}）",
                    load,
                    crate::util::human_size(total - avail),
                    crate::util::human_size(total)
                ),
                "GlobalMemoryStatusEx.dwMemoryLoad",
                suggestion,
            ));
        }
        None => items.push(item(
            "硬件",
            "物理内存占用",
            DiagnosticLevel::Unknown,
            "未获取到",
            "GlobalMemoryStatusEx 失败",
            "重启后重试；持续失败请查看运行日志。",
        )),
    }
    if cancelled() {
        return items;
    }

    // —— 存储（剩余空间规则）——
    progress("检查存储空间…".into());
    for r in crate::tools::disk::collect() {
        if cancelled() {
            return items;
        }
        if r.len() < 7 || r[5] == "-" || r[6] == "-" {
            continue;
        }
        let used_pct: f64 = r[6].trim_end_matches('%').parse().unwrap_or(0.0);
        let free_pct = 100.0 - used_pct;
        let warn_pct = prefs.disk_low_warn_pct as f64;
        let crit_pct = (prefs.disk_low_warn_pct / 2).max(1) as f64;
        let (level, suggestion) = if free_pct < crit_pct {
            (
                DiagnosticLevel::Critical,
                format!("剩余空间低于 {crit_pct:.0}%，请立即清理大文件（可用磁盘占用分析定位）。"),
            )
        } else if free_pct < warn_pct {
            (
                DiagnosticLevel::Warn,
                format!("剩余空间低于 {warn_pct:.0}%，建议清理无用大文件或迁移数据。"),
            )
        } else {
            (DiagnosticLevel::Pass, "—".to_string())
        };
        items.push(item(
            "存储",
            format!("{} 可用空间", r[0]),
            level,
            format!("剩余 {:.1}%（可用 {} / 总容量 {}）", free_pct, r[5], r[4]),
            "GetDiskFreeSpaceExW 总计/可用",
            suggestion,
        ));
    }
    if cancelled() {
        return items;
    }

    // —— 网络 ——
    progress("检查网络…".into());
    if cancelled() {
        return items;
    }
    match crate::tools::net::collect_adapters() {
        Ok(adapters) => {
            let connected = adapters
                .iter()
                .any(|r| r.len() > 3 && r[3] == "已连接" && r[2] != "回环");
            if connected {
                items.push(item(
                    "网络",
                    "网络连接",
                    DiagnosticLevel::Pass,
                    "至少一个非回环网卡处于已连接状态",
                    "GetAdaptersAddresses 接口状态",
                    "—",
                ));
            } else {
                items.push(item(
                    "网络",
                    "网络连接",
                    DiagnosticLevel::Warn,
                    "未发现处于已连接状态的非回环网卡",
                    "GetAdaptersAddresses 接口状态",
                    "检查网线/Wi-Fi 连接与网卡驱动；离线时本项不代表故障。",
                ));
            }
        }
        Err(e) => items.push(item(
            "网络",
            "网络连接",
            DiagnosticLevel::Unknown,
            "未获取到",
            format!("GetAdaptersAddresses 失败: {e}"),
            "稍后重试。",
        )),
    }
    if cancelled() {
        return items;
    }
    match crate::tools::dns::query("example.com", crate::platform::windows::ffi::DNS_TYPE_A) {
        Ok(records) if !records.is_empty() => items.push(item(
            "网络",
            "DNS 解析",
            DiagnosticLevel::Pass,
            format!("example.com 解析成功（{} 条记录）", records.len()),
            "DnsQuery_W（绕过缓存）TYPE=A",
            "—",
        )),
        Ok(_) => items.push(item(
            "网络",
            "DNS 解析",
            DiagnosticLevel::Warn,
            "example.com 返回空结果",
            "DnsQuery_W（绕过缓存）TYPE=A",
            "检查 DNS 服务器设置或网络连通性。",
        )),
        Err(e) => items.push(item(
            "网络",
            "DNS 解析",
            DiagnosticLevel::Unknown,
            "解析失败（可能是离线环境）",
            format!("DnsQuery_W 失败: {e}"),
            "联网后重试；离线时本项为未知，不扣分。",
        )),
    }
    if cancelled() {
        return items;
    }

    // —— 启动项 ——
    progress("检查启动项…".into());
    if cancelled() {
        return items;
    }
    let startup_items = crate::tools::startup::collect();
    let enabled_count = startup_items
        .iter()
        .filter(|i| i.enabled && i.cat != crate::tools::startup::Cat::Ext)
        .count();
    if enabled_count > 25 {
        items.push(item(
            "启动",
            "自启项数量",
            DiagnosticLevel::Warn,
            format!("{} 个已启用自启项", enabled_count),
            "startup::collect 枚举结果（不含浏览器扩展）",
            "到启动项页审查不必要的自启项，过多的自启会拖慢开机登录。",
        ));
    } else {
        items.push(item(
            "启动",
            "自启项数量",
            DiagnosticLevel::Pass,
            format!("{} 个已启用自启项", enabled_count),
            "startup::collect 枚举结果（不含浏览器扩展）",
            "—",
        ));
    }
    if cancelled() {
        return items;
    }

    // —— 关键服务与安全 ——
    progress("检查关键服务…".into());
    if cancelled() {
        return items;
    }
    match crate::tools::svc::collect_services(None) {
        Ok(services) => {
            for (svc_name, label) in [
                ("WinDefend", "Microsoft Defender 防病毒"),
                ("MpsSvc", "Windows Defender 防火墙"),
                ("Dhcp", "DHCP 客户端"),
            ] {
                match services.iter().find(|s| s.name == svc_name) {
                    Some(s) if s.state == "运行中" => items.push(item(
                        "安全",
                        label,
                        DiagnosticLevel::Pass,
                        format!("服务 {} 运行中", svc_name),
                        "SCM EnumServicesStatus",
                        "—",
                    )),
                    Some(s) => items.push(item(
                        "安全",
                        label,
                        DiagnosticLevel::Warn,
                        format!("服务 {} 当前状态: {}", svc_name, s.state),
                        "SCM EnumServicesStatus",
                        "确认是否被第三方安全软件接管；未接管时请到服务管理页处理。",
                    )),
                    None => items.push(item(
                        "安全",
                        label,
                        DiagnosticLevel::Unknown,
                        "未枚举到该服务",
                        "SCM EnumServicesStatus",
                        "系统版本或角色可能不提供此服务。",
                    )),
                }
            }
        }
        Err(e) => items.push(item(
            "安全",
            "关键服务",
            DiagnosticLevel::Unknown,
            "未获取到",
            format!("枚举服务失败: {e}"),
            "稍后重试。",
        )),
    }

    if cancelled() {
        return items;
    }

    // —— 电池健康 ——
    #[cfg(windows)]
    {
        if cancelled() {
            return items;
        }
        let mut collector = crate::tools::perf::Collector::new();
        let b = collector.battery();
        if b.present {
            match b.health {
                Some(h) if h < 50.0 => items.push(item(
                    "硬件",
                    "电池健康度",
                    DiagnosticLevel::Critical,
                    format!(
                        "健康度 {h:.0}%（满充 {} mWh / 设计 {} mWh）",
                        b.full_mwh.unwrap_or(0),
                        b.design_mwh.unwrap_or(0)
                    ),
                    "电池 IOCTL（BATTERY_QUERY_INFORMATION）",
                    "电池已显著老化，建议更换或联系厂商检测。",
                )),
                Some(h) if h < 70.0 => items.push(item(
                    "硬件",
                    "电池健康度",
                    DiagnosticLevel::Warn,
                    format!(
                        "健康度 {h:.0}%（满充 {} mWh / 设计 {} mWh）",
                        b.full_mwh.unwrap_or(0),
                        b.design_mwh.unwrap_or(0)
                    ),
                    "电池 IOCTL（BATTERY_QUERY_INFORMATION）",
                    "电池健康度偏低，留意续航衰减。",
                )),
                Some(h) => items.push(item(
                    "硬件",
                    "电池健康度",
                    DiagnosticLevel::Pass,
                    format!("健康度 {h:.0}%"),
                    "电池 IOCTL（BATTERY_QUERY_INFORMATION）",
                    "—",
                )),
                None => items.push(item(
                    "硬件",
                    "电池健康度",
                    DiagnosticLevel::Unknown,
                    "未获取到（IOCTL 不可用）",
                    "电池 IOCTL 失败",
                    "—",
                )),
            }
        }
    }

    if cancelled() {
        return items;
    }

    // —— 权限姿态 ——
    items.push(item(
        "安全",
        "运行权限",
        DiagnosticLevel::Info,
        if crate::tools::admin::is_elevated() {
            "当前以管理员权限运行"
        } else {
            "当前以标准权限运行（推荐的默认姿态）"
        },
        "OpenProcessToken + TokenElevation（asInvoker 策略）",
        "—",
    ));

    if cancelled() {
        return items;
    }
    items
}

/// 健康评分（可解释规则，plan.md §12.2）：100 分起评，严重 -15 / 警告 -5，其余不扣；
/// 返回 (分数, 逐项扣分说明行)。未知项不扣分（不可获取不等于故障）。
pub fn health_score(items: &[DiagnosticItem]) -> (i32, Vec<String>) {
    let mut score: i32 = 100;
    let mut lines: Vec<String> = Vec::new();
    for it in items {
        let d = it.level.deduction();
        if d > 0 {
            score -= d;
            lines.push(format!(
                "{}「{}」{} -{} 分：{}",
                it.category,
                it.name,
                it.level.label(),
                d,
                it.result
            ));
        }
    }
    if score < 0 {
        score = 0;
    }
    if lines.is_empty() {
        lines.push("无扣分项：全部检查通过或未知（未知不扣分）。".to_string());
    }
    (score, lines)
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn level_class(level: DiagnosticLevel) -> &'static str {
    match level {
        DiagnosticLevel::Pass => "pass",
        DiagnosticLevel::Info => "info",
        DiagnosticLevel::Warn => "warn",
        DiagnosticLevel::Critical => "crit",
        DiagnosticLevel::Unknown => "unknown",
    }
}

/// 导出诊断报告（HTML，单文件；只读数据快照）
pub fn export_report_html(items: &[DiagnosticItem]) -> String {
    let (score, deduction_lines) = health_score(items);
    let now = crate::util::local_time_string(crate::util::unix_now());
    let mut rows = String::new();
    for it in items {
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td class=\"{}\">{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            html_escape(&it.category),
            html_escape(&it.name),
            level_class(it.level),
            it.level.label(),
            html_escape(&it.result),
            html_escape(&it.basis),
            html_escape(&it.suggestion),
        ));
    }
    let deductions = deduction_lines
        .iter()
        .map(|l| format!("<li>{}</li>", html_escape(l)))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "<!DOCTYPE html>\n<html lang=\"zh-CN\"><head><meta charset=\"utf-8\">\
         <title>ToolRS 系统诊断报告</title><style>\
         body{{font-family:'Microsoft YaHei',sans-serif;margin:32px;color:#242424}}\
         table{{border-collapse:collapse;width:100%}}th,td{{border:1px solid #d0d7de;padding:6px 10px;text-align:left;font-size:14px}}\
         th{{background:#f0f3f7}}.pass{{color:#107c10}}.warn{{color:#9d5d00}}.crit{{color:#c42b1c}}\
         .unknown,.info{{color:#616161}}</style></head><body>\
         <h1>ToolRS 系统诊断报告</h1><p>生成时间：{now}　健康评分：<strong>{score}</strong> / 100</p>\
         <h2>评分说明</h2><ul>{deductions}</ul>\
         <h2>检查明细</h2><table><tr><th>类别</th><th>项目</th><th>级别</th><th>结果</th><th>检测依据</th><th>建议</th></tr>\n{rows}</table>\
         <p style=\"color:#616161\">本报告由 ToolRS 2.0 生成，仅包含只读检测数据，未修改任何系统设置。</p>\
         </body></html>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_cancelled_run_returns_before_starting_checks() {
        let cancel = AtomicBool::new(true);
        let prefs = UserPreferences::default();
        let mut progress_called = false;
        let items = run_diagnostics(
            &cancel,
            &mut |_| progress_called = true,
            &prefs,
        );
        assert!(items.is_empty());
        assert!(!progress_called);
    }

    #[test]
    fn score_rules() {
        let items = vec![
            item("系统", "A", DiagnosticLevel::Pass, "ok", "b", "s"),
            item("系统", "B", DiagnosticLevel::Warn, "w", "b", "s"),
            item("系统", "C", DiagnosticLevel::Critical, "c", "b", "s"),
            item("系统", "D", DiagnosticLevel::Unknown, "u", "b", "s"),
        ];
        let (score, lines) = health_score(&items);
        assert_eq!(score, 100 - 5 - 15);
        assert_eq!(lines.len(), 2);
    }

    #[test]
    fn score_no_deduction_note() {
        let items = vec![item("系统", "A", DiagnosticLevel::Pass, "ok", "b", "s")];
        let (score, lines) = health_score(&items);
        assert_eq!(score, 100);
        assert_eq!(lines.len(), 1);
    }

    #[test]
    fn html_escapes_and_contains_score() {
        let items = vec![item(
            "系统",
            "<script>",
            DiagnosticLevel::Warn,
            "a & b",
            "b",
            "s",
        )];
        let html = export_report_html(&items);
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("95"));
    }
}
