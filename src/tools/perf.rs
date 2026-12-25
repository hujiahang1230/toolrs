//! perf — 实时性能采集 (v0.3 4.4) + 电池信息 (4.5 并入)
//!
//! 分层: 纯计算 (差分百分比/速率/Top10 排序/健康度) 与 Win32 采集分离,
//! 前者可单测; 采集层 (Collector) 由页面持有:
//! - CPU 总 = GetSystemTimes 差分 (KernelTime 含 Idle)
//! - 分核 = NtQuerySystemInformation(SystemProcessorPerformanceInformation=8)
//!   (待真机实测; 失败时页面显示"不可用", 不影响总量)
//! - 内存 = GlobalMemoryStatusEx + GetPerformanceInfo (句柄/进程计数)
//! - 网络 = GetIfTable2 汇总 Up 接口 In/OutOctets 差分
//! - 磁盘 = PDH 英文计数器 \PhysicalDisk(_Total)\Disk {Read,Write} Bytes/sec
//!   生命周期由页面负责: 显示时 PdhOpenQueryW 一次 → 每秒 Collect →
//!   隐藏/关窗 PdhCloseQuery (不反复开关, 防句柄/内存增长)
//! - 进程 Top10 = 两快照 GetProcessTimes 差分 ÷ 时长 ÷ 核数 (工作线程)
//! - 电池 = GetSystemPowerStatus + IOCTL_BATTERY_QUERY_INFORMATION
//!   (SetupDi 枚举电池设备; 失败降级为仅系统电源状态)

use std::collections::{HashMap, VecDeque};

pub const HISTORY_LEN: usize = 60; // 环形缓冲: 60 点 × 1s

// =====================================================================
// 纯计算层 (跨平台可测)
// =====================================================================

/// 一次采样 (速率均为每秒字节数; 非法/首样为 0)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub cpu: f64, // %
    pub mem: f64, // % (已用物理内存)
    pub down_bps: f64,
    pub up_bps: f64,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
    pub disk_ok: bool, // 本次 PDH 读数是否有效
}

/// 60 点环形缓冲 (VecDeque, 最旧在头)
#[derive(Debug)]
pub struct History {
    buf: VecDeque<Sample>,
}

impl Default for History {
    fn default() -> Self {
        Self::new()
    }
}

impl History {
    pub fn new() -> Self {
        Self {
            buf: VecDeque::with_capacity(HISTORY_LEN),
        }
    }
    pub fn push(&mut self, s: Sample) {
        if self.buf.len() >= HISTORY_LEN {
            self.buf.pop_front();
        }
        self.buf.push_back(s);
    }
    /// 最旧 → 最新
    pub fn iter(&self) -> impl Iterator<Item = &Sample> {
        self.buf.iter()
    }
    /// 清空历史（性能页“清空图表”）
    pub fn clear(&mut self) {
        self.buf.clear();
    }
}

/// (idle, kernel, user) 均为 100ns 时间型计数; kernel 含 idle。
/// busy = (Δkernel − Δidle) + Δuser; 任一计数回退 (重置) → 0。
pub fn busy_pct(prev: (u64, u64, u64), cur: (u64, u64, u64)) -> f64 {
    if cur.0 < prev.0 || cur.1 < prev.1 || cur.2 < prev.2 {
        return 0.0;
    }
    let idle_d = (cur.0 - prev.0) as f64;
    let kernel_d = (cur.1 - prev.1) as f64;
    let user_d = (cur.2 - prev.2) as f64;
    let total = kernel_d + user_d;
    if total <= 0.0 {
        return 0.0;
    }
    let busy = (kernel_d - idle_d + user_d).max(0.0);
    (busy / total * 100.0).clamp(0.0, 100.0)
}

/// 逐核忙碌百分比 (prev/cur 等长优先; 长度不一致时按较短截断)
pub fn per_core_pct(prev: &[(u64, u64, u64)], cur: &[(u64, u64, u64)]) -> Vec<f64> {
    prev.iter()
        .zip(cur.iter())
        .map(|(&p, &c)| busy_pct(p, c))
        .collect()
}

