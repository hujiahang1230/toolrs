//! toolrs — Windows 平台工具集
//!
//! 单文件多子命令的 CLI 工具集合，零第三方依赖，
//! 所有 Win32 接口在 `ffi` 模块中手工声明。

mod ffi;
mod png;
mod tools;
mod util;

use std::io::Write;

const HELP: &str = r#"
toolrs — Windows 平台工具集
================================================================
用法: toolrs <命令> [参数...]

系统
  sysinfo                 系统概况：OS 版本 / CPU / 内存 / 运行时间
  disk                    逻辑驱动器与磁盘空间
  env [过滤词]            环境变量列表
  whoami                  当前用户名 / SID
  hosts                   查看 hosts 文件

进程与服务
  ps                      进程列表 (按内存排序)
  ps kill <PID>           结束进程
  svc list [过滤词]       服务列表
  svc query <服务名>      查询服务状态
  svc start <服务名>      启动服务 (需管理员)
  svc stop <服务名>       停止服务 (需管理员)

网络
  net                     网卡 / IP 地址 / MAC
  netstat                 TCP 连接表 (含进程归属)
  port <主机> <端口>      TCP 端口连通性测试

截图
  shot                    全屏截图 (虚拟屏幕, 覆盖所有显示器)
  shot active             活动窗口    shot region  交互式框选
  shot screen <n>         第n个显示器  shot list    显示器列表
  shot <x> <y> <w> <h>   指定区域
  选项: -o <文件> -d <秒> --bmp --clip --cursor     (toolrs help shot)

注册表与文件
  reg get <键> [值]       读取注册表值 (不带值名则列出全部)
  reg ls <键>             列出子键与值
  reg set <键> <值> <数据> [类型]
                          写入值，类型: sz|expand_sz|dword|qword|multi|binary
  reg del <键> [值]       删除值或键
  hash <文件> [文件...]   计算文件 SHA-256

  help                    显示本帮助
  help <命令>             显示某个命令的详情
================================================================
"#;

const HELP_REG: &str = r#"
reg — 注册表操作
================================================================
路径写法:  根键\子键\...\子键
           根键支持 HKLM / HKCU / HKCR / HKU / HKCC (或全称)

示例:
  toolrs reg get HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion ProductName
  toolrs reg get HKCU\Environment                     # 列出该键所有值
  toolrs reg ls HKLM\SOFTWARE\Microsoft\Windows
  toolrs reg set HKCU\Environment MY_VAR "hello" sz
  toolrs reg set HKLM\SOFTWARE\Test Port 8080 dword
  toolrs reg set HKCU\Env PATH2 "C:\a;C:\b" multi
  toolrs reg del HKCU\Environment MY_VAR             # 删除值
  toolrs reg del HKCU\Software\MyApp                 # 删除键 (需无子键)

说明: 始终以 64 位视图 (KEY_WOW64_64KEY) 访问；
      dword/qword 数据可写 0x 前缀十六进制或十进制。
================================================================
"#;

fn main() {
    // 控制台 UTF-8
    unsafe {
        ffi::SetConsoleOutputCP(65001);
        ffi::SetConsoleCP(65001);
    }
    // 确保 stdout 使用 UTF-8
    let _ = std::io::stdout().flush();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");

    match cmd {
        "help" | "-h" | "--help" => match args.get(1).map(String::as_str) {
            Some("reg") => print!("{HELP_REG}"),
            Some("ps") => println!("用法: toolrs ps  |  toolrs ps kill <PID>"),
            Some("svc") => println!(
                "用法: toolrs svc list [过滤词] | query <服务名> | start <服务名> | stop <服务名>"
            ),
            Some("port") => println!("用法: toolrs port <主机> <端口>  或  toolrs port <主机:端口>"),
            Some("hash") => println!("用法: toolrs hash <文件> [文件...]"),
            Some("shot") | Some("screenshot") => tools::shot::run(&["--help".into()]),
            Some(other) => println!("暂无 “{other}” 的专项帮助，请参考总帮助。\n{HELP}"),
            None => print!("{HELP}"),
        },
        "sysinfo" => tools::sysinfo::run(),
        "disk" => tools::disk::run(),
        "env" => tools::env::run(&args[1..]),
        "whoami" => tools::whoami::run(),
        "hosts" => tools::hosts::run(),
        "ps" => tools::ps::run(&args[1..]),
        "svc" => tools::svc::run(&args[1..]),
        "net" => tools::net::run(),
        "netstat" => tools::netstat::run(),
        "shot" | "screenshot" | "capture" => tools::shot::run(&args[1..]),
        "port" => tools::port::run(&args[1..]),
        "reg" => tools::reg::run(&args[1..]),
        "hash" => tools::hash::run(&args[1..]),
        other => {
            eprintln!("未知命令: {other}\n");
            print!("{HELP}");
            std::process::exit(2);
        }
    }
}
