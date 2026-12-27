//! ping — ICMP 回显测试 (IcmpSendEcho, 仅 IPv4)

use crate::platform::windows::ffi;
use crate::util::{last_error, os_error};
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const ERROR_TIMEOUT: u32 = 1460;

struct IcmpHandle(ffi::HANDLE);

impl Drop for IcmpHandle {
    fn drop(&mut self) {
        unsafe {
            ffi::IcmpCloseHandle(self.0);
        }
    }
}

/// IPAddr 的数值表示必须与网络字节序的四个字节在内存中一致。
/// `from_ne_bytes` 在小端和大端主机上都满足这一点。
fn ipv4_ipaddr(octets: [u8; 4]) -> u32 {
    u32::from_ne_bytes(octets)
}

fn loss_stats(sent: u32, received: usize) -> (usize, f64) {
    let lost = (sent as usize).saturating_sub(received);
    let pct = if sent == 0 {
        0.0
    } else {
        lost as f64 * 100.0 / sent as f64
    };
    (lost, pct)
}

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
    // IcmpSendEcho 的 DestinationAddress 是 IPAddr（网络字节序内存表示）。
    let ip_net = ipv4_ipaddr(v4.ip().octets());

    let raw_handle = unsafe { ffi::IcmpCreateFile() };
    if raw_handle == ffi::INVALID_HANDLE_VALUE {
        return Err(format!("创建 ICMP 句柄失败: {}", last_error()));
    }
    let _handle = IcmpHandle(raw_handle);

    let payload = [0x61u8; 32]; // 'a' ×32
    let mut reply_buf = vec![0u8; 4096];
    let mut lines = Vec::new();
    lines.push(format!(
        "正在 Ping {host} [{ip_dotted}] 具有 32 字节的数据:"
    ));

    let mut rtts: Vec<u32> = Vec::new();
    let mut cancelled = false;
    let mut sent = 0u32;
    for i in 0..count {
        if cancel.load(Ordering::SeqCst) {
            cancelled = true;
            break;
        }
        progress(format!("Ping 第 {}/{} 次 ({ip_dotted})", i + 1, count));
        sent += 1;
        let st = unsafe {
            ffi::IcmpSendEcho(
                raw_handle,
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
            // 零返回值既可能是超时，也可能是 API 调用失败；必须立即读取错误。
            let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
            // IcmpSendEcho 超时也会返回 0，并把 ERROR_TIMEOUT (1460) 留在
            // last-error；其他非零错误才是调用失败，不应全部显示为超时。
            if code == 0 || code == ERROR_TIMEOUT {
                lines.push("    请求超时。".to_string());
            } else {
                lines.push(format!("    请求失败: {}", os_error(code)));
            }
        } else {
            // ReplyBuffer 只保证字节对齐为 1，不能直接建立结构体引用。
            let echo = unsafe {
                std::ptr::read_unaligned(reply_buf.as_ptr() as *const ffi::ICMP_ECHO_REPLY)
            };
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
                break;
            }
        }
    }
    if cancelled {
        lines.push("已取消 (保留部分结果)".into());
    }

    // 统计只计算实际发出的请求，取消前尚未发送的次数不能计为丢包。
    let (lost, loss_pct) = loss_stats(sent, rtts.len());
    lines.push(String::new());
    lines.push(format!(
        "{ip_dotted} 的统计信息: 已发送 = {sent}, 已接收 = {}, 丢失 = {lost} ({loss_pct:.0}% 丢失)",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipaddr_preserves_network_memory_bytes() {
        for octets in [[127, 0, 0, 1], [8, 8, 8, 8], [192, 168, 1, 7]] {
            assert_eq!(ipv4_ipaddr(octets).to_ne_bytes(), octets);
        }
    }

    #[test]
    fn cancelled_ping_does_not_count_unsent_requests_as_lost() {
        assert_eq!(loss_stats(0, 0), (0, 0.0));
        assert_eq!(loss_stats(2, 1), (1, 50.0));
        assert_eq!(loss_stats(4, 4), (0, 0.0));
    }
}
