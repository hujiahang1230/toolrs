//! port — TCP 端口连通性测试

use crate::util::*;
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

pub fn run(args: &[String]) {
    // 支持: toolrs port <host> <port>   或   toolrs port <host:port>
    let (host, port_str) = match args.len() {
        2 => (args[0].clone(), args[1].clone()),
        1 => {
            let (h, p) = args[0]
                .rsplit_once(':')
                .unwrap_or_else(|| fail("用法: toolrs port <主机> <端口>  或  toolrs port <主机:端口>"));
            (h.to_string(), p.to_string())
        }
        _ => fail("用法: toolrs port <主机> <端口>  或  toolrs port <主机:端口>"),
    };
    let port: u16 = port_str
        .parse()
        .unwrap_or_else(|_| fail(&format!("无效端口: {port_str}")));

    let addrs = match (host.as_str(), port).to_socket_addrs() {
        Ok(a) => a.collect::<Vec<_>>(),
        Err(e) => fail(&format!("解析 “{host}” 失败: {e}")),
    };
    if addrs.is_empty() {
        fail(&format!("“{host}” 未解析到任何地址"));
    }

    println!();
    let mut ok_any = false;
    for addr in addrs {
        let start = std::time::Instant::now();
        match TcpStream::connect_timeout(&addr, Duration::from_secs(3)) {
            Ok(_) => {
                let ms = start.elapsed().as_secs_f64() * 1000.0;
                println!(
                    "  \x1b[32m✓\x1b[0m {host}:{port} ({addr})  可连接  {ms:.1} ms"
                );
                ok_any = true;
            }
            Err(e) => {
                let ms = start.elapsed().as_secs_f64() * 1000.0;
                println!("  \x1b[31m✗\x1b[0m {host}:{port} ({addr})  {e}  ({ms:.1} ms)");
            }
        }
    }
    println!();
    if !ok_any {
        std::process::exit(1);
    }
}
