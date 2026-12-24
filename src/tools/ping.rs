//! ping — ICMP 回显测试 (IcmpSendEcho, 仅 IPv4)

use crate::platform::windows::ffi;
use crate::util::last_error;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Ping 主机 count 次 (超时 timeout_ms 毫秒)。
/// 返回 (逐行结果, 是否被取消); 取消时保留已产生的部分结果。
pub fn ping(
    host: &str,
    count: u32,
    timeout_ms: u32,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(String),
) -> Result<(Vec<String>, bool), String> {
    if count == 0 || count > 10 {
        return Err("次数需在 1-10 之间".into());
    }
    // 解析为 IPv4
    let addrs: Vec<SocketAddr> = (host, 0u16)
        .to_socket_addrs()
        .map_err(|e| format!("无法解析 “{host}”: {e}"))?
        .collect();
    let v4 = addrs
        .iter()
        .find_map(|a| match a {
            SocketAddr::V4(v) => Some(*v),
            _ => None,
        })
        .ok_or_else(|| format!("“{host}” 没有 IPv4 地址 (Ping 仅支持 IPv4 目标)"))?;
    let ip_dotted = v4.ip().to_string();
    // IcmpSendEndian: DestinationAddress 为网络字节序 u32
    let ip_net = u32::from_be_bytes(v4.ip().octets());

    let h = unsafe { ffi::IcmpCreateFile() };
    if h == ffi::INVALID_HANDLE_VALUE {
        return Err(format!("创建 ICMP 句柄失败: {}", last_error()));
    }

    let payload = [0x61u8; 32]; // 'a' ×32
    let mut reply_buf = vec![0u8; 4096];
    let mut lines = Vec::new();
    lines.push(format!(
        "正在 Ping {host} [{ip_dotted}] 具有 32 字节的数据:"
    ));

    let mut rtts: Vec<u32> = Vec::new();
    let mut cancelled = false;
    for i in 0..count {
        if cancel.load(Ordering::SeqCst) {
            cancelled = true;
            break;
        }
        progress(format!("Ping 第 {}/{} 次 ({ip_dotted})", i + 1, count));
        let st = unsafe {
            ffi::IcmpSendEcho(
                h,
                ip_net,
                payload.as_ptr() as *const _,
                payload.len() as u16,
                std::ptr::null_mut(),
                reply_buf.as_mut_ptr() as *mut _,
                reply_buf.len() as ffi::DWORD,
                timeout_ms,
            )
        };
        if st == 0 {
            lines.push("    请求超时。".to_string());
        } else {
            let echo = unsafe { &*(reply_buf.as_ptr() as *const ffi::ICMP_ECHO_REPLY) };
            if echo.Status == ffi::IP_SUCCESS {
                lines.push(format!(
                    "    来自 {ip_dotted} 的回复: 字节=32 时间={}ms",
                    echo.RoundTripTime
                ));
                rtts.push(echo.RoundTripTime);
            } else {
                lines.push(format!(
                    "    来自 {ip_dotted} 的回复: 失败 (状态码 {})",
                    echo.Status
                ));
            }
        }
        if i + 1 < count {
            // 1s 间隔拆成 100ms 片, 取消可即时响应
            let deadline = Instant::now() + Duration::from_millis(1000);
            while Instant::now() < deadline {
                if cancel.load(Ordering::SeqCst) {
                    cancelled = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            if cancelled {
                lines.push("已取消 (保留部分结果)".into());
                break;
            }
        }
    }
    unsafe { ffi::IcmpCloseHandle(h) };

    // 统计
    let lost = count as usize - rtts.len();
    let loss_pct = lost as f64 * 100.0 / count as f64;
    lines.push(String::new());
    lines.push(format!(
        "{ip_dotted} 的统计信息: 已发送 = {count}, 已接收 = {}, 丢失 = {lost} ({loss_pct:.0}% 丢失)",
        rtts.len()
    ));
    if !rtts.is_empty() {
        let min = rtts.iter().copied().min().unwrap();
        let max = rtts.iter().copied().max().unwrap();
        let avg = rtts.iter().sum::<u32>() / rtts.len() as u32;
        lines.push(format!(
            "往返行程的估计时间(毫秒): 最短 = {min}, 平均 = {avg}, 最长 = {max}"
        ));
    }
    Ok((lines, cancelled))
}