/// 累计计数差分速率 (字节/秒); 计数回退或 dt 非法 → 0
pub fn rate_bps(prev: u64, cur: u64, dt_s: f64) -> f64 {
    if dt_s <= 0.0 || cur < prev {
        return 0.0;
    }
    (cur - prev) as f64 / dt_s
}

/// 已用内存百分比
pub fn mem_pct(used: u64, total: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    (used as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
}

/// 电池健康度 = 满充容量 / 设计容量; 任一为 0 → None (不可用)
pub fn health_pct(design_mwh: u32, full_mwh: u32) -> Option<f64> {
    if design_mwh == 0 || full_mwh == 0 {
        return None;
    }
    Some((full_mwh as f64 / design_mwh as f64 * 100.0).clamp(0.0, 100.0))
}

/// IOCTL 返回的未知循环次数哨兵
pub const BATTERY_UNKNOWN: u32 = u32::MAX;

/// 进程 CPU% = Δ(process kernel+user) ÷ Δwall ÷ 核数 × 100, 上限 100
pub fn proc_pct(prev100: u64, cur100: u64, dt100: u64, cores: usize) -> f64 {
    if dt100 == 0 || cores == 0 || cur100 < prev100 {
        return 0.0;
    }
    ((cur100 - prev100) as f64 / dt100 as f64 / cores as f64 * 100.0).clamp(0.0, 100.0)
}

/// 速率人读 (B/s, KB/s, MB/s, GB/s; 1024 进制, 1 位小数)
pub fn fmt_rate(bps: f64) -> String {
    if !bps.is_finite() || bps < 0.0 {
        return "—".into();
    }
    if bps < 1024.0 {
        return format!("{} B/s", bps as u64);
    }
    if bps < 1024.0 * 1024.0 {
        return format!("{:.1} KB/s", bps / 1024.0);
    }
    if bps < 1024.0 * 1024.0 * 1024.0 {
        return format!("{:.1} MB/s", bps / (1024.0 * 1024.0));
    }
    format!("{:.2} GB/s", bps / (1024.0 * 1024.0 * 1024.0))
}

/// 进程一快照: 名称/工作集来自 Toolhelp (复用 ps), 时间来自 GetProcessTimes
#[derive(Clone, Debug)]
pub struct ProcTime {
    pub name: String,
    pub ws: u64,
    /// kernel+user (100ns); None = 无权限打开
    pub time100ns: Option<u64>,
}

/// Top10 一行
#[derive(Clone, Debug)]
pub struct TopRow {
    pub pid: u32,
    pub name: String,
    pub ws: u64,
    /// None = 无基线或无权限 (denied 区分)
    pub cpu_pct: Option<f64>,
    pub denied: bool,
}

/// 两快照差分 → 按 CPU% 降序 Top 10 (无权限行排后, 以工作集中降序)
/// 仅统计两快照均出现的 pid (新进程下一周期再入榜)
pub fn top10(
    prev: &HashMap<u32, ProcTime>,
    cur: &HashMap<u32, ProcTime>,
    dt100: u64,
    cores: usize,
) -> Vec<TopRow> {
    let mut rows: Vec<TopRow> = Vec::new();
    for (pid, c) in cur.iter() {
        let Some(p) = prev.get(pid) else { continue };
        let denied = c.time100ns.is_none();
        let cpu_pct = match (p.time100ns, c.time100ns) {
            (Some(a), Some(b)) => Some(proc_pct(a, b, dt100, cores)),
            _ => None,
        };
        rows.push(TopRow {
            pid: *pid,
            name: c.name.clone(),
            ws: c.ws,
            cpu_pct,
            denied,
        });
    }
    rows.sort_by(|a, b| {
        b.cpu_pct
            .unwrap_or(-1.0)
            .partial_cmp(&a.cpu_pct.unwrap_or(-1.0))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.ws.cmp(&a.ws))
    });
    rows.truncate(10);
    rows
}

// =====================================================================
// 电池 (结构跨平台, 查询在 cfg(windows))
// =====================================================================

