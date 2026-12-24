//! netstat — TCP 连接表（IPv4 + IPv6），显示进程归属

use crate::platform::windows::ffi;
use crate::tools::ps;
use crate::util::*;

pub struct Conn {
    pub proto: &'static str,
    pub local: String,
    pub remote: String,
    pub state: String,
    pub pid: u32,
    pub name: String,
}

fn state_name(s: ffi::DWORD) -> &'static str {
    match s {
        ffi::MIB_TCP_STATE_CLOSED => "CLOSED",
        ffi::MIB_TCP_STATE_LISTEN => "LISTEN",
        ffi::MIB_TCP_STATE_SYN_SENT => "SYN_SENT",
        ffi::MIB_TCP_STATE_SYN_RCVD => "SYN_RCVD",
        ffi::MIB_TCP_STATE_ESTAB => "ESTABLISHED",
        ffi::MIB_TCP_STATE_FIN_WAIT1 => "FIN_WAIT1",
        ffi::MIB_TCP_STATE_FIN_WAIT2 => "FIN_WAIT2",
        ffi::MIB_TCP_STATE_CLOSE_WAIT => "CLOSE_WAIT",
        ffi::MIB_TCP_STATE_CLOSING => "CLOSING",
        ffi::MIB_TCP_STATE_LAST_ACK => "LAST_ACK",
        ffi::MIB_TCP_STATE_TIME_WAIT => "TIME_WAIT",
        ffi::MIB_TCP_STATE_DELETE_TCB => "DELETE_TCB",
        _ => "?",
    }
}

/// 收集 TCP 连接表 (LISTEN 排前)
pub fn collect() -> Result<Vec<Conn>, String> {
    let mut rows: Vec<Conn> = Vec::new();

    // —— IPv4 ——
    let mut size: ffi::DWORD = 0;
    unsafe { ffi::GetTcpTable2(std::ptr::null_mut(), &mut size, 0) };
    if size > 0 {
        let words = (size as usize + 3) / 4;
        let mut buf: Vec<u32> = vec![0; words];
        let mut sz = size;
        let ret4 = unsafe {
            ffi::GetTcpTable2(buf.as_mut_ptr() as *mut std::os::raw::c_void, &mut sz, 0)
        };
        if ret4 == 0 {
            let num = buf[0];
            let base = buf.as_ptr() as *const u8;
            for i in 0..num {
                let row = unsafe {
                    &*(base.add(4 + i as usize * std::mem::size_of::<ffi::MIB_TCPROW2>())
                        as *const ffi::MIB_TCPROW2)
                };
                rows.push(Conn {
                    proto: "TCP4",
                    local: format!(
                        "{}:{}",
                        ipv4_string(row.dwLocalAddr),
                        mib_port(row.dwLocalPort)
                    ),
                    remote: format!(
                        "{}:{}",
                        ipv4_string(row.dwRemoteAddr),
                        mib_port(row.dwRemotePort)
                    ),
                    state: state_name(row.dwState).into(),
                    pid: row.dwOwningPid,
                    name: String::new(),
                });
            }
        }
    }

    // —— IPv6 ——
    let mut size6: ffi::DWORD = 0;
    unsafe { ffi::GetTcp6Table2(std::ptr::null_mut(), &mut size6, 0) };
    if size6 > 0 {
        let words = (size6 as usize + 3) / 4;
        let mut buf: Vec<u32> = vec![0; words];
        let mut sz = size6;
        let ret6 = unsafe {
            ffi::GetTcp6Table2(buf.as_mut_ptr() as *mut std::os::raw::c_void, &mut sz, 0)
        };
        if ret6 == 0 {
            let num = buf[0];
            let base = buf.as_ptr() as *const u8;
            for i in 0..num {
                let row = unsafe {
                    &*(base.add(4 + i as usize * std::mem::size_of::<ffi::MIB_TCP6ROW2>())
                        as *const ffi::MIB_TCP6ROW2)
                };
                rows.push(Conn {
                    proto: "TCP6",
                    local: format!(
                        "[{}]:{}",
                        ipv6_string(&row.ucLocalAddr),
                        mib_port(row.dwLocalPort)
                    ),
                    remote: format!(
                        "[{}]:{}",
                        ipv6_string(&row.ucRemoteAddr),
                        mib_port(row.dwRemotePort)
                    ),
                    state: state_name(row.State).into(),
                    pid: row.dwOwningPid,
                    name: String::new(),
                });
            }
        }
    }

    // PID → 进程名
    let procs = ps::snapshot_processes();
    for r in &mut rows {
        r.name = if r.pid == 0 {
            "-".into()
        } else {
            procs
                .iter()
                .find(|p| p.pid == r.pid)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "?".into())
        };
    }

    rows.sort_by(|a, b| {
        let la = a.state == "LISTEN";
        let lb = b.state == "LISTEN";
        lb.cmp(&la)
            .then(a.local.cmp(&b.local))
            .then(a.remote.cmp(&b.remote))
    });
    Ok(rows)
}
