//! Windows 常用 CMD / PowerShell 指令速查页。
//!
//! 本页只提供参考和复制，不启动 shell，也不执行任何命令。

use crate::app_state::AppState;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card, page_scaffold::page_scaffold, search_box::search_box,
};
use crate::ui::theme::Palette;
use eframe::egui::{self, RichText, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shell {
    Cmd,
    PowerShell,
}

impl Shell {
    fn label(self) -> &'static str {
        match self {
            Shell::Cmd => "CMD",
            Shell::PowerShell => "PowerShell",
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct CommandEntry {
    category: &'static str,
    shell: Shell,
    name: &'static str,
    command: &'static str,
    description: &'static str,
    keywords: &'static str,
}

const fn entry(
    category: &'static str,
    shell: Shell,
    name: &'static str,
    command: &'static str,
    description: &'static str,
    keywords: &'static str,
) -> CommandEntry {
    CommandEntry {
        category,
        shell,
        name,
        command,
        description,
        keywords,
    }
}

static CATEGORIES: &[&str] = &[
    "文件与目录",
    "系统与进程",
    "网络",
    "磁盘与存储",
    "用户与权限",
    "注册表与配置",
    "系统信息",
];

static SHELL_FILTERS: &[(&str, Option<Shell>)] = &[
    ("全部", None),
    ("CMD", Some(Shell::Cmd)),
    ("PowerShell", Some(Shell::PowerShell)),
];

static COMMANDS: &[CommandEntry] = &[
    // 文件与目录
    entry(
        "文件与目录",
        Shell::Cmd,
        "dir",
        "dir",
        "列出当前目录的文件和子目录；可加 /s 递归显示。",
        "dir list directory 递归",
    ),
    entry(
        "文件与目录",
        Shell::Cmd,
        "cd",
        "cd",
        "显示或切换当前目录；cd .. 可返回上级目录。",
        "cd change directory 目录",
    ),
    entry(
        "文件与目录",
        Shell::Cmd,
        "copy",
        "copy",
        "复制文件；可指定源文件和目标目录。",
        "copy duplicate file 复制",
    ),
    entry(
        "文件与目录",
        Shell::Cmd,
        "robocopy",
        "robocopy",
        "复制或同步目录；/MIR 会删除目标多余文件，请谨慎使用。",
        "robocopy mirror sync directory 复制同步",
    ),
    entry(
        "文件与目录",
        Shell::Cmd,
        "del",
        "del",
        "删除文件；/s /q 可递归静默删除，请先确认目标。",
        "del delete remove file 删除",
    ),
    entry(
        "文件与目录",
        Shell::PowerShell,
        "Get-ChildItem",
        "Get-ChildItem",
        "列出文件和目录；-Recurse 可递归显示。",
        "gci ls directory files 文件",
    ),
    entry(
        "文件与目录",
        Shell::PowerShell,
        "Get-Content",
        "Get-Content",
        "读取文本文件内容；-Tail 可查看末尾行。",
        "cat type read file 读取",
    ),
    entry(
        "文件与目录",
        Shell::PowerShell,
        "Remove-Item",
        "Remove-Item",
        "删除文件或目录；-Recurse -Force 会递归或强制删除。",
        "ri del delete remove 删除",
    ),
    // 系统与进程
    entry(
        "系统与进程",
        Shell::Cmd,
        "tasklist",
        "tasklist",
        "列出当前 Windows 进程及 PID。",
        "tasklist process processes 进程",
    ),
    entry(
        "系统与进程",
        Shell::Cmd,
        "taskkill",
        "taskkill",
        "结束进程；/F 会强制终止，可能丢失未保存数据。",
        "taskkill kill process 进程结束",
    ),
    entry(
        "系统与进程",
        Shell::Cmd,
        "sc",
        "sc",
        "查询或配置服务；示例：sc query、sc start <服务名>。",
        "sc service 服务 控制",
    ),
    entry(
        "系统与进程",
        Shell::PowerShell,
        "Get-Process",
        "Get-Process",
        "列出当前进程及 CPU、内存等资源占用。",
        "ps get process 进程",
    ),
    entry(
        "系统与进程",
        Shell::PowerShell,
        "Stop-Process",
        "Stop-Process",
        "停止进程；会终止正在运行的进程，可能丢失数据。",
        "stop kill process 进程结束",
    ),
    entry(
        "系统与进程",
        Shell::PowerShell,
        "Get-Service",
        "Get-Service",
        "列出 Windows 服务及其运行状态。",
        "service services 服务",
    ),
    entry(
        "系统与进程",
        Shell::PowerShell,
        "Get-Command",
        "Get-Command",
        "列出当前 PowerShell 会话可用的命令。",
        "command commands cmdlet 帮助",
    ),
    // 网络
    entry(
        "网络",
        Shell::Cmd,
        "ipconfig",
        "ipconfig",
        "查看 IP 配置；/all 显示详细信息，/release /renew 可释放或续约。",
        "ipconfig network ip DNS",
    ),
    entry(
        "网络",
        Shell::Cmd,
        "ping",
        "ping",
        "测试主机连通性；常用 ping <主机>。",
        "ping network connectivity 连通",
    ),
    entry(
        "网络",
        Shell::Cmd,
        "netstat",
        "netstat",
        "查看 TCP/UDP 连接和监听端口。",
        "netstat network tcp udp port 端口",
    ),
    entry(
        "网络",
        Shell::Cmd,
        "tracert",
        "tracert",
        "跟踪数据包到目标主机经过的路由。",
        "tracert route network 路由",
    ),
    entry(
        "网络",
        Shell::Cmd,
        "nslookup",
        "nslookup",
        "查询 DNS 域名解析记录。",
        "nslookup dns domain 网络",
    ),
    entry(
        "网络",
        Shell::PowerShell,
        "Test-Connection",
        "Test-Connection",
        "PowerShell Ping 测试，用于检查主机连通性。",
        "ping test connection 网络",
    ),
    entry(
        "网络",
        Shell::PowerShell,
        "Resolve-DnsName",
        "Resolve-DnsName",
        "PowerShell DNS 查询，支持 A、AAAA、MX、TXT 等记录。",
        "dns resolve domain 网络",
    ),
    // 磁盘与存储
    entry(
        "磁盘与存储",
        Shell::Cmd,
        "chkdsk",
        "chkdsk",
        "检查磁盘；/f 会修复文件系统错误，使用中的卷请谨慎操作。",
        "chkdsk disk diskcheck 磁盘检查",
    ),
    entry(
        "磁盘与存储",
        Shell::Cmd,
        "diskpart",
        "diskpart",
        "磁盘分区交互式工具；分区或格式化操作可能破坏数据。",
        "diskpart disk partition 磁盘分区",
    ),
    entry(
        "磁盘与存储",
        Shell::PowerShell,
        "Get-PSDrive",
        "Get-PSDrive",
        "列出当前 PowerShell 会话可访问的驱动器。",
        "psdrive drive disk 驱动器",
    ),
    entry(
        "磁盘与存储",
        Shell::PowerShell,
        "Get-Disk",
        "Get-Disk",
        "列出物理磁盘的编号、类型和状态。",
        "disk physical disk 磁盘",
    ),
    entry(
        "磁盘与存储",
        Shell::PowerShell,
        "Get-Volume",
        "Get-Volume",
        "列出卷、文件系统、容量和可用空间。",
        "volume disk space 磁盘空间",
    ),
    // 用户与权限
    entry(
        "用户与权限",
        Shell::Cmd,
        "whoami",
        "whoami",
        "显示当前 Windows 用户；/groups 可查看所属用户组。",
        "whoami user groups 用户权限",
    ),
    entry(
        "用户与权限",
        Shell::Cmd,
        "runas",
        "runas",
        "以其他账户身份运行程序；可能提示输入凭据。",
        "runas admin elevation 提权",
    ),
    entry(
        "用户与权限",
        Shell::Cmd,
        "icacls",
        "icacls",
        "查看或修改文件、目录的访问控制列表；修改权限请谨慎。",
        "icacls acl permissions 权限",
    ),
    entry(
        "用户与权限",
        Shell::PowerShell,
        "Get-LocalUser",
        "Get-LocalUser",
        "列出本地用户账户（需要本地用户与组模块）。",
        "localuser user account 用户",
    ),
    entry(
        "用户与权限",
        Shell::PowerShell,
        "Get-Acl",
        "Get-Acl",
        "查看文件或注册表项的访问控制列表。",
        "acl permissions security 权限",
    ),
    // 注册表与配置
    entry(
        "注册表与配置",
        Shell::Cmd,
        "reg query",
        "reg query",
        "查询注册表项或注册表值。",
        "reg registry 注册表 查询",
    ),
    entry(
        "注册表与配置",
        Shell::Cmd,
        "reg add",
        "reg add",
        "添加或修改注册表值；写入 HKLM 通常需要管理员权限。",
        "reg add registry 注册表 修改",
    ),
    entry(
        "注册表与配置",
        Shell::Cmd,
        "schtasks",
        "schtasks",
        "查询或管理 Windows 计划任务。",
        "schtasks scheduled task 计划任务",
    ),
    entry(
        "注册表与配置",
        Shell::PowerShell,
        "Get-ItemProperty",
        "Get-ItemProperty",
        "读取文件、注册表等项目的属性。",
        "registry item property 注册表",
    ),
    entry(
        "注册表与配置",
        Shell::PowerShell,
        "Set-ItemProperty",
        "Set-ItemProperty",
        "修改注册表或文件属性；写入 HKLM 通常需要管理员权限。",
        "registry set property 注册表 修改",
    ),
    entry(
        "注册表与配置",
        Shell::PowerShell,
        "Get-ScheduledTask",
        "Get-ScheduledTask",
        "列出当前计算机的计划任务。",
        "scheduled task schtasks 计划任务",
    ),
    // 系统信息
    entry(
        "系统信息",
        Shell::Cmd,
        "systeminfo",
        "systeminfo",
        "查看操作系统、主机、内存和补丁信息。",
        "systeminfo system 信息",
    ),
    entry(
        "系统信息",
        Shell::Cmd,
        "hostname",
        "hostname",
        "显示当前计算机名称。",
        "hostname computer computername 主机名",
    ),
    entry(
        "系统信息",
        Shell::Cmd,
        "ver",
        "ver",
        "显示当前 Windows 版本信息。",
        "ver version windows 版本",
    ),
    entry(
        "系统信息",
        Shell::Cmd,
        "cls",
        "cls",
        "清除 CMD 窗口中的显示内容。",
        "cls clear screen 清屏",
    ),
    entry(
        "系统信息",
        Shell::Cmd,
        "echo",
        "echo",
        "输出文本，或显示/设置命令回显状态。",
        "echo output text 回显",
    ),
    entry(
        "系统信息",
        Shell::Cmd,
        "where",
        "where",
        "在 PATH 中查找可执行文件的位置。",
        "where which path executable 查找",
    ),
    entry(
        "系统信息",
        Shell::PowerShell,
        "Get-ComputerInfo",
        "Get-ComputerInfo",
        "获取计算机的综合软硬件信息。",
        "computerinfo system 信息",
    ),
    entry(
        "系统信息",
        Shell::PowerShell,
        "Get-Date",
        "Get-Date",
        "获取当前日期和时间。",
        "date time 时间 日期",
    ),
    entry(
        "系统信息",
        Shell::PowerShell,
        "Get-Help",
        "Get-Help",
        "查看命令、函数或模块的帮助信息。",
        "help man 帮助",
    ),
    entry(
        "系统信息",
        Shell::PowerShell,
        "Clear-Host",
        "Clear-Host",
        "清除 PowerShell 主机窗口的显示内容。",
        "clear host screen 清屏",
    ),
];

fn shell_filter(index: usize) -> Option<Shell> {
    SHELL_FILTERS
        .get(index)
        .and_then(|(_, shell)| *shell)
}

fn category_filter(index: usize) -> Option<&'static str> {
    if index == 0 {
        None
    } else {
        CATEGORIES.get(index - 1).copied()
    }
}

fn shell_label(index: usize) -> &'static str {
    SHELL_FILTERS
        .get(index)
        .map(|(label, _)| *label)
        .unwrap_or("全部")
}

fn category_label(index: usize) -> &'static str {
    if index == 0 {
        "全部分类"
    } else {
        CATEGORIES
            .get(index - 1)
            .copied()
            .unwrap_or("全部分类")
    }
}