#[derive(Clone, Copy, Debug, Default)]
pub struct BatteryInfo {
    pub present: bool,
    pub ac: Option<bool>, // None = 未知
    pub pct: Option<u8>,
    pub charging: bool,
    pub life_secs: Option<u32>,      // 剩余可用 (放电时)
    pub full_life_secs: Option<u32>, // 充满所需 (充电时)
    pub design_mwh: Option<u32>,
    pub full_mwh: Option<u32>,
    pub cycles: Option<u32>,
    pub health: Option<f64>,
}

impl BatteryInfo {
    /// 健康度文案 (供页面与测试共用口径)
    pub fn health_text(&self) -> String {
        match self.health {
            Some(h) => format!("健康度 {:.0}%", h),
            None => "健康度 N/A".into(),
        }
    }
}

// =====================================================================
// Win32 采集层
// =====================================================================

#[cfg(windows)]
pub struct Collector {
    pub history: History,
    pub last_cores: Vec<f64>,
    pub cores_ok: bool,
    pub cores_n: usize,
    pub mem_total: u64,
    pub mem_used: u64,
    pub handles: u32,
    pub processes: u32,
    pub threads: u32,
    /// 是否曾经拿到有效磁盘数据 (区分"计数器未启用"与"暂无数据")
    pub disk_ever_ok: bool,
    prev_sys: Option<(u64, u64, u64)>,
    prev_cores: Vec<(u64, u64, u64)>,
    prev_net: Option<(u64, u64)>,
    prev_ms: u64,
    pdh_query: isize,
    pdh_read: isize,
    pdh_write: isize,
    batt_capacity: Option<(u32, u32, Option<u32>)>, // (设计, 满充, 循环) — 只查一次
}

#[cfg(windows)]
impl Default for Collector {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(windows)]
impl Collector {
    pub fn new() -> Self {
        Self {
            history: History::new(),
            last_cores: Vec::new(),
            cores_ok: false,
            cores_n: num_cores(),
            mem_total: 0,
            mem_used: 0,
            handles: 0,
            processes: 0,
            threads: 0,
            disk_ever_ok: false,
            prev_sys: None,
            prev_cores: Vec::new(),
            prev_net: None,
            prev_ms: 0,
            pdh_query: 0,
            pdh_read: 0,
            pdh_write: 0,
            batt_capacity: None,
        }
    }

    /// 页面显示时打开 (一次); 重复调用无操作
    pub fn open_pdh(&mut self) {
        use crate::platform::windows::ffi;
        use crate::util::wide;
        if self.pdh_query != 0 {
            return;
        }
        let mut q: isize = 0;
        let rc = unsafe { ffi::PdhOpenQueryW(std::ptr::null(), 0, &mut q) };
        if rc != 0 || q == 0 {
            return; // 磁盘项显示不可用, 其余指标照常
        }
        self.pdh_query = q;
        let (mut rd, mut wr): (isize, isize) = (0, 0);
        let p1 = wide(r"\PhysicalDisk(_Total)\Disk Read Bytes/sec");
        let p2 = wide(r"\PhysicalDisk(_Total)\Disk Write Bytes/sec");
        let r1 = unsafe { ffi::PdhAddEnglishCounterW(q, p1.as_ptr(), 0, &mut rd) };
        let r2 = unsafe { ffi::PdhAddEnglishCounterW(q, p2.as_ptr(), 0, &mut wr) };
        if r1 == 0 && r2 == 0 {
            self.pdh_read = rd;
            self.pdh_write = wr;
        } else {
            // 查询已开但计数器不可用: 保留句柄 (Collect 仍需), 读数判不可用
            self.pdh_read = 0;
            self.pdh_write = 0;
        }
    }

    /// 页面隐藏/关窗时关闭 (可重复调用)
    pub fn close_pdh(&mut self) {
        use crate::platform::windows::ffi;
        if self.pdh_query != 0 {
            unsafe { ffi::PdhCloseQuery(self.pdh_query) };
            self.pdh_query = 0;
            self.pdh_read = 0;
            self.pdh_write = 0;
        }
    }

