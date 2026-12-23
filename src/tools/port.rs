//! port — TCP 端口连通性测试

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// 探测 TCP 端口, 返回 (逐地址结果行, 是否被取消)
pub fn probe(
    host: &str,
    port: u16,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(String),
) -> Result<(Vec<String>, bool), String> {
    let addrs = match (host, port).to_socket_addrs() {
        Ok(a) => a.collect::<Vec<_>>(),
        Err(e) => return Err(format!("解析 “{host}” 失败: {e}")),
    };
    if addrs.is_empty() {
        return Err(format!("“{host}” 未解析到任何地址"));
    }
    let mut lines = Vec::new();
    let total = addrs.len();
    let mut cancelled = false;
    for (idx, addr) in addrs.into_iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            cancelled = true;
            lines.push("已取消 (保留部分结果)".into());
            break;
        }
        progress(format!("探测 {}/{total} 个地址 ({addr})", idx + 1));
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
    Ok((lines, cancelled))
}