fn visible_commands(
    query: &str,
    shell_index: usize,
    category_index: usize,
) -> Vec<&'static CommandEntry> {
    let query = query.trim().to_lowercase();
    let wanted_shell = shell_filter(shell_index);
    let wanted_category = category_filter(category_index);
    COMMANDS
        .iter()
        .filter(|entry| {
            if let Some(shell) = wanted_shell {
                if entry.shell != shell {
                    return false;
                }
            }
            if let Some(category) = wanted_category {
                if entry.category != category {
                    return false;
                }
            }
            if query.is_empty() {
                return true;
            }
            [
                entry.name,
                entry.command,
                entry.description,
                entry.category,
                entry.shell.label(),
                entry.keywords,
            ]
            .iter()
            .any(|text| text.to_lowercase().contains(&query))
        })
        .collect()
}

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    page_scaffold(
        ui,
        "常用指令",
        "Windows CMD / PowerShell 常用命令速查；仅展示和复制，不会执行命令。",
        |ui| {
            ui.horizontal_wrapped(|ui| {
                search_box(ui, &mut state.commands_filter, "搜索命令、说明或关键词");
                egui::ComboBox::from_id_salt("windows_command_shell")
                    .selected_text(shell_label(state.commands_shell))
                    .show_ui(ui, |ui| {
                        for (index, (label, _)) in SHELL_FILTERS.iter().enumerate() {
                            ui.selectable_value(&mut state.commands_shell, index, *label);
                        }
                    });
                egui::ComboBox::from_id_salt("windows_command_category")
                    .selected_text(category_label(state.commands_category))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut state.commands_category, 0, "全部分类");
                        for (index, category) in CATEGORIES.iter().enumerate() {
                            ui.selectable_value(&mut state.commands_category, index + 1, *category);
                        }
                    });
            });

            let visible = visible_commands(
                &state.commands_filter,
                state.commands_shell,
                state.commands_category,
            );
            ui.label(format!(
                "共 {} 条命令，当前显示 {} 条。",
                COMMANDS.len(),
                visible.len()
            ));
            ui.label("仅用于参考和复制，不会执行命令；涉及删除、分区或权限修改的操作请先谨慎确认。");
            ui.add_space(8.0);

            let mut copy_requested: Option<&'static str> = None;
            card(ui, palette, |ui| {
                if visible.is_empty() {
                    ui.label("没有匹配的命令，请调整搜索或筛选条件。");
                } else {
                    for (index, entry) in visible.iter().copied().enumerate() {
                        if index > 0 {
                            ui.separator();
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(entry.category)
                                    .small()
                                    .color(palette.text_secondary),
                            );
                            ui.label(
                                RichText::new(entry.shell.label())
                                    .small()
                                    .color(palette.accent),
                            );
                            ui.label(RichText::new(entry.name).strong());
                            if ui.button("复制命令").with_mouse().clicked() {
                                copy_requested = Some(entry.command);
                            }
                        });
                        ui.add(egui::Label::new(entry.command).wrap());
                        ui.label(entry.description);
                    }
                }
            });

            if let Some(command) = copy_requested {
                match crate::platform::windows::clipboard::set_text(command) {
                    Ok(()) => state.notify_success("已复制命令到系统剪贴板"),
                    Err(error) => state.notify_error(format!("复制命令失败：{error}")),
                }
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_both_shells_and_every_category() {
        assert!(COMMANDS.len() >= 40);
        assert!(COMMANDS.iter().any(|entry| entry.shell == Shell::Cmd));
        assert!(COMMANDS
            .iter()
            .any(|entry| entry.shell == Shell::PowerShell));
        for category in CATEGORIES {
            assert!(
                COMMANDS.iter().any(|entry| entry.category == *category),
                "missing category {category}"
            );
        }
    }

    #[test]
    fn filters_by_shell_category_and_search_text() {
        let cmd = visible_commands("", 1, 0);
        assert!(!cmd.is_empty());
        assert!(cmd.iter().all(|entry| entry.shell == Shell::Cmd));

        let powershell = visible_commands("", 2, 0);
        assert!(!powershell.is_empty());
        assert!(powershell
            .iter()
            .all(|entry| entry.shell == Shell::PowerShell));

        let files = visible_commands("", 0, 1);
        assert!(!files.is_empty());
        assert!(files
            .iter()
            .all(|entry| entry.category == "文件与目录"));

        let ping = visible_commands("PING", 0, 0);
        assert!(ping.iter().any(|entry| entry.command == "ping"));
        assert!(visible_commands("no-such-command", 0, 0).is_empty());
    }

    #[test]
    fn invalid_filter_indices_are_safe_and_show_all() {
        assert_eq!(visible_commands("", 99, 99).len(), COMMANDS.len());
        assert_eq!(shell_label(99), "全部");
        assert_eq!(category_label(99), "全部分类");
    }
}