    /// 每秒采样一次 (页面定时器在 UI 线程调用; 各 API 均为快速查询)
    pub fn collect(&mut self) -> Sample {
        use crate::platform::windows::ffi;
        let now_ms = unsafe { ffi::GetTickCount64() };
        let dt_s = if self.prev_ms == 0 {
            1.0
        } else {
            ((now_ms.saturating_sub(self.prev_ms)) as f64 / 1000.0).max(0.05)
        };

        // CPU 总量
        let sys = sys_times();
        let cpu = match (self.prev_sys, sys) {
            (Some(p), Some(c)) => busy_pct(p, c),
            _ => 0.0,
        };

        // 分核 (失败不影响总量)
        match (self.prev_cores.is_empty(), core_times(self.cores_n)) {
            (false, Some(cur)) => {
                self.last_cores = per_core_pct(&self.prev_cores, &cur);
                self.prev_cores = cur;
                self.cores_ok = true;
            }
            (_, Some(cur)) => {
                self.prev_cores = cur;
                self.cores_ok = true;
            }
            _ => {
                self.cores_ok = false;
            }
        }

        // 内存
        let mut ms: ffi::MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        ms.dwLength = std::mem::size_of::<ffi::MEMORYSTATUSEX>() as u32;
        let mem = if unsafe { ffi::GlobalMemoryStatusEx(&mut ms) } != 0 {
            self.mem_total = ms.ullTotalPhys;
            self.mem_used = ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys);
            mem_pct(self.mem_used, self.mem_total)
        } else {
            0.0
        };

        // 句柄/进程/线程计数 (顺带监控自身句柄增长)
        let mut pi: ffi::PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
        pi.cb = std::mem::size_of::<ffi::PERFORMANCE_INFORMATION>() as u32;
        if unsafe { ffi::GetPerformanceInfo(&mut pi, pi.cb) } != 0 {
            self.handles = pi.HandleCount;
            self.processes = pi.ProcessCount;
            self.threads = pi.ThreadCount;
        }

        // 网络 (Up 接口汇总差分)
        let net = net_totals();
        let (down, up) = match (self.prev_net, net) {
            (Some((pi_, po)), Some((ci, co))) => (rate_bps(pi_, ci, dt_s), rate_bps(po, co, dt_s)),
            _ => (0.0, 0.0),
        };

        // 磁盘 (PDH)
        let (mut disk_r, mut disk_w, mut disk_ok) = (0.0, 0.0, false);
        if self.pdh_query != 0 && self.pdh_read != 0 {
            if unsafe { ffi::PdhCollectQueryData(self.pdh_query) } == 0 {
                if let (Some(r), Some(w)) = (pdh_value(self.pdh_read), pdh_value(self.pdh_write)) {
                    disk_r = r;
                    disk_w = w;
                    disk_ok = true;
                    self.disk_ever_ok = true;
                }
            }
        }

        if let Some(c) = sys {
            self.prev_sys = Some(c);
        }
        if let Some(n) = net {
            self.prev_net = Some(n);
        }
        self.prev_ms = now_ms;

        let s = Sample {
            cpu,
            mem,
            down_bps: down,
            up_bps: up,
            disk_read_bps: disk_r,
            disk_write_bps: disk_w,
            disk_ok,
        };
        self.history.push(s);
        s
    }

    /// 电池信息 (功率状态每次查; IOCTL 容量只查一次并缓存)
    pub fn battery(&mut self) -> BatteryInfo {
        use crate::platform::windows::ffi;
        let mut info = BatteryInfo::default();
        let mut st: ffi::SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        if unsafe { ffi::GetSystemPowerStatus(&mut st) } == 0 {
            return info;
        }
        info.present = st.BatteryFlag & 128 == 0; // POWER_FLAG_NO_BATTERY
        info.charging = st.BatteryFlag & 8 != 0; // POWER_FLAG_CHARGING
        info.ac = match st.ACLineStatus {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        };
        if info.present {
            if st.BatteryLifePercent != 255 {
                info.pct = Some(st.BatteryLifePercent);
            }
            if st.BatteryLifeTime != u32::MAX {
                info.life_secs = Some(st.BatteryLifeTime);
            }
            if st.BatteryFullLifeTime != u32::MAX {
                info.full_life_secs = Some(st.BatteryFullLifeTime);
            }
            if self.batt_capacity.is_none() {
                if let Some((design, full, cycles)) = query_battery_ioctl() {
                    self.batt_capacity = Some((design, full, cycles));
                }
            }
            if let Some((design, full, cycles)) = self.batt_capacity {
                info.design_mwh = Some(design);
                info.full_mwh = Some(full);
                info.cycles = cycles;
                info.health = health_pct(design, full);
            }
        }
        info
    }
}

