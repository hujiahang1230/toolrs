//! port — TCP 端口连通性测试

use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// 探测 TCP 端口，返回逐地址的结果行
pub fn probe(host: &str, port: u16) -> Result<Vec<String>, String> {
    let addrs = match (host, port).to_socket_addrs() {
        Ok(a) => a.collect::<Vec<_>>(),
        Err(e) => return Err(format!("解析 “{host}” 失败: {e}")),
    };
    if addrs.is_empty() {
        return Err(format!("“{host}” 未解析到任何地址"));
    }
    let mut lines = Vec::new();
    for addr in addrs {
        let start = std::time::Instant::now();
        match TcpStream::connect_timeout(&addr, Duration::from_secs(3)) {
            Ok(_) => {
                let ms = start.elapsed().as_secs_f64() * 1000.0;
                lines.push(format!("✓ {host}:{port} ({addr})  可连接  {ms:.1} ms"));
            }
            Err(e) => {
                let ms = start.elapsed().as_secs_f64() * 1000.0;
                lines.push(format!("✗ {host}:{port} ({addr})  {e}  ({ms:.1} ms)"));
            }
        }
    }
    Ok(lines)
}
