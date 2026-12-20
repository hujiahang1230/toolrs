//! net — 网卡与 IP 地址

use crate::ffi;
use crate::util::*;

pub fn run() {
    // 第一次调用获取所需缓冲区大小
    let mut size: ffi::ULONG = 0;
    let ret = unsafe {
        ffi::GetAdaptersAddresses(
            ffi::AF_UNSPEC,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if ret != ffi::ERROR_BUFFER_OVERFLOW || size == 0 {
        fail(&format!("获取网卡信息失败 (代码 {ret})"));
    }
    // 按 8 字节对齐分配
    let words = (size as usize + 7) / 8;
    let mut buf: Vec<u64> = vec![0; words];
    let mut size2: ffi::ULONG = size;
    let ret = unsafe {
        ffi::GetAdaptersAddresses(
            ffi::AF_UNSPEC,
            0,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut ffi::IP_ADAPTER_ADDRESSES,
            &mut size2,
        )
    };
    if ret != 0 {
        fail(&format!("获取网卡信息失败 (代码 {ret})"));
    }

    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut cur = unsafe { &*(buf.as_ptr() as *const ffi::IP_ADAPTER_ADDRESSES) };
    loop {
        let friendly = unsafe { wstr(cur.FriendlyName) };
        let desc = unsafe { wstr(cur.Description) };
        let name = if friendly.is_empty() { desc.clone() } else { friendly };
        let mac = if cur.PhysicalAddressLength > 0 {
            let len = (cur.PhysicalAddressLength as usize).min(8);
            cur.PhysicalAddress[..len]
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join(":")
        } else {
            "-".into()
        };
        let iftype = match cur.IfType {
            ffi::IF_TYPE_ETHERNET_CSMACD => "以太网",
            ffi::IF_TYPE_IEEE80211 => "Wi-Fi",
            ffi::IF_TYPE_SOFTWARE_LOOPBACK => "回环",
            ffi::IF_TYPE_TUNNEL => "隧道",
            _ => "其他",
        };
        let status = match cur.OperStatus {
            ffi::IfOperStatusUp => "↑ 已连接",
            ffi::IfOperStatusDown => "↓ 断开",
            ffi::IfOperStatusTesting => "测试",
            ffi::IfOperStatusDormant => "休眠",
            ffi::IfOperStatusNotPresent => "不存在",
            ffi::IfOperStatusLowerLayerDown => "底层断开",
            _ => "?",
        };
        let dhcp = if cur.Flags & ffi::IP_ADAPTER_DHCP_ENABLED != 0 {
            "DHCP"
        } else {
            "静态"
        };

        // 单播地址列表
        let mut addrs: Vec<String> = Vec::new();
        if !cur.FirstUnicastAddress.is_null() {
            let mut ua = cur.FirstUnicastAddress;
            while !ua.is_null() {
                let u = unsafe { &*ua };
                let sa = u.Address;
                if !sa.lpSockaddr.is_null() && sa.iSockaddrLength >= 2 {
                    let family = unsafe { *(sa.lpSockaddr as *const u16) };
                    let text = match family {
                        ffi::AF_INET if sa.iSockaddrLength >= 8 => {
                            let p = sa.lpSockaddr as *const u8;
                            let addr = u32::from_le_bytes([
                                unsafe { *p.add(4) },
                                unsafe { *p.add(5) },
                                unsafe { *p.add(6) },
                                unsafe { *p.add(7) },
                            ]);
                            let prefix = u.OnLinkPrefixLength;
                            if prefix > 0 && prefix <= 32 {
                                format!("{}/{}", ipv4_string(addr), prefix)
                            } else {
                                ipv4_string(addr)
                            }
                        }
                        ffi::AF_INET6 if sa.iSockaddrLength >= 24 => {
                            let p = sa.lpSockaddr as *const u8;
                            let mut a = [0u8; 16];
                            for (i, b) in a.iter_mut().enumerate() {
                                *b = unsafe { *p.add(4 + i) };
                            }
                            let mut s = ipv6_string(&a);
                            let prefix = u.OnLinkPrefixLength;
                            if prefix > 0 && prefix <= 128 {
                                s.push_str(&format!("/{prefix}"));
                            }
                            s
                        }
                        _ => String::new(),
                    };
                    if !text.is_empty() {
                        addrs.push(text);
                    }
                }
                ua = u.Next;
            }
        }

        rows.push(vec![
            if cur.IfIndex != 0 {
                cur.IfIndex.to_string()
            } else {
                cur.Ipv6IfIndex.to_string()
            },
            name,
            iftype.into(),
            status.into(),
            dhcp.into(),
            mac,
            cur.Mtu.to_string(),
            if addrs.is_empty() {
                "-".into()
            } else {
                addrs.join(", ")
            },
        ]);

        if cur.Next.is_null() {
            break;
        }
        cur = unsafe { &*cur.Next };
    }

    println!();
    println!("\x1b[1m== 网络适配器 ==\x1b[0m");
    print_table(
        &["Idx", "名称", "类型", "状态", "地址", "MAC", "MTU", "IP 地址"],
        &rows,
        &[0, 6],
    );
    println!();
}