#[cfg(windows)]
impl Drop for Collector {
    fn drop(&mut self) {
        self.close_pdh();
    }
}

#[cfg(windows)]
fn ft_u64(ft: &crate::platform::windows::ffi::FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}

#[cfg(windows)]
fn sys_times() -> Option<(u64, u64, u64)> {
    use crate::platform::windows::ffi;
    let (mut idle, mut kern, mut user) = unsafe {
        (
            std::mem::zeroed::<ffi::FILETIME>(),
            std::mem::zeroed::<ffi::FILETIME>(),
            std::mem::zeroed::<ffi::FILETIME>(),
        )
    };
    if unsafe { ffi::GetSystemTimes(&mut idle, &mut kern, &mut user) } == 0 {
        return None;
    }
    Some((ft_u64(&idle), ft_u64(&kern), ft_u64(&user)))
}

#[cfg(windows)]
fn num_cores() -> usize {
    use crate::platform::windows::ffi;
    let mut si: ffi::SYSTEM_INFO = unsafe { std::mem::zeroed() };
    unsafe { ffi::GetSystemInfo(&mut si) };
    (si.dwNumberOfProcessors as usize).max(1)
}

/// 分核计数 (SystemProcessorPerformanceInformation=8, 待真机实测)
#[cfg(windows)]
fn core_times(n: usize) -> Option<Vec<(u64, u64, u64)>> {
    use crate::platform::windows::ffi;
    if n == 0 {
        return None;
    }
    let mut buf: Vec<ffi::SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION> =
        (0..n).map(|_| unsafe { std::mem::zeroed() }).collect();
    let mut ret: u32 = 0;
    let rc = unsafe {
        ffi::NtQuerySystemInformation(
            8,
            buf.as_mut_ptr() as *mut core::ffi::c_void,
            (std::mem::size_of::<ffi::SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>() * n) as u32,
            &mut ret,
        )
    };
    if rc != 0 {
        return None;
    }
    // ReturnLength 或结构数取较小者
    let count = ((ret as usize)
        / std::mem::size_of::<ffi::SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>())
    .min(n)
    .max(1)
    .min(buf.len());
    Some(
        buf[..count]
            .iter()
            .map(|s| (s.IdleTime as u64, s.KernelTime as u64, s.UserTime as u64))
            .collect(),
    )
}

/// Up 接口 In/OutOctets 汇总 (IfOperStatusUp=1)
#[cfg(windows)]
fn net_totals() -> Option<(u64, u64)> {
    use crate::platform::windows::ffi;
    let mut table: *mut ffi::MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { ffi::GetIfTable2(&mut table) } != 0 || table.is_null() {
        return None;
    }
    let (mut din, mut dout) = (0u64, 0u64);
    unsafe {
        let n = (*table).NumEntries as usize;
        let base = std::ptr::addr_of!((*table).Table) as *const ffi::MIB_IF_ROW2;
        for i in 0..n.min(4096) {
            let row = &*base.add(i);
            if row.OperStatus == 1 {
                din = din.saturating_add(row.InOctets);
                dout = dout.saturating_add(row.OutOctets);
            }
        }
        ffi::FreeMibTable(table as *mut core::ffi::c_void);
    }
    Some((din, dout))
}

#[cfg(windows)]
fn pdh_value(counter: isize) -> Option<f64> {
    use crate::platform::windows::ffi;
    let mut ty: u32 = 0;
    let mut v: ffi::PDH_FMT_COUNTERVALUE = unsafe { std::mem::zeroed() };
    let rc =
        unsafe { ffi::PdhGetFormattedCounterValue(counter, ffi::PDH_FMT_DOUBLE, &mut ty, &mut v) };
    if rc == 0 && v.value.is_finite() && v.value >= 0.0 {
        Some(v.value)
    } else {
        None
    }
}

/// IOCTL_BATTERY_QUERY_* (poclass.h: CTL_CODE(FILE_DEVICE_BATTERY=0x29, func,
/// METHOD_BUFFERED=0, FILE_READ_ACCESS=1))
#[cfg(windows)]
const fn ctl_code(dev: u32, func: u32, method: u32, access: u32) -> u32 {
    (dev << 16) | (access << 14) | (func << 2) | method
}

/// 枚举第一个电池设备 → (设计容量 mWh, 满充容量 mWh, 循环次数)
/// best-effort: 任一步失败返回 None (健康度降级 N/A)。待真机实测。
#[cfg(windows)]
fn query_battery_ioctl() -> Option<(u32, u32, Option<u32>)> {
    use crate::platform::windows::ffi;
    const DIGCF_PRESENT: u32 = 0x0000_0002;
    const DIGCF_DEVICEINTERFACE: u32 = 0x0000_0010;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    // devguid.h GUID_DEVCLASS_BATTERY
    let guid = ffi::GUID {
        Data1: 0x7263_1e54,
        Data2: 0x78a4,
        Data3: 0x11d0,
        Data4: [0xbc, 0xf7, 0x00, 0xaa, 0x00, 0xb7, 0xb3, 0x2a],
    };
    let set = unsafe {
        ffi::SetupDiGetClassDevsW(
            &guid,
            std::ptr::null(),
            0,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    };
    if set == 0 || set == ffi::INVALID_HANDLE_VALUE {
        return None;
    }
    let out = unsafe {
        (|| -> Option<(u32, u32, Option<u32>)> {
            let mut ifdata: ffi::SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
            ifdata.cbSize = std::mem::size_of::<ffi::SP_DEVICE_INTERFACE_DATA>() as u32;
            if ffi::SetupDiEnumDeviceInterfaces(set, std::ptr::null_mut(), &guid, 0, &mut ifdata)
                == 0
            {
                return None;
            }
            // 先取 RequiredSize
            let mut required: u32 = 0;
            let _ = ffi::SetupDiGetDeviceInterfaceDetailW(
                set,
                &ifdata,
                std::ptr::null_mut(),
                0,
                &mut required,
                std::ptr::null_mut(),
            );
            let (need, mut buf) = if required >= 1024 {
                (required as usize, vec![0u8; required as usize])
            } else {
                (1024usize, vec![0u8; 1024])
            };
            // SP_DEVICE_INTERFACE_DETAIL_DATA_W.cbSize = sizeof = 8 (x64)
            std::ptr::write(buf.as_mut_ptr() as *mut u32, 8);
            if ffi::SetupDiGetDeviceInterfaceDetailW(
                set,
                &ifdata,
                buf.as_mut_ptr() as *mut core::ffi::c_void,
                need as u32,
                &mut required,
                std::ptr::null_mut(),
            ) == 0
            {
                return None;
            }
            // DevicePath 自字节偏移 4 开始 (DWORD cbSize 后第一个 WCHAR)
            let path_w: Vec<u16> = {
                let mut v = Vec::new();
                let mut i = 4usize;
                while i + 1 < buf.len() {
                    let c = u16::from_le_bytes([buf[i], buf[i + 1]]);
                    if c == 0 {
                        break;
                    }
                    v.push(c);
                    i += 2;
                }
                v
            };
            if path_w.is_empty() {
                return None;
            }
            let mut path = path_w;
            path.push(0);
            let h = ffi::CreateFileW(
                path.as_ptr(),
                ffi::GENERIC_READ | GENERIC_WRITE,
                ffi::FILE_SHARE_READ | ffi::FILE_SHARE_WRITE | ffi::FILE_SHARE_DELETE,
                std::ptr::null_mut(),
                ffi::OPEN_EXISTING,
                0,
                0,
            );
            if h == 0 || h == ffi::INVALID_HANDLE_VALUE {
                return None;
            }
            let res = (|| -> Option<(u32, u32, Option<u32>)> {
                // QUERY_TAG
                let mut tag: u32 = 0;
                let mut bytes: u32 = 0;
                if ffi::DeviceIoControl(
                    h,
                    ctl_code(0x29, 0x10, 0, 1),
                    std::ptr::null_mut(),
                    0,
                    &mut tag as *mut u32 as *mut core::ffi::c_void,
                    4,
                    &mut bytes,
                    std::ptr::null_mut(),
                ) == 0
                {
                    return None;
                }
                // QUERY_INFORMATION (BatteryInformation=0)
                let query: [u32; 3] = [tag, 0, 0];
                let mut outbuf: [u32; 9] = [0; 9]; // BATTERY_INFORMATION 36B
                if ffi::DeviceIoControl(
                    h,
                    ctl_code(0x29, 0x11, 0, 1),
                    query.as_ptr() as *mut core::ffi::c_void,
                    12,
                    outbuf.as_mut_ptr() as *mut core::ffi::c_void,
                    36,
                    &mut bytes,
                    std::ptr::null_mut(),
                ) == 0
                    || bytes < 36
                {
                    return None;
                }
                let design = outbuf[3];
                let full = outbuf[4];
                if design == 0 || full == 0 {
                    return None;
                }
                let cycles = if outbuf[8] == BATTERY_UNKNOWN {
                    None
                } else {
                    Some(outbuf[8])
                };
                Some((design, full, cycles))
            })();
            ffi::CloseHandle(h);
            res
        })()
    };
    unsafe { ffi::SetupDiDestroyDeviceInfoList(set) };
    out
}

// =====================================================================
// 进程时间快照 (工作线程调用; 两快照差分见 top10)
// =====================================================================

/// 枚举进程名/工作集 (复用 ps) + 逐进程 GetProcessTimes
#[cfg(windows)]
pub fn process_times_map() -> HashMap<u32, ProcTime> {
    use crate::platform::windows::ffi;
    use crate::tools::ps;
    let mut map: HashMap<u32, ProcTime> = HashMap::new();
    for p in ps::snapshot_processes() {
        let mut time100ns: Option<u64> = None;
        let h = unsafe { ffi::OpenProcess(ffi::PROCESS_QUERY_LIMITED_INFORMATION, 0, p.pid) };
        if h != 0 {
            let (mut c, mut e, mut k, mut u) = unsafe {
                (
                    std::mem::zeroed::<ffi::FILETIME>(),
                    std::mem::zeroed::<ffi::FILETIME>(),
                    std::mem::zeroed::<ffi::FILETIME>(),
                    std::mem::zeroed::<ffi::FILETIME>(),
                )
            };
            if unsafe { ffi::GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) } != 0 {
                // (creation+exit 占位, 取 kernel+user)
                let _ = (&c, &e);
                time100ns = Some(ft_u64(&k) + ft_u64(&u));
            }
            unsafe { ffi::CloseHandle(h) };
        }
        map.insert(
            p.pid,
            ProcTime {
                name: p.name,
                ws: p.ws,
                time100ns,
            },
        );
    }
    map
}

// =====================================================================
// 测试 (纯逻辑)
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(name: &str, ws: u64, t: Option<u64>) -> ProcTime {
        ProcTime {
            name: name.into(),
            ws,
            time100ns: t,
        }
    }

    #[test]
    fn busy_pct_basic() {
        // idle Δ100, kernel Δ200, user Δ100 → total 300, busy 200
        let v = busy_pct((100, 200, 100), (200, 400, 200));
        assert!((v - 66.6667).abs() < 0.01, "v={v}");
    }

    #[test]
    fn busy_pct_full_idle_and_reset() {
        assert_eq!(busy_pct((0, 100, 0), (100, 200, 0)), 0.0); // 全 idle
        assert_eq!(busy_pct((100, 200, 100), (50, 400, 200)), 0.0); // idle 回退
        assert_eq!(busy_pct((10, 10, 10), (10, 10, 10)), 0.0); // 零间隔
        assert_eq!(busy_pct((0, 100, 100), (100, 200, 200)), 50.0); // kernel 全 idle, user 全忙 → 50%
    }

    #[test]
    fn per_core_truncates() {
        let prev = vec![(0, 100, 0), (0, 100, 0)];
        let cur = vec![(100, 200, 0)];
        let v = per_core_pct(&prev, &cur);
        assert_eq!(v, vec![0.0]);
    }

    #[test]
    fn rate_and_mem() {
        assert_eq!(rate_bps(0, 1000, 2.0), 500.0);
        assert_eq!(rate_bps(1000, 500, 1.0), 0.0); // 回退
        assert_eq!(rate_bps(0, 100, 0.0), 0.0);
        assert_eq!(mem_pct(50, 100), 50.0);
        assert_eq!(mem_pct(1, 0), 0.0);
    }

    #[test]
    fn history_clear_empties() {
        let mut h = History::new();
        h.push(Sample {
            cpu: 1.0,
            mem: 2.0,
            down_bps: 3.0,
            up_bps: 4.0,
            disk_read_bps: 5.0,
            disk_write_bps: 6.0,
            disk_ok: true,
        });
        h.clear();
        assert_eq!(h.iter().count(), 0);
    }

    #[test]
    fn history_caps_at_60() {
        let mut h = History::new();
        for i in 0..65u32 {
            h.push(Sample {
                cpu: i as f64,
                mem: 0.0,
                down_bps: 0.0,
                up_bps: 0.0,
                disk_read_bps: 0.0,
                disk_write_bps: 0.0,
                disk_ok: false,
            });
        }
        assert_eq!(h.iter().count(), 60);
        assert_eq!(h.iter().next().unwrap().cpu, 5.0);
        assert_eq!(h.iter().last().unwrap().cpu, 64.0);
    }

    #[test]
    fn health_and_unknown() {
        assert_eq!(health_pct(100, 80), Some(80.0));
        assert_eq!(health_pct(0, 80), None);
        assert_eq!(health_pct(100, 0), None);
        assert_eq!(health_pct(100, 150), Some(100.0)); // 钳制
    }

    #[test]
    fn fmt_rate_cases() {
        assert_eq!(fmt_rate(0.0), "0 B/s");
        assert_eq!(fmt_rate(512.0), "512 B/s");
        assert_eq!(fmt_rate(1536.0), "1.5 KB/s");
        assert_eq!(fmt_rate(5.0 * 1024.0 * 1024.0), "5.0 MB/s");
        assert_eq!(fmt_rate(f64::NAN), "—");
    }

    #[test]
    fn proc_pct_math() {
        // Δproc 5s / Δwall 5s / 2 核 = 50%
        let dt = 50_000_000u64;
        assert_eq!(proc_pct(0, 50_000_000, dt, 2), 50.0);
        assert_eq!(proc_pct(100, 50, dt, 2), 0.0); // 回退
        assert_eq!(proc_pct(0, 100, 0, 2), 0.0);
        assert_eq!(proc_pct(0, 100, dt, 0), 0.0);
    }

    #[test]
    fn top10_sort_and_denied() {
        let dt = 50_000_000u64;
        let mut prev = HashMap::new();
        prev.insert(1, pt("a.exe", 10, Some(0)));
        prev.insert(2, pt("b.exe", 20, Some(0)));
        prev.insert(3, pt("c.exe", 30, Some(0)));
        let mut cur = HashMap::new();
        // a: Δ 2.5s/5s/2核 = 25%; c: Δ 0.5s → 5%; b: 无权限
        cur.insert(1, pt("a.exe", 10, Some(25_000_000)));
        cur.insert(2, pt("b.exe", 999, None));
        cur.insert(3, pt("c.exe", 30, Some(5_000_000)));
        cur.insert(4, pt("new.exe", 1, Some(1))); // 新进程不在 prev → 排除
        let rows = top10(&prev, &cur, dt, 2);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].pid, 1);
        assert_eq!(rows[1].pid, 3);
        assert_eq!(rows[2].pid, 2);
        assert!(rows[2].denied && rows[2].cpu_pct.is_none());
    }

    #[cfg(windows)]
    #[test]
    fn ctl_code_values() {
        // poclass.h: IOCTL_BATTERY_QUERY_TAG=0x294040, QUERY_INFORMATION=0x294044
        assert_eq!(ctl_code(0x29, 0x10, 0, 1), 0x0029_4040);
        assert_eq!(ctl_code(0x29, 0x11, 0, 1), 0x0029_4044);
    }
}
