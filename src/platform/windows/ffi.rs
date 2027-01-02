//! 手工编写的 Win32 API 绑定（零第三方依赖）
//!
//! 所有结构体均带有 `#[repr(C)]`，并在文件末尾用编译期断言
//! 校验其在 x86/x64 Windows 目标下的内存布局。

// Win32 常量/结构体按微软命名惯例 (camelCase)，此处不做风格转换
#![allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    dead_code
)]

use std::os::raw::c_void;

// ---------------------------------------------------------------------------
// 基础类型
// ---------------------------------------------------------------------------
pub type BOOL = i32;
pub type DWORD = u32;
/// 本地组 NetAPI 使用的 PDWORD_PTR：指针宽度值，x64 上不能使用 32 位 DWORD。
pub type DWORD_PTR = usize;
pub type ULONG = u32;
pub type WORD = u16;
pub type BYTE = u8;
pub type WCHAR = u16;
pub type CHAR = i8;
pub type HANDLE = isize;
pub type HKEY = isize;
pub type SC_HANDLE = isize;
pub type LSTATUS = i32;
pub type NTSTATUS = i32;
pub type ULONG_PTR = usize;

pub const NULL: *mut c_void = std::ptr::null_mut();
pub const INVALID_HANDLE_VALUE: HANDLE = -1;
pub const TRUE: BOOL = 1;
pub const FALSE: BOOL = 0;

// 错误码
pub const ERROR_SUCCESS: u32 = 0;
/// CreateMutexW 检测到已有实例时的 GetLastError 码
pub const ERROR_ALREADY_EXISTS: u32 = 183;
pub const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
pub const ERROR_MORE_DATA: u32 = 234;
pub const ERROR_NO_MORE_ITEMS: u32 = 259;
pub const ERROR_BUFFER_OVERFLOW: u32 = 111;
pub const ERROR_SERVICE_ALREADY_RUNNING: u32 = 1056;
pub const ERROR_SERVICE_NOT_ACTIVE: u32 = 1062;

// 注册表
pub const HKEY_CLASSES_ROOT: HKEY = (0x8000_0000u32 as i32) as HKEY;
pub const HKEY_CURRENT_USER: HKEY = (0x8000_0001u32 as i32) as HKEY;
pub const HKEY_LOCAL_MACHINE: HKEY = (0x8000_0002u32 as i32) as HKEY;
pub const HKEY_USERS: HKEY = (0x8000_0003u32 as i32) as HKEY;
pub const HKEY_CURRENT_CONFIG: HKEY = (0x8000_0005u32 as i32) as HKEY;

pub const KEY_QUERY_VALUE: DWORD = 0x0001;
pub const KEY_ENUMERATE_SUB_KEYS: DWORD = 0x0008;
pub const KEY_READ: DWORD = 0x20019;
pub const KEY_WRITE: DWORD = 0x20006;
pub const KEY_CREATE_SUB_KEY: DWORD = 0x0004;
pub const KEY_WOW64_64KEY: DWORD = 0x0100;

pub const REG_NONE: DWORD = 0;
pub const REG_SZ: DWORD = 1;
pub const REG_EXPAND_SZ: DWORD = 2;
pub const REG_BINARY: DWORD = 3;
pub const REG_DWORD: DWORD = 4;
pub const REG_DWORD_BIG_ENDIAN: DWORD = 5;
pub const REG_LINK: DWORD = 6;
pub const REG_MULTI_SZ: DWORD = 7;
pub const REG_QWORD: DWORD = 11;

// 服务
pub const SC_MANAGER_CONNECT: DWORD = 0x0001;
pub const SC_MANAGER_ENUMERATE_SERVICE: DWORD = 0x0004;
pub const SERVICE_QUERY_STATUS: DWORD = 0x0004;
pub const SERVICE_START: DWORD = 0x0010;
pub const SERVICE_STOP: DWORD = 0x0020;
pub const SERVICE_CONTROL_STOP: DWORD = 0x0001;
pub const SERVICE_STATE_ALL: DWORD = 0x0003;
pub const SC_STATUS_PROCESS_INFO: DWORD = 0;
pub const SERVICE_WIN32_OWN_PROCESS: DWORD = 0x10;
pub const SERVICE_WIN32_SHARE_PROCESS: DWORD = 0x20;
pub const SERVICE_KERNEL_DRIVER: DWORD = 0x1;
pub const SERVICE_FILE_SYSTEM_DRIVER: DWORD = 0x2;
pub const SERVICE_INTERACTIVE_PROCESS: DWORD = 0x100;

// 进程
pub const TH32CS_SNAPPROCESS: DWORD = 0x0000_0002;
pub const PROCESS_TERMINATE: DWORD = 0x0001;
pub const PROCESS_QUERY_INFORMATION: DWORD = 0x0400;
pub const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;
pub const PROCESS_VM_READ: DWORD = 0x0010;

// 服务状态
pub const SERVICE_STOPPED: DWORD = 0x1;
pub const SERVICE_START_PENDING: DWORD = 0x2;
pub const SERVICE_STOP_PENDING: DWORD = 0x3;
pub const SERVICE_RUNNING: DWORD = 0x4;
pub const SERVICE_CONTINUE_PENDING: DWORD = 0x5;
pub const SERVICE_PAUSE_PENDING: DWORD = 0x6;
pub const SERVICE_PAUSED: DWORD = 0x7;

// FormatMessageW
pub const FORMAT_MESSAGE_FROM_SYSTEM: DWORD = 0x0000_1000;
pub const FORMAT_MESSAGE_IGNORE_INSERTS: DWORD = 0x0000_0200;

// GetComputerNameExW
pub const COMPUTER_NAME_PHYSICAL_DNS_HOST: DWORD = 3;

// 驱动器类型
pub const DRIVE_UNKNOWN: u32 = 0;
pub const DRIVE_NO_ROOT_DIR: u32 = 1;
pub const DRIVE_FIXED: u32 = 2;
pub const DRIVE_REMOVABLE: u32 = 3;
pub const DRIVE_REMOTE: u32 = 4;
pub const DRIVE_CDROM: u32 = 5;
pub const DRIVE_RAMDISK: u32 = 6;

// GetAdaptersAddresses
pub const AF_UNSPEC: DWORD = 0;
pub const AF_INET: u16 = 2;
pub const AF_INET6: u16 = 23;
pub const IP_ADAPTER_DHCP_ENABLED: ULONG = 0x4;
pub const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
pub const IF_TYPE_IEEE80211: u32 = 71;
pub const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
pub const IF_TYPE_TUNNEL: u32 = 131;

// TCP 状态 (MIB_TCP_STATE)
pub const MIB_TCP_STATE_CLOSED: DWORD = 1;
pub const MIB_TCP_STATE_LISTEN: DWORD = 2;
pub const MIB_TCP_STATE_SYN_SENT: DWORD = 3;
pub const MIB_TCP_STATE_SYN_RCVD: DWORD = 4;
pub const MIB_TCP_STATE_ESTAB: DWORD = 5;
pub const MIB_TCP_STATE_FIN_WAIT1: DWORD = 6;
pub const MIB_TCP_STATE_FIN_WAIT2: DWORD = 7;
pub const MIB_TCP_STATE_CLOSE_WAIT: DWORD = 8;
pub const MIB_TCP_STATE_CLOSING: DWORD = 9;
pub const MIB_TCP_STATE_LAST_ACK: DWORD = 10;
pub const MIB_TCP_STATE_TIME_WAIT: DWORD = 11;
pub const MIB_TCP_STATE_DELETE_TCB: DWORD = 12;

// 账户名格式 (GetUserNameExW)
pub const NameUnknown: DWORD = 0;
pub const NameFullyQualifiedDN: DWORD = 1;
pub const NameSamCompatible: DWORD = 2;

// IF_OPER_STATUS
pub const IfOperStatusUp: u32 = 1;
pub const IfOperStatusDown: u32 = 2;
pub const IfOperStatusTesting: u32 = 3;
pub const IfOperStatusDormant: u32 = 4;
pub const IfOperStatusNotPresent: u32 = 5;
pub const IfOperStatusLowerLayerDown: u32 = 6;

// ---------------------------------------------------------------------------
// 结构体
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct FILETIME {
    pub dwLowDateTime: DWORD,
    pub dwHighDateTime: DWORD,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct SYSTEMTIME {
    pub wYear: WORD,
    pub wMonth: WORD,
    pub wDayOfWeek: WORD,
    pub wDay: WORD,
    pub wHour: WORD,
    pub wMinute: WORD,
    pub wSecond: WORD,
    pub wMilliseconds: WORD,
}

#[repr(C)]
pub struct MEMORYSTATUSEX {
    pub dwLength: DWORD,
    pub dwMemoryLoad: DWORD,
    pub ullTotalPhys: u64,
    pub ullAvailPhys: u64,
    pub ullTotalPageFile: u64,
    pub ullAvailPageFile: u64,
    pub ullTotalVirtual: u64,
    pub ullAvailVirtual: u64,
    pub ullAvailExtendedVirtual: u64,
}

/// winbase.h SYSTEM_POWER_STATUS (GetSystemPowerStatus)
#[repr(C)]
pub struct SYSTEM_POWER_STATUS {
    pub ACLineStatus: u8,       // 0=离线 1=在线 255=未知
    pub BatteryFlag: u8,        // 128=无电池; 8=充电中
    pub BatteryLifePercent: u8, // 255=未知
    pub SystemStatusFlag: u8,
    pub BatteryLifeTime: u32, // 秒; 0xFFFF_FFFF=未知
    pub BatteryFullLifeTime: u32,
}

/// psapi.h PERFORMANCE_INFORMATION (K32GetPerformanceInfo)
#[repr(C)]
pub struct PERFORMANCE_INFORMATION {
    pub cb: u32,
    pub CommitTotal: usize,
    pub CommitLimit: usize,
    pub CommitPeak: usize,
    pub PhysicalTotal: usize,
    pub PhysicalAvailable: usize,
    pub SystemCache: usize,
    pub KernelTotal: usize,
    pub KernelPaged: usize,
    pub KernelNonpaged: usize,
    pub PageSize: usize,
    pub HandleCount: u32,
    pub ProcessCount: u32,
    pub ThreadCount: u32,
}

#[repr(C)]
pub struct SYSTEM_INFO {
    pub wProcessorArchitecture: WORD,
    pub wReserved: WORD,
    pub dwPageSize: DWORD,
    pub lpMinimumApplicationAddress: *mut c_void,
    pub lpMaximumApplicationAddress: *mut c_void,
    pub dwActiveProcessorMask: ULONG_PTR,
    pub dwNumberOfProcessors: DWORD,
    pub dwProcessorType: DWORD,
    pub dwGranularity: DWORD,
    pub wProcessorLevel: WORD,
    pub wProcessorRevision: WORD,
}

#[repr(C)]
pub struct OSVERSIONINFOEXW {
    pub dwOSVersionInfoSize: DWORD,
    pub dwMajorVersion: DWORD,
    pub dwMinorVersion: DWORD,
    pub dwBuildNumber: DWORD,
    pub dwPlatformId: DWORD,
    pub szCSDVersion: [WCHAR; 256],
    pub wServicePackMajor: WORD,
    pub wServicePackMinor: WORD,
    pub wSuiteMask: WORD,
    pub wProductType: BYTE,
    pub wReserved: BYTE,
}

#[repr(C)]
pub struct PROCESSENTRY32W {
    pub dwSize: DWORD,
    pub cntUsage: DWORD,
    pub th32ProcessID: DWORD,
    pub th32DefaultHeapID: ULONG_PTR,
    pub th32ModuleID: DWORD,
    pub cntThreads: DWORD,
    pub th32ParentProcessID: DWORD,
    pub pcPriClassBase: i32,
    pub dwFlags: DWORD,
    pub szExeFile: [WCHAR; 260],
}

#[repr(C)]
pub struct PROCESS_MEMORY_COUNTERS_EX {
    pub cb: DWORD,
    pub PageFaultCount: DWORD,
    pub PeakWorkingSetSize: usize,
    pub WorkingSetSize: usize,
    pub QuotaPeakPagedPoolUsage: usize,
    pub QuotaPagedPoolUsage: usize,
    pub QuotaPeakNonPagedPoolUsage: usize,
    pub QuotaNonPagedPoolUsage: usize,
    pub PagefileUsage: usize,
    pub PeakPagefileUsage: usize,
    pub PrivateUsage: usize,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct SERVICE_STATUS {
    pub dwServiceType: DWORD,
    pub dwCurrentState: DWORD,
    pub dwControlsAccepted: DWORD,
    pub dwWin32ExitCode: DWORD,
    pub dwServiceSpecificExitCode: DWORD,
    pub dwCheckPoint: DWORD,
    pub dwWaitHint: DWORD,
}

#[repr(C)]
pub struct SERVICE_STATUS_PROCESS {
    pub dwServiceType: DWORD,
    pub dwCurrentState: DWORD,
    pub dwControlsAccepted: DWORD,
    pub dwWin32ExitCode: DWORD,
    pub dwServiceSpecificExitCode: DWORD,
    pub dwCheckPoint: DWORD,
    pub dwWaitHint: DWORD,
    pub dwProcessId: DWORD,
    pub dwServiceFlags: DWORD,
}

#[repr(C)]
pub struct ENUM_SERVICE_STATUSW {
    pub lpServiceName: *mut WCHAR,
    pub lpDisplayName: *mut WCHAR,
    pub ServiceStatus: SERVICE_STATUS,
}

#[repr(C)]
pub struct MIB_TCPROW2 {
    pub dwState: DWORD,
    pub dwLocalAddr: DWORD,
    pub dwLocalPort: DWORD,
    pub dwRemoteAddr: DWORD,
    pub dwRemotePort: DWORD,
    pub dwOwningPid: DWORD,
    pub dwOffloadState: DWORD,
}

#[repr(C)]
pub struct MIB_TCP6ROW2 {
    pub ucLocalAddr: [BYTE; 16],
    pub dwLocalScopeId: DWORD,
    pub dwLocalPort: DWORD,
    pub ucRemoteAddr: [BYTE; 16],
    pub dwRemoteScopeId: DWORD,
    pub dwRemotePort: DWORD,
    pub State: DWORD,
    pub dwOwningPid: DWORD,
    pub dwOffloadState: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SOCKET_ADDRESS {
    pub lpSockaddr: *mut BYTE,
    pub iSockaddrLength: i32,
}

#[repr(C)]
pub struct IP_ADAPTER_UNICAST_ADDRESS {
    pub Length: ULONG,
    pub Flags: DWORD,
    pub Next: *mut IP_ADAPTER_UNICAST_ADDRESS,
    pub Address: SOCKET_ADDRESS,
    pub PrefixOrigin: i32,
    pub SuffixOrigin: i32,
    pub DadState: i32,
    pub ValidLifetime: ULONG,
    pub PreferredLifetime: ULONG,
    pub LeaseLifetime: ULONG,
    pub OnLinkPrefixLength: u8,
    pub _pad: [u8; 7],
}

/// 只声明到 `FirstPrefix` 为止（我们用到的字段全部位于该偏移之前）。
/// 调用 GetAdaptersAddresses 时按 OS 实际结构长度申请缓冲区，
/// 遍历依靠 `Next` 指针，因此结构体更短是安全的。
#[repr(C)]
pub struct IP_ADAPTER_ADDRESSES {
    pub Length: ULONG,
    pub IfIndex: DWORD,
    pub Next: *mut IP_ADAPTER_ADDRESSES,
    pub AdapterName: *mut i8,
    pub FirstUnicastAddress: *mut IP_ADAPTER_UNICAST_ADDRESS,
    pub FirstAnycastAddress: *mut c_void,
    pub FirstMulticastAddress: *mut c_void,
    pub FirstDnsServerAddress: *mut c_void,
    pub DnsSuffix: *mut WCHAR,
    pub Description: *mut WCHAR,
    pub FriendlyName: *mut WCHAR,
    pub PhysicalAddress: [BYTE; 8],
    pub PhysicalAddressLength: ULONG,
    pub Flags: ULONG,
    pub Mtu: ULONG,
    pub IfType: ULONG,
    pub OperStatus: ULONG,
    pub Ipv6IfIndex: DWORD,
    pub ZoneIndices: [DWORD; 16],
    pub FirstPrefix: *mut c_void,
}

// ---------------------------------------------------------------------------
// 外部函数声明
// ---------------------------------------------------------------------------

#[link(name = "kernel32")]
extern "system" {
    pub fn GetTickCount64() -> u64;
    pub fn GlobalMemoryStatusEx(lpBuffer: *mut MEMORYSTATUSEX) -> BOOL;
    pub fn GetSystemInfo(lpSystemInfo: *mut SYSTEM_INFO);
    pub fn GetSystemPowerStatus(lpSystemPowerStatus: *mut SYSTEM_POWER_STATUS) -> BOOL;
    pub fn GetCurrentProcessId() -> u32;
    pub fn CreateActCtxW(pActCtx: *const ACTCTXW) -> HANDLE;
    pub fn ReleaseActCtx(hActCtx: HANDLE);
    pub fn ActivateActCtx(hActCtx: HANDLE, lpCookie: *mut usize) -> BOOL;
    pub fn DeactivateActCtx(dwFlags: u32, ulCookie: usize) -> BOOL;
    pub fn MoveFileExW(
        lpExistingFileName: *const u16,
        lpNewFileName: *const u16,
        dwFlags: u32,
    ) -> BOOL;
    pub fn GetSystemTimes(
        lpIdleTime: *mut FILETIME,
        lpKernelTime: *mut FILETIME,
        lpUserTime: *mut FILETIME,
    ) -> BOOL;
    pub fn GetProcessTimes(
        hProcess: isize,
        lpCreationTime: *mut FILETIME,
        lpExitTime: *mut FILETIME,
        lpKernelTime: *mut FILETIME,
        lpUserTime: *mut FILETIME,
    ) -> BOOL;
    #[link_name = "K32GetPerformanceInfo"]
    pub fn GetPerformanceInfo(
        pPerformanceInformation: *mut PERFORMANCE_INFORMATION,
        cb: u32,
    ) -> BOOL;
    pub fn DeviceIoControl(
        hDevice: isize,
        dwIoControlCode: u32,
        lpInBuffer: *mut core::ffi::c_void,
        nInBufferSize: u32,
        lpOutBuffer: *mut core::ffi::c_void,
        nOutBufferSize: u32,
        lpBytesReturned: *mut u32,
        lpOverlapped: *mut core::ffi::c_void,
    ) -> BOOL;
    pub fn GetComputerNameExW(NameType: DWORD, lpBuffer: *mut WCHAR, nSize: *mut DWORD) -> BOOL;
    pub fn GetLogicalDrives() -> DWORD;
    pub fn GetLogicalDriveStringsW(nBufferLength: DWORD, lpBuffer: *mut WCHAR) -> DWORD;
    pub fn GetDriveTypeW(lpRootPathName: *const WCHAR) -> DWORD;
    pub fn GetDiskFreeSpaceExW(
        lpDirectoryName: *const WCHAR,
        lpFreeBytesAvailableToCaller: *mut u64,
        lpTotalNumberOfBytes: *mut u64,
        lpTotalNumberOfFreeBytes: *mut u64,
    ) -> BOOL;
    pub fn GetVolumeInformationW(
        lpRootPathName: *const WCHAR,
        lpVolumeNameBuffer: *mut WCHAR,
        nVolumeNameSize: DWORD,
        lpVolumeSerialNumber: *mut DWORD,
        lpMaximumComponentLength: *mut DWORD,
        lpFileSystemFlags: *mut DWORD,
        lpFileSystemNameBuffer: *mut WCHAR,
        nFileSystemNameSize: DWORD,
    ) -> BOOL;
    pub fn CreateToolhelp32Snapshot(dwFlags: DWORD, th32ProcessID: DWORD) -> HANDLE;
    pub fn Process32FirstW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    pub fn Process32NextW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    pub fn OpenProcess(dwDesiredAccess: DWORD, bInheritHandle: BOOL, dwProcessId: DWORD) -> HANDLE;
    pub fn TerminateProcess(hProcess: HANDLE, uExitCode: u32) -> BOOL;
    pub fn CloseHandle(hObject: HANDLE) -> BOOL;
    pub fn CreateMutexW(
        lpMutexAttributes: *mut c_void,
        bInitialOwner: BOOL,
        lpName: *const WCHAR,
    ) -> HANDLE;
    pub fn GetLastError() -> u32;
    pub fn SetLastError(dwErrCode: u32);
    pub fn K32GetProcessMemoryInfo(
        Process: HANDLE,
        ppsmemCounters: *mut PROCESS_MEMORY_COUNTERS_EX,
        cb: DWORD,
    ) -> BOOL;
    pub fn FormatMessageW(
        dwFlags: DWORD,
        lpSource: *const c_void,
        dwMessageId: DWORD,
        dwLanguageId: DWORD,
        lpBuffer: *mut WCHAR,
        nSize: DWORD,
        arguments: *mut c_void,
    ) -> DWORD;
    pub fn SetConsoleOutputCP(wCodePageID: UINT) -> BOOL;
    pub fn SetConsoleCP(wCodePageID: UINT) -> BOOL;
    pub fn GetEnvironmentStringsW() -> *mut WCHAR;
    pub fn FreeEnvironmentStringsW(lpszEnvironmentBlock: *mut WCHAR) -> BOOL;
    pub fn LocalFree(hMem: HANDLE) -> HANDLE;
    pub fn GetModuleFileNameW(hModule: HANDLE, lpFilename: *mut WCHAR, nSize: DWORD) -> DWORD;
    pub fn SystemTimeToTzSpecificLocalTime(
        lpTimeZoneInformation: *const c_void,
        lpUniversalTime: *const SYSTEMTIME,
        lpLocalTime: *mut SYSTEMTIME,
    ) -> BOOL;
    // —— 剪贴板内存 ——
    pub fn GlobalAlloc(uFlags: UINT, dwBytes: usize) -> HANDLE;
    pub fn GlobalLock(hMem: HANDLE) -> *mut c_void;
    pub fn GlobalUnlock(hMem: HANDLE) -> BOOL;
    pub fn GlobalSize(hMem: HANDLE) -> usize;
    pub fn GlobalFree(hMem: HANDLE) -> HANDLE;
    pub fn GetModuleHandleW(lpModuleName: *const WCHAR) -> HANDLE;
}

pub type UINT = u32;

/// winternl.h: 分核时间 (SystemProcessorPerformanceInformation=8)
/// KernelTime 含 idle (与 GetSystemTimes 同语义)
#[repr(C)]
pub struct SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION {
    pub IdleTime: i64,
    pub KernelTime: i64,
    pub UserTime: i64,
    pub Reserved1: [i64; 2],
    pub Reserved2: u32,
}

#[link(name = "ntdll")]
extern "system" {
    /// 8 = SystemProcessorPerformanceInformation (待真机实测)
    pub fn NtQuerySystemInformation(
        SystemInformationClass: i32,
        SystemInformation: *mut core::ffi::c_void,
        SystemInformationLength: u32,
        ReturnLength: *mut u32,
    ) -> i32;
    pub fn RtlGetVersion(lpVersionInformation: *mut OSVERSIONINFOEXW) -> NTSTATUS;
}

#[link(name = "advapi32")]
extern "system" {
    // —— 服务控制管理器 ——
    pub fn OpenSCManagerW(
        lpMachineName: *const WCHAR,
        lpDatabaseName: *const WCHAR,
        dwDesiredAccess: DWORD,
    ) -> SC_HANDLE;
    pub fn OpenServiceW(
        hSCManager: SC_HANDLE,
        lpServiceName: *const WCHAR,
        dwDesiredAccess: DWORD,
    ) -> SC_HANDLE;
    pub fn CloseServiceHandle(hSCObject: SC_HANDLE) -> BOOL;
    pub fn EnumServicesStatusW(
        hSCManager: SC_HANDLE,
        dwServiceType: DWORD,
        dwServiceState: DWORD,
        lpServices: *mut ENUM_SERVICE_STATUSW,
        cbBufSize: DWORD,
        pcbBytesNeeded: *mut DWORD,
        lpServicesReturned: *mut DWORD,
        lpResumeHandle: *mut DWORD,
    ) -> BOOL;
    pub fn QueryServiceStatusEx(
        hService: SC_HANDLE,
        dwInfoLevel: DWORD,
        lpBuffer: *mut SERVICE_STATUS_PROCESS,
        cbBufSize: DWORD,
        pcbBytesNeeded: *mut DWORD,
    ) -> BOOL;
    pub fn StartServiceW(
        hService: SC_HANDLE,
        dwNumServiceArgs: DWORD,
        lpServiceArgVectors: *const *const WCHAR,
    ) -> BOOL;
    pub fn ControlService(
        hService: SC_HANDLE,
        dwControl: DWORD,
        lpServiceStatus: *mut SERVICE_STATUS,
    ) -> BOOL;

    // —— 注册表 ——
    pub fn RegOpenKeyExW(
        hKey: HKEY,
        lpSubKey: *const WCHAR,
        ulOptions: DWORD,
        samDesired: DWORD,
        phkResult: *mut HKEY,
    ) -> LSTATUS;
    pub fn RegCreateKeyExW(
        hKey: HKEY,
        lpSubKey: *const WCHAR,
        Reserved: DWORD,
        lpClass: *const WCHAR,
        dwOptions: DWORD,
        samDesired: DWORD,
        lpSecurityAttributes: *const c_void,
        phkResult: *mut HKEY,
        lpdwDisposition: *mut DWORD,
    ) -> LSTATUS;
    pub fn RegCloseKey(hKey: HKEY) -> LSTATUS;
    pub fn RegEnumKeyExW(
        hKey: HKEY,
        dwIndex: DWORD,
        lpName: *mut WCHAR,
        lpcchName: *mut DWORD,
        lpReserved: *mut DWORD,
        lpClass: *mut WCHAR,
        lpcchClass: *mut DWORD,
        lpLastWriteTime: *mut FILETIME,
    ) -> LSTATUS;
    pub fn RegEnumValueW(
        hKey: HKEY,
        dwIndex: DWORD,
        lpValueName: *mut WCHAR,
        lpcchValueName: *mut DWORD,
        lpReserved: *mut DWORD,
        lpType: *mut DWORD,
        lpData: *mut BYTE,
        lpcbData: *mut DWORD,
    ) -> LSTATUS;
    pub fn RegQueryValueExW(
        hKey: HKEY,
        lpValueName: *const WCHAR,
        lpReserved: *mut DWORD,
        lpType: *mut DWORD,
        lpData: *mut BYTE,
        lpcbData: *mut DWORD,
    ) -> LSTATUS;
    pub fn RegSetValueExW(
        hKey: HKEY,
        lpValueName: *const WCHAR,
        Reserved: DWORD,
        dwType: DWORD,
        lpData: *const BYTE,
        cbData: DWORD,
    ) -> LSTATUS;
    pub fn RegDeleteValueW(hKey: HKEY, lpValueName: *const WCHAR) -> LSTATUS;
    pub fn RegDeleteKeyW(hKey: HKEY, lpSubKey: *const WCHAR) -> LSTATUS;

    // —— 账户 ——
    pub fn GetUserNameW(lpBuffer: *mut WCHAR, pcbBuffer: *mut DWORD) -> BOOL;
    pub fn LookupAccountNameW(
        lpSystemName: *const WCHAR,
        lpAccountName: *const WCHAR,
        Sid: *mut c_void,
        cbSid: *mut DWORD,
        ReferencedDomainName: *mut WCHAR,
        cchReferencedDomainName: *mut DWORD,
        peUse: *mut DWORD,
    ) -> BOOL;
    pub fn ConvertSidToStringSidW(Sid: *const c_void, StringSid: *mut *mut WCHAR) -> BOOL;
}

#[link(name = "secur32")]
extern "system" {
    pub fn GetUserNameExW(NameFormat: DWORD, lpBuffer: *mut WCHAR, nSize: *mut DWORD) -> BOOL;
}

#[link(name = "iphlpapi")]
extern "system" {
    pub fn GetAdaptersAddresses(
        Family: DWORD,
        Flags: DWORD,
        Reserved: *mut c_void,
        AdapterAddresses: *mut IP_ADAPTER_ADDRESSES,
        SizePointer: *mut ULONG,
    ) -> ULONG;
    pub fn GetTcpTable2(pTcpTable: *mut c_void, pdwSize: *mut DWORD, bOrder: BOOL) -> DWORD;
    pub fn GetTcp6Table2(pTcpTable: *mut c_void, pdwSize: *mut DWORD, bOrder: BOOL) -> DWORD;
}

// ===========================================================================
// 截图相关：user32 / gdi32 / dwmapi
// ===========================================================================

// —— 消息与常量 ——
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const EN_CHANGE: u32 = 0x0300; // 编辑框文本变化通知 (WM_COMMAND code)
pub const MOVEFILE_REPLACE_EXISTING: u32 = 0x0000_0001;
pub const MOVEFILE_COPY_ALLOWED: u32 = 0x0000_0002;
pub const MOVEFILE_WRITE_THROUGH: u32 = 0x0000_0008;
pub const WM_DPICHANGED: u32 = 0x02E0;
pub const WM_GETMINMAXINFO: u32 = 0x0024;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_NOCOPYBITS: u32 = 0x0100;
pub const WS_MAXIMIZEBOX: DWORD = 0x0001_0000;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONDOWN: u32 = 0x0204;
pub const WM_NCCREATE: u32 = 0x0081;
pub const VK_ESCAPE: usize = 27;
pub const MK_LBUTTON: usize = 0x0001;

pub const WS_POPUP: DWORD = 0x8000_0000;
pub const WS_EX_TOPMOST: DWORD = 0x0000_0008;
pub const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;
pub const GWLP_USERDATA: i32 = -21;
pub const SW_SHOW: i32 = 5;

pub const SRCCOPY: u32 = 0x00CC_0020;
pub const BI_RGB: DWORD = 0;
pub const DIB_RGB_COLORS: u32 = 0;
pub const PW_RENDERFULLCONTENT: u32 = 2;
pub const PS_SOLID: i32 = 0;
pub const TRANSPARENT: i32 = 1;
pub const NULL_BRUSH: i32 = 5;
pub const DEFAULT_GUI_FONT: i32 = 17;
pub const DI_NORMAL: u32 = 0x0003;
pub const CURSOR_SHOWING: DWORD = 0x0000_0001;
pub const IDC_CROSS: usize = 32515;

// 剪贴板
pub const CF_DIB: u32 = 8;
pub const GMEM_MOVEABLE: UINT = 0x0002;

// GetSystemMetrics
pub const SM_XVIRTUALSCREEN: i32 = 76;
pub const SM_YVIRTUALSCREEN: i32 = 77;
pub const SM_CXVIRTUALSCREEN: i32 = 78;
pub const SM_CYVIRTUALSCREEN: i32 = 79;
pub const SM_CMONITORS: i32 = 80;

// DWM
pub const DWMWA_EXTENDED_FRAME_BOUNDS: DWORD = 9;

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

/// 带 lPrivate 的完整 MSG（部分 SDK 头文件省略该字段；
/// 多声明字段只会多分配内存，可避免缓冲区溢出）
#[repr(C)]
pub struct MSG {
    pub hwnd: isize,
    pub message: u32,
    pub wParam: usize,
    pub lParam: isize,
    pub time: DWORD,
    pub pt: POINT,
    pub lPrivate: DWORD,
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpFnWndProc: WNDPROC,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HANDLE,
    pub hIcon: HANDLE,
    pub hCursor: HANDLE,
    pub hbrBackground: HANDLE,
    pub lpszMenuName: *const WCHAR,
    pub lpszClassName: *const WCHAR,
    pub hIconSm: HANDLE,
}

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: isize,
    pub fErase: BOOL,
    pub rcPaint: RECT,
    pub fRestore: BOOL,
    pub fIncUpdate: BOOL,
    pub rgbReserved: [BYTE; 32],
}

#[repr(C)]
pub struct MONITORINFOEXW {
    pub cbSize: DWORD,
    pub rcMonitor: RECT,
    pub rcWork: RECT,
    pub dwFlags: DWORD,
    pub szDevice: [WCHAR; 32],
}

#[repr(C)]
pub struct CURSORINFO {
    pub cbSize: DWORD,
    pub flags: DWORD,
    pub ptScreenPos: POINT,
    pub hCursor: HANDLE,
}

#[repr(C)]
pub struct ICONINFO {
    pub fIcon: BOOL,
    pub xHotspot: DWORD,
    pub yHotspot: DWORD,
    pub hbmMask: HANDLE,
    pub hbmColor: HANDLE,
}

#[repr(C)]
pub struct BITMAPINFOHEADER {
    pub biSize: DWORD,
    pub biWidth: i32,
    pub biHeight: i32,
    pub biPlanes: WORD,
    pub biBitCount: WORD,
    pub biCompression: DWORD,
    pub biSizeImage: DWORD,
    pub biXPelsPerMeter: i32,
    pub biYPelsPerMeter: i32,
    pub biClrUsed: DWORD,
    pub biClrImportant: DWORD,
}

#[repr(C)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [DWORD; 1],
}

#[repr(C)]
pub struct SHFILEINFOW {
    pub hIcon: HANDLE,
    pub iIcon: i32,
    pub dwAttributes: DWORD,
    pub szDisplayName: [u16; 260],
    pub szTypeName: [u16; 80],
}

#[repr(C)]
pub struct BITMAP {
    pub bmType: i32,
    pub bmWidth: i32,
    pub bmHeight: i32,
    pub bmWidthBytes: i32,
    pub bmPlanes: WORD,
    pub bmBitsPixel: WORD,
    pub bmBits: *mut core::ffi::c_void,
    pub bmSizeImage: DWORD,
    pub bmReserved1: DWORD,
    pub bmReserved2: DWORD,
}

pub const SHGFI_ICON: u32 = 0x0000_0100;
pub const SHGFI_LARGEICON: u32 = 0x0000_0000;
pub const SHGFI_SMALLICON: u32 = 0x0000_0001;
pub const SHGFI_USEFILEATTRIBUTES: u32 = 0x0000_0010;

/// 与 Windows SDK 一致：#pragma pack(2)，总大小14字节
#[repr(C, packed(2))]
#[derive(Clone, Copy)]
pub struct BITMAPFILEHEADER {
    pub bfType: WORD,
    pub bfSize: DWORD,
    pub bfReserved1: WORD,
    pub bfReserved2: WORD,
    pub bfOffBits: DWORD,
}

type WNDPROC = Option<extern "system" fn(isize, u32, usize, isize) -> isize>;
type MONITOR_ENUM_PROC = Option<extern "system" fn(isize, isize, *const RECT, isize) -> BOOL>;

#[link(name = "user32")]
extern "system" {
    pub fn GetDC(hWnd: isize) -> isize;
    pub fn ReleaseDC(hWnd: isize, hdc: isize) -> i32;
    pub fn GetForegroundWindow() -> isize;
    pub fn EnumWindows(
        lpEnumFunc: Option<extern "system" fn(isize, isize) -> BOOL>,
        lParam: isize,
    ) -> BOOL;
    pub fn GetWindowThreadProcessId(hWnd: isize, lpdwProcessId: *mut u32) -> u32;
    pub fn GetWindowTextW(hWnd: isize, lpString: *mut WCHAR, nMaxCount: i32) -> i32;
    pub fn GetWindowTextLengthW(hWnd: isize) -> i32;
    pub fn GetWindowRect(hWnd: isize, lpRect: *mut RECT) -> BOOL;
    pub fn IsWindow(hWnd: isize) -> BOOL;
    pub fn IsIconic(hWnd: isize) -> BOOL;
    pub fn IsWindowVisible(hWnd: isize) -> BOOL;
    pub fn PrintWindow(hWnd: isize, hdcBlt: isize, nFlags: DWORD) -> BOOL;
    pub fn GetSystemMetrics(nIndex: i32) -> i32;

    pub fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> WORD;
    #[allow(clippy::too_many_arguments)]
    pub fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: *const WCHAR,
        lpWindowName: *const WCHAR,
        dwStyle: DWORD,
        X: i32,
        Y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: isize,
        hMenu: HANDLE,
        hInstance: HANDLE,
        lpParam: *mut c_void,
    ) -> isize;
    pub fn DefWindowProcW(hWnd: isize, Msg: u32, wParam: usize, lParam: isize) -> isize;
    pub fn DestroyWindow(hWnd: isize) -> BOOL;
    pub fn ShowWindow(hWnd: isize, nCmdShow: i32) -> BOOL;
    pub fn SetForegroundWindow(hWnd: isize) -> BOOL;
    pub fn PostQuitMessage(nExitCode: i32);
    pub fn GetMessageW(
        lpMsg: *mut MSG,
        hWnd: isize,
        wMsgFilterMin: DWORD,
        wMsgFilterMax: DWORD,
    ) -> i32;
    pub fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(lpMsg: *const MSG) -> isize;
    pub fn BeginPaint(hWnd: isize, lpPaint: *mut PAINTSTRUCT) -> isize;
    pub fn EndPaint(hWnd: isize, lpPaint: *const PAINTSTRUCT) -> BOOL;
    pub fn InvalidateRect(hWnd: isize, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    pub fn GetClientRect(hWnd: isize, lpRect: *mut RECT) -> BOOL;
    pub fn UpdateWindow(hWnd: isize) -> BOOL;
    pub fn SetCapture(hWnd: isize) -> isize;
    pub fn ReleaseCapture() -> BOOL;
    pub fn LoadCursorW(hInstance: isize, lpCursorName: *const usize) -> isize;
    pub fn SetWindowLongPtrW(hWnd: isize, nIndex: i32, dwNewLong: isize) -> isize;
    pub fn GetWindowLongPtrW(hWnd: isize, nIndex: i32) -> isize;
    pub fn GetParent(hWnd: isize) -> isize;
    pub fn EnumDisplayMonitors(
        hdc: isize,
        lprcClip: *const RECT,
        lpfnEnum: MONITOR_ENUM_PROC,
        dwData: isize,
    ) -> BOOL;
    pub fn GetMonitorInfoW(hMonitor: isize, lpmi: *mut MONITORINFOEXW) -> BOOL;
    pub fn OpenClipboard(hWndNewOwner: isize) -> BOOL;
    pub fn CloseClipboard() -> BOOL;
    pub fn EmptyClipboard() -> BOOL;
    pub fn SetClipboardData(uFormat: u32, hMem: HANDLE) -> HANDLE;
    pub fn IsClipboardFormatAvailable(format: u32) -> BOOL;
    pub fn GetCursorInfo(pci: *mut CURSORINFO) -> BOOL;
    pub fn GetIconInfo(hIcon: HANDLE, piconinfo: *mut ICONINFO) -> BOOL;
    pub fn DestroyIcon(hIcon: HANDLE) -> BOOL;
    pub fn DrawIconEx(
        hdc: isize,
        xLeft: i32,
        yTop: i32,
        hIcon: isize,
        cxWidth: i32,
        cyWidth: i32,
        istepIfAniCur: DWORD,
        hbrFlickerFreeDraw: HANDLE,
        diFlags: DWORD,
    ) -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateCompatibleDC(hdc: isize) -> isize;
    pub fn CreateCompatibleBitmap(hdc: isize, cx: i32, cy: i32) -> isize;
    pub fn DeleteDC(hdc: isize) -> BOOL;
    pub fn DeleteObject(hObject: isize) -> BOOL;
    pub fn GetObjectW(hObject: HANDLE, c: i32, pvBuffer: *mut core::ffi::c_void) -> i32;
    pub fn GetDIBits(
        hdc: isize,
        hbmp: HANDLE,
        uStartScan: u32,
        cScanLines: u32,
        lpvBits: *mut core::ffi::c_void,
        lpbi: *mut BITMAPINFO,
        uUsage: u32,
    ) -> i32;
    pub fn SelectObject(hdc: isize, h: isize) -> isize;
    pub fn BitBlt(
        hdc: isize,
        nXDest: i32,
        nYDest: i32,
        nWidth: i32,
        nHeight: i32,
        hdcSrc: isize,
        nXSrc: i32,
        nYSrc: i32,
        dwRop: DWORD,
    ) -> BOOL;
    pub fn CreateDIBSection(
        hdc: isize,
        pbmi: *const BITMAPINFO,
        iUsage: DWORD,
        ppvBits: *mut *mut c_void,
        hSection: HANDLE,
        dwOffset: DWORD,
    ) -> HANDLE;
    pub fn CreatePen(iStyle: i32, cWidth: i32, color: DWORD) -> isize;
    pub fn Rectangle(hdc: isize, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    pub fn MoveToEx(hdc: isize, x: i32, y: i32, lpPoint: *mut POINT) -> BOOL;
    pub fn LineTo(hdc: isize, x: i32, y: i32) -> BOOL;
    pub fn SetBkMode(hdc: isize, iBkMode: i32) -> i32;
    pub fn SetTextColor(hdc: isize, color: DWORD) -> DWORD;
    pub fn TextOutW(hdc: isize, nXStart: i32, nYStart: i32, lpString: *const WCHAR, c: i32)
        -> BOOL;
    pub fn GetStockObject(i: i32) -> isize;
}

#[link(name = "dwmapi")]
extern "system" {
    pub fn DwmGetWindowAttribute(
        hwnd: isize,
        dwAttribute: DWORD,
        pvAttribute: *mut c_void,
        cbAttribute: DWORD,
    ) -> i32;
}

// ===========================================================================
// 图形界面 (GUI): 通用控件 / 公共对话框 / 窗口管理
// ===========================================================================

// —— 消息 ——
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_NOTIFY: u32 = 0x004E;
pub const WM_SETFONT: u32 = 0x0030;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
pub const WM_SETTEXT: u32 = 0x000C;
pub const WM_GETTEXT: u32 = 0x000D;
pub const WM_GETTEXTLENGTH: u32 = 0x000E;
pub const IMAGE_BITMAP: usize = 0;

// —— 通知码 ——
pub const BN_CLICKED: i32 = 0;
pub const CBN_SELCHANGE: i32 = 1;
pub const NM_CLICK: i32 = -2;
pub const NM_DBLCLK: i32 = -3;
pub const LVN_ITEMCHANGED: i32 = -101;
pub const LVN_COLUMNCLICK: i32 = -108;
pub const LVN_ITEMACTIVATE: i32 = -114;

// —— 窗口样式 ——
pub const WS_OVERLAPPED: DWORD = 0x0000_0000;
pub const WS_CAPTION: DWORD = 0x00C0_0000;
pub const WS_SYSMENU: DWORD = 0x0008_0000;
pub const WS_MINIMIZEBOX: DWORD = 0x0002_0000;
pub const WS_THICKFRAME: DWORD = 0x0004_0000;
pub const WS_CHILD: DWORD = 0x4000_0000;
pub const WS_VISIBLE: DWORD = 0x1000_0000;
pub const WS_BORDER: DWORD = 0x0080_0000;
pub const WS_VSCROLL: DWORD = 0x0020_0000;
pub const WS_HSCROLL: DWORD = 0x0010_0000;
pub const WS_TABSTOP: DWORD = 0x0001_0000;
pub const WS_EX_CLIENTEDGE: DWORD = 0x0000_0200;
pub const GWL_STYLE: i32 = -16;
pub const GWL_ID: i32 = -12;
pub const SW_HIDE: i32 = 0;
pub const SW_SHOWNORMAL: i32 = 1;

// —— 按钮 / 复选 ——
pub const BS_PUSHBUTTON: DWORD = 0x0000_0000;
pub const BS_AUTOCHECKBOX: DWORD = 0x0000_0003;
pub const BS_AUTORADIOBUTTON: DWORD = 0x0000_0009;
pub const WS_GROUP: DWORD = 0x0002_0000;
pub const BS_GROUPBOX: DWORD = 0x0000_0007;
pub const BM_GETCHECK: u32 = 0x00F0;
pub const BM_SETCHECK: u32 = 0x00F1;
pub const BST_UNCHECKED: isize = 0;
pub const BST_CHECKED: isize = 1;

// —— 编辑框 ——
pub const ES_LEFT: DWORD = 0x0000;
pub const ES_AUTOHSCROLL: DWORD = 0x0080;
pub const ES_MULTILINE: DWORD = 0x0004;
pub const ES_AUTOVSCROLL: DWORD = 0x0040;
pub const ES_READONLY: DWORD = 0x0800;
pub const ES_WANTRETURN: DWORD = 0x1000;
pub const EM_SETSEL: u32 = 0x00B1;
pub const EM_REPLACESEL: u32 = 0x00C2;

// —— 静态文本 ——
pub const SS_LEFT: DWORD = 0x0000_0000;
pub const SS_LEFTNOWORDWRAP: DWORD = 0x0000_000C;
pub const SS_BITMAP: DWORD = 0x0000_000E;
pub const STM_SETIMAGE: u32 = 0x0172;

// —— 下拉框 ——
pub const CBS_DROPDOWNLIST: DWORD = 0x0003;
pub const CBS_HASSTRINGS: DWORD = 0x0200;
pub const CB_ADDSTRING: u32 = 0x0143;
pub const CB_GETCOUNT: u32 = 0x0146;
pub const CB_GETCURSEL: u32 = 0x0147;
pub const CB_GETLBTEXT: u32 = 0x0148;
pub const CB_RESETCONTENT: u32 = 0x014B;
pub const CB_SETCURSEL: u32 = 0x014E;

// —— 消息框 ——
pub const MB_OK: u32 = 0x0000_0000;
pub const MB_OKCANCEL: u32 = 0x0000_0001;
pub const MB_YESNO: u32 = 0x0000_0004;
pub const MB_ICONERROR: u32 = 0x0000_0010;
pub const MB_ICONINFORMATION: u32 = 0x0000_0040;
pub const MB_ICONWARNING: u32 = 0x0000_0030;
pub const MB_TASKMODAL: u32 = 0x0000_2000;
pub const IDOK: i32 = 1;
pub const IDCANCEL: i32 = 2;
pub const IDYES: i32 = 6;
pub const IDNO: i32 = 7;

// —— 列表视图 (SysListView32) ——
pub const LVS_REPORT: DWORD = 0x0001;
pub const LVS_SHOWSELALWAYS: DWORD = 0x0008;
pub const LVS_NOSORTHEADER: DWORD = 0x8000;
pub const LVS_EX_GRIDLINES: u32 = 0x0000_0001;
pub const LVS_EX_FULLROWSELECT: u32 = 0x0000_0020;
pub const LVIF_STATE: u32 = 0x0008;
pub const LVS_EX_CHECKBOXES: u32 = 0x0000_0004;
pub const LVM_SETITEMSTATE: u32 = LVM_FIRST + 43;
pub const LVM_GETITEMSTATE: u32 = LVM_FIRST + 44;
pub const LVIS_STATEIMAGEMASK: u32 = 0xF000;
pub const LVM_FIRST: u32 = 0x1000;
pub const LVM_GETITEMCOUNT: u32 = LVM_FIRST + 4;
pub const LVM_DELETEALLITEMS: u32 = LVM_FIRST + 9;
pub const LVM_GETNEXTITEM: u32 = LVM_FIRST + 12;
pub const LVM_SETEXTENDEDLISTVIEWSTYLE: u32 = LVM_FIRST + 54;
pub const LVM_INSERTITEMW: u32 = LVM_FIRST + 77;
pub const LVM_SETITEMTEXTW: u32 = LVM_FIRST + 116;
pub const LVM_GETITEMTEXTW: u32 = LVM_FIRST + 115;
pub const LVM_INSERTCOLUMNW: u32 = LVM_FIRST + 97;
pub const LVM_SETCOLUMNWIDTH: u32 = LVM_FIRST + 30;
pub const LVIF_TEXT: u32 = 0x0001;
pub const LVCF_FMT: u32 = 0x0001;
pub const LVCF_WIDTH: u32 = 0x0002;
pub const LVCF_TEXT: u32 = 0x0004;
pub const LVCF_SUBITEM: u32 = 0x0008;
pub const LVCFMT_LEFT: i32 = 0;
pub const LVCFMT_RIGHT: i32 = 1;
pub const LVNI_SELECTED: u32 = 0x0002;

// —— 通用控件初始化 ——
pub const ICC_LISTVIEW_CLASSES: DWORD = 0x0001;
pub const ICC_TREEVIEW_CLASSES: DWORD = 0x0002;
pub const ICC_BAR_CLASSES: DWORD = 0x0004;
pub const ICC_TAB_CLASSES: DWORD = 0x0008;
pub const ICC_STANDARD_CLASSES: DWORD = 0x4000;

// —— 公共文件对话框 ——
pub const OFN_OVERWRITEPROMPT: DWORD = 0x0000_0002;
pub const OFN_HIDEREADONLY: DWORD = 0x0000_0004;
pub const OFN_NOCHANGEDIR: DWORD = 0x0000_0008;
pub const OFN_PATHMUSTEXIST: DWORD = 0x0000_0800;
pub const OFN_FILEMUSTEXIST: DWORD = 0x0000_1000;

// —— 资源 ——
pub const IDC_ARROW_RES: usize = 32512;
pub const IDI_APPLICATION_RES: usize = 32512;

// —— 结构体 ——
#[repr(C)]
pub struct NMHDR {
    pub hwndFrom: isize,
    pub idFrom: usize,
    pub code: i32,
}

#[repr(C)]
pub struct LVITEMW {
    pub mask: u32,
    pub iItem: i32,
    pub iSubItem: i32,
    pub state: u32,
    pub stateMask: u32,
    pub pszText: *mut WCHAR,
    pub cchTextMax: i32,
    pub iImage: i32,
    pub lParam: isize,
    pub iIndent: i32,
    pub iGroupId: i32,
    pub cColumns: u32,
    pub puColumns: *mut u32,
    pub piColFmt: *mut i32,
    pub iGroup: i32,
}

#[repr(C)]
pub struct LVCOLUMNW {
    pub mask: u32,
    pub fmt: i32,
    pub cx: i32,
    pub pszText: *mut WCHAR,
    pub cchTextMax: i32,
    pub iSubItem: i32,
    pub iImage: i32,
    pub iOrder: i32,
    pub cxMin: i32,
    pub cxDefault: i32,
    pub cxIdeal: i32,
}

#[repr(C)]
pub struct INITCOMMONCONTROLSEX {
    pub dwSize: DWORD,
    pub dwICC: DWORD,
}

#[repr(C)]
pub struct OPENFILENAMEW {
    pub lStructSize: DWORD,
    pub hwndOwner: isize,
    pub hInstance: isize,
    pub lpstrFilter: *const WCHAR,
    pub lpstrCustomFilter: *mut WCHAR,
    pub nMaxCustFilter: DWORD,
    pub nFilterIndex: DWORD,
    pub lpstrFile: *mut WCHAR,
    pub nMaxFile: DWORD,
    pub lpstrFileTitle: *mut WCHAR,
    pub nMaxFileTitle: DWORD,
    pub lpstrInitialDir: *const WCHAR,
    pub lpstrTitle: *const WCHAR,
    pub Flags: DWORD,
    pub nFileOffset: WORD,
    pub nFileExtension: WORD,
    pub lpstrDefExt: *const WCHAR,
    pub lCustData: isize,
    pub lpfnHook: isize,
    pub lpTemplateName: *const WCHAR,
    pub pvReserved: *mut c_void,
    pub dwReserved: DWORD,
    pub FlagsEx: DWORD,
}

// —— 函数 ——
// 4.8: InitCommonControlsEx 不再静态导入 comctl32 (导入表在进程启动时即按
// 默认上下文预加载系统 v5, 会使运行时激活的 v6 上下文失效);
// 改由 main 在激活 v6 上下文后 LoadLibraryW + GetProcAddress 动态解析。

#[link(name = "comdlg32")]
extern "system" {
    pub fn GetOpenFileNameW(lpofn: *mut OPENFILENAMEW) -> BOOL;
    pub fn GetSaveFileNameW(lpofn: *mut OPENFILENAMEW) -> BOOL;
}

// user32 GUI 补充
#[link(name = "user32")]
extern "system" {
    pub fn SendMessageW(hWnd: isize, Msg: u32, wParam: usize, lParam: isize) -> isize;
    pub fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
    pub fn GetDpiForWindow(hWnd: isize) -> u32;
    pub fn GetDpiForSystem() -> u32;
    pub fn SetWindowPos(
        hWnd: isize,
        hWndInsertAfter: isize,
        X: i32,
        Y: i32,
        cx: i32,
        cy: i32,
        uFlags: u32,
    ) -> BOOL;
    pub fn ScreenToClient(hWnd: isize, lpPoint: *mut POINT) -> BOOL;
    pub fn SetWindowTextW(hWnd: isize, lpString: *const WCHAR) -> BOOL;
    pub fn EnableWindow(hWnd: isize, bEnable: BOOL) -> BOOL;
    pub fn MoveWindow(
        hWnd: isize,
        X: i32,
        Y: i32,
        nWidth: i32,
        nHeight: i32,
        bRepaint: BOOL,
    ) -> BOOL;
    pub fn SetFocus(hWnd: isize) -> isize;
    pub fn AdjustWindowRectEx(
        lpRect: *mut RECT,
        dwStyle: DWORD,
        bMenu: BOOL,
        dwExStyle: DWORD,
    ) -> BOOL;
    pub fn MessageBoxW(
        hWnd: isize,
        lpText: *const WCHAR,
        lpCaption: *const WCHAR,
        uType: u32,
    ) -> i32;
    pub fn FillRect(hDC: isize, lprc: *const RECT, hbr: isize) -> i32;
    pub fn LoadIconW(hInstance: isize, lpIconName: *const usize) -> isize;
}

// gdi32 GUI 补充
#[link(name = "gdi32")]
extern "system" {
    pub fn StretchDIBits(
        hdc: isize,
        xDest: i32,
        yDest: i32,
        wDest: i32,
        hDest: i32,
        xSrc: i32,
        ySrc: i32,
        wSrc: i32,
        hSrc: i32,
        lpvBits: *const c_void,
        lpbmi: *const BITMAPINFO,
        iUsage: DWORD,
        dwRop: DWORD,
    ) -> i32;
    pub fn SetStretchBltMode(hdc: isize, mode: i32) -> i32;
    pub fn CreateSolidBrush(color: DWORD) -> isize;
}

// ---------------------------------------------------------------------------
// 编译期布局断言（x86/x64 Windows）
// ---------------------------------------------------------------------------
const _: () = {
    const X64: bool = std::mem::size_of::<usize>() == 8;
    assert!(std::mem::size_of::<MEMORYSTATUSEX>() == 64);
    assert!(std::mem::size_of::<SYSTEM_INFO>() == if X64 { 48 } else { 36 });
    assert!(std::mem::size_of::<OSVERSIONINFOEXW>() == 540);
    assert!(std::mem::size_of::<PROCESSENTRY32W>() == if X64 { 568 } else { 556 });
    assert!(std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() == if X64 { 80 } else { 44 });
    assert!(std::mem::size_of::<SERVICE_STATUS>() == 28);
    assert!(std::mem::size_of::<SERVICE_STATUS_PROCESS>() == 36);
    assert!(std::mem::size_of::<ENUM_SERVICE_STATUSW>() == if X64 { 48 } else { 36 });
    assert!(std::mem::size_of::<MIB_TCPROW2>() == 28);
    assert!(std::mem::size_of::<MIB_TCP6ROW2>() == 60);
    assert!(std::mem::size_of::<SOCKET_ADDRESS>() == if X64 { 16 } else { 8 });
    assert!(std::mem::size_of::<IP_ADAPTER_UNICAST_ADDRESS>() == if X64 { 64 } else { 52 });
    assert!(std::mem::size_of::<IP_ADAPTER_ADDRESSES>() == if X64 { 184 } else { 144 });
    // 截图相关
    assert!(std::mem::size_of::<RECT>() == 16);
    assert!(std::mem::size_of::<POINT>() == 8);
    assert!(std::mem::size_of::<MSG>() == if X64 { 48 } else { 32 });
    assert!(std::mem::size_of::<WNDCLASSEXW>() == if X64 { 80 } else { 48 });
    assert!(std::mem::size_of::<PAINTSTRUCT>() == if X64 { 72 } else { 64 });
    assert!(std::mem::size_of::<MONITORINFOEXW>() == 104);
    assert!(std::mem::size_of::<CURSORINFO>() == if X64 { 24 } else { 20 });
    assert!(std::mem::size_of::<ICONINFO>() == if X64 { 32 } else { 20 });
    assert!(std::mem::size_of::<BITMAPINFOHEADER>() == 40);
    assert!(std::mem::size_of::<BITMAPFILEHEADER>() == 14);
    // GUI 相关
    assert!(std::mem::size_of::<NMHDR>() == if X64 { 24 } else { 12 });
    assert!(std::mem::size_of::<LVITEMW>() == if X64 { 88 } else { 60 });
    assert!(std::mem::size_of::<LVCOLUMNW>() == if X64 { 56 } else { 44 });
    assert!(std::mem::size_of::<INITCOMMONCONTROLSEX>() == 8);
    assert!(std::mem::size_of::<OPENFILENAMEW>() == if X64 { 152 } else { 88 });
};

// ===========================================================================
// 实用工具: 文件查找 / Ping / DNS / Shell
// ===========================================================================

// —— 常量 ——
pub const ERROR_FILE_NOT_FOUND: u32 = 2;
pub const ERROR_PATH_NOT_FOUND: u32 = 3;
pub const ERROR_NO_MORE_FILES: u32 = 18;
pub const FILE_ATTRIBUTE_DIRECTORY: DWORD = 0x0000_0010;
pub const FILE_ATTRIBUTE_REPARSE_POINT: DWORD = 0x0000_0400;

pub const DNS_TYPE_A: u16 = 1;
pub const DNS_TYPE_NS: u16 = 2;
pub const DNS_TYPE_PTR: u16 = 12;
pub const DNS_TYPE_CNAME: u16 = 5;
pub const DNS_TYPE_MX: u16 = 15;
pub const DNS_TYPE_TXT: u16 = 16;
pub const DNS_TYPE_AAAA: u16 = 28;
pub const DNS_QUERY_BYPASS_CACHE: DWORD = 0x0000_0008;
pub const DNS_FREE_RECORD_LIST: u32 = 1; // DnsFreeType: DnsFreeRecordList
pub const IP_SUCCESS: DWORD = 0;
pub const BIF_RETURNONLYFSDIRS: DWORD = 0x0000_0001;

// —— 结构体 ——

/// WIN32_FIND_DATAW: 与 Windows 头文件逐字段同布局, x86/x64 均为 592 字节。
/// 时间字段用既有 FILETIME (两个 DWORD, 对齐 4) —— 若写成 u64, repr(C)
/// 会按 8 对齐插入填充, 偏移将与 Windows 头文件不一致
#[repr(C)]
pub struct WIN32_FIND_DATAW {
    pub dwFileAttributes: DWORD,
    pub ftCreationTime: FILETIME,
    pub ftLastAccessTime: FILETIME,
    pub ftLastWriteTime: FILETIME,
    pub nFileSizeHigh: DWORD,
    pub nFileSizeLow: DWORD,
    pub dwReserved0: DWORD,
    pub dwReserved1: DWORD,
    pub cFileName: [WCHAR; 260],
    pub cAlternateFileName: [WCHAR; 14],
}

/// IP_OPTION_INFORMATION (ipexport.h)。OptionsData 是指针，结构本身按
/// 目标指针宽度对齐；ICMP_ECHO_REPLY 中的 Options 是该结构的值，不是指针。
#[repr(C)]
pub struct IP_OPTION_INFORMATION {
    pub Ttl: u8,
    pub Tos: u8,
    pub Flags: u8,
    pub OptionsSize: u8,
    pub OptionsData: *mut u8,
}

/// ICMP_ECHO_REPLY (iphlpapi)。DataSize/Reserved 均为 USHORT；Options 为
/// 内嵌 IP_OPTION_INFORMATION，x64/ x86 的总大小分别为 40/28 字节。
#[repr(C)]
pub struct ICMP_ECHO_REPLY {
    pub Address: u32,
    pub Status: u32,
    pub RoundTripTime: u32,
    pub DataSize: u16,
    pub Reserved: u16,
    pub Data: *mut c_void,
    pub Options: IP_OPTION_INFORMATION,
}

/// DNS_TXT_DATAW: `pStringArray` 是记录 Data 内的内联 `PWSTR[]`，
/// 不是另一个指针。只声明 C 中的首个元素；读取多个元素时必须从
/// `DNS_RECORDW` 原始存储取地址，不能把结构复制到局部变量后继续越界读取。
#[repr(C)]
#[derive(Copy, Clone)]
pub struct DNS_TXT_DATA {
    pub dwStringCount: DWORD,
    pub pStringArray: [*mut WCHAR; 1],
}
#[repr(C)]
#[derive(Copy, Clone)]
pub struct DNS_MX_DATA {
    pub pNameExchange: *mut WCHAR,
    pub wPreference: WORD,
    pub Pad: WORD,
}

/// DNS 记录 Data 联合: 只声明本项目用到的成员
#[repr(C)]
#[derive(Copy, Clone)]
pub union DNS_DATA_UNION {
    pub a: DWORD,
    pub aaaa: [u8; 16],
    pub host: *mut WCHAR,
    pub txt: DNS_TXT_DATA,
    pub mx: DNS_MX_DATA,
}

/// DNS_RECORDW (windns.h): 头部偏移与 SDK 一致; Data 联合按需读取
#[repr(C)]
pub struct DNS_RECORDW {
    pub pNext: *mut DNS_RECORDW,
    pub pName: *const WCHAR,
    pub wType: WORD,
    pub wDataLength: WORD,
    pub Flags: DWORD,
    pub dwTtl: DWORD,
    pub dwReserved: DWORD,
    pub Data: DNS_DATA_UNION,
}

/// BROWSEINFOW (shlobj.h): x64 64 字节, x86 32 字节
#[repr(C)]
pub struct BROWSEINFOW {
    pub hwndOwner: isize,
    pub pidlRoot: *mut c_void,
    pub pszDisplayName: *mut WCHAR,
    pub lpszTitle: *const WCHAR,
    pub ulFlags: DWORD,
    pub lpfn: *mut c_void,
    pub lParam: isize,
    pub iImage: i32,
}

// —— 函数 ——

#[link(name = "kernel32")]
extern "system" {
    pub fn FindFirstFileW(
        lpFileName: *const WCHAR,
        lpFindFileData: *mut WIN32_FIND_DATAW,
    ) -> HANDLE;
    pub fn FindNextFileW(hFindFile: HANDLE, lpFindFileData: *mut WIN32_FIND_DATAW) -> BOOL;
    pub fn FindClose(hFindFile: HANDLE) -> BOOL;
    pub fn DeleteFileW(lpFileName: *const WCHAR) -> BOOL;
}

#[link(name = "iphlpapi")]
extern "system" {
    pub fn IcmpCreateFile() -> HANDLE;
    pub fn IcmpCloseHandle(IcmpHandle: HANDLE) -> BOOL;
    pub fn IcmpSendEcho(
        IcmpHandle: HANDLE,
        DestinationAddress: u32,
        RequestData: *const c_void,
        RequestSize: WORD,
        RequestOptions: *mut c_void,
        ReplyBuffer: *mut c_void,
        ReplySize: DWORD,
        Timeout: DWORD,
    ) -> DWORD;
}

#[link(name = "dnsapi")]
extern "system" {
    pub fn DnsQuery_W(
        pszName: *const WCHAR,
        wType: WORD,
        dwOptions: DWORD,
        pExtra: *mut c_void,
        ppQueryResults: *mut *mut DNS_RECORDW,
        pReserved: *mut c_void,
    ) -> DWORD;
    pub fn DnsRecordListFree(pDnsRecord: *mut DNS_RECORDW, FreeType: u32);
}

#[link(name = "shell32")]
extern "system" {
    pub fn ShellExecuteW(
        hwnd: isize,
        lpOperation: *const WCHAR,
        lpFile: *const WCHAR,
        lpParameters: *const WCHAR,
        lpDirectory: *const WCHAR,
        nShowCmd: i32,
    ) -> isize;
    pub fn SHBrowseForFolderW(lpbi: *const BROWSEINFOW) -> *mut c_void;
    pub fn SHFileOperationW(lpFileOp: *mut SHFILEOPSTRUCTW) -> i32;
    pub fn SHGetPathFromIDListW(pidl: *const c_void, pszPath: *mut WCHAR) -> BOOL;
    pub fn SHGetFileInfoW(
        pszPath: *const WCHAR,
        dwFileAttributes: DWORD,
        psfi: *mut SHFILEINFOW,
        cbFileInfo: DWORD,
        uFlags: u32,
    ) -> usize;
    pub fn SHGetKnownFolderPath(
        rfid: *const GUID,
        dwFlags: DWORD,
        hToken: HANDLE,
        ppszPath: *mut *mut WCHAR,
    ) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    pub fn CoTaskMemFree(pv: *mut c_void);
}

const _: () = {
    const X64: bool = std::mem::size_of::<usize>() == 8;
    assert!(std::mem::size_of::<WIN32_FIND_DATAW>() == 592);
    assert!(std::mem::size_of::<IP_OPTION_INFORMATION>() == if X64 { 16 } else { 8 });
    assert!(std::mem::offset_of!(IP_OPTION_INFORMATION, OptionsData) == if X64 { 8 } else { 4 });
    assert!(std::mem::size_of::<ICMP_ECHO_REPLY>() == if X64 { 40 } else { 28 });
    assert!(std::mem::offset_of!(ICMP_ECHO_REPLY, DataSize) == 12);
    assert!(std::mem::offset_of!(ICMP_ECHO_REPLY, Reserved) == 14);
    assert!(std::mem::offset_of!(ICMP_ECHO_REPLY, Data) == 16);
    assert!(std::mem::offset_of!(ICMP_ECHO_REPLY, Options) == if X64 { 24 } else { 20 });
    assert!(std::mem::size_of::<BROWSEINFOW>() == if X64 { 64 } else { 32 });
    // DNS_RECORDW 头部偏移 (Data 联合大小与 SDK 可能不同, 但本项目仅按偏移读取)
    assert!(std::mem::offset_of!(DNS_RECORDW, pNext) == 0);
    assert!(std::mem::offset_of!(DNS_RECORDW, pName) == if X64 { 8 } else { 4 });
    assert!(std::mem::offset_of!(DNS_RECORDW, wType) == if X64 { 16 } else { 8 });
    assert!(std::mem::offset_of!(DNS_RECORDW, Flags) == if X64 { 20 } else { 12 });
    assert!(std::mem::offset_of!(DNS_RECORDW, dwTtl) == if X64 { 24 } else { 16 });
    assert!(std::mem::offset_of!(DNS_RECORDW, Data) == if X64 { 32 } else { 24 });
    assert!(std::mem::offset_of!(DNS_TXT_DATA, pStringArray) == if X64 { 8 } else { 4 });
    assert!(std::mem::offset_of!(DNS_MX_DATA, pNameExchange) == 0);
    assert!(std::mem::offset_of!(DNS_MX_DATA, wPreference) == if X64 { 8 } else { 4 });
    assert!(std::mem::size_of::<DNS_MX_DATA>() == if X64 { 16 } else { 8 });
};

// ---------------------------------------------------------------------------
// 第6次请求: 启动项增强 / 隐私清理 / 本地用户与组
// ---------------------------------------------------------------------------

// 服务启动类型 (ChangeServiceConfigW)
pub const SERVICE_CHANGE_CONFIG: DWORD = 0x0002;
pub const SERVICE_NO_CHANGE: DWORD = 0xFFFF_FFFF;
pub const SERVICE_BOOT_START: DWORD = 0;
pub const SERVICE_SYSTEM_START: DWORD = 1;
pub const SERVICE_AUTO_START: DWORD = 2;
pub const SERVICE_DEMAND_START: DWORD = 3;
pub const SERVICE_DISABLED: DWORD = 4;

// Net* (netapi32)
pub type NET_API_STATUS = DWORD;
pub const MAX_PREFERRED_LENGTH: DWORD = 0xFFFF_FFFF;
pub const USER_PRIV_USER: DWORD = 1;
pub const UF_SCRIPT: DWORD = 0x0001;
pub const UF_ACCOUNTDISABLE: DWORD = 0x0002;
pub const UF_PASSWD_NOTREQD: DWORD = 0x0008;
pub const UF_NORMAL_ACCOUNT: DWORD = 0x0200;
pub const UF_DONT_EXPIRE_PASSWD: DWORD = 0x10000;

// 回收站 (SHEmptyRecycleBinW)
pub const SHERB_NOCONFIRMATION: DWORD = 0x0000_0001;
pub const SHERB_NOPROGRESSUI: DWORD = 0x0000_0002;
pub const SHERB_NOSOUND: DWORD = 0x0000_0004;
/// HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND) — 回收站为空
pub const HRESULT_FILE_NOT_FOUND: i32 = 0x8007_0002u32 as i32;
/// HRESULT_FROM_WIN32(ERROR_ACCESS_DENIED)
pub const HRESULT_ACCESS_DENIED: i32 = 0x8007_0005u32 as i32;

#[repr(C)]
pub struct USER_INFO_1 {
    pub usri1_name: *mut WCHAR,
    pub usri1_password: *mut WCHAR,
    pub usri1_password_age: DWORD,
    pub usri1_priv: DWORD,
    pub usri1_home_dir: *mut WCHAR,
    pub usri1_comment: *mut WCHAR,
    pub usri1_flags: DWORD,
    pub usri1_script_path: *mut WCHAR,
}

#[repr(C)]
pub struct USER_INFO_1003 {
    pub usri1003_password: *mut WCHAR,
}

#[repr(C)]
pub struct USER_INFO_1008 {
    pub usri1008_flags: DWORD,
}

#[repr(C)]
pub struct LOCALGROUP_INFO_1 {
    pub lgrmi1_name: *mut WCHAR,
    pub lgrmi1_comment: *mut WCHAR,
}

#[repr(C)]
pub struct LOCALGROUP_MEMBERS_INFO_3 {
    pub lgrmi3_domainandname: *mut WCHAR,
}

// NetUserEnum 使用 PDWORD；本地组枚举接口使用 PDWORD_PTR（指针宽度）。
// 不要把三者的 resume_handle 类型混用，x64 上会产生 ABI 不匹配。
#[link(name = "netapi32")]
extern "system" {
    pub fn NetUserEnum(
        servername: *const WCHAR,
        level: DWORD,
        filter: DWORD,
        bufptr: *mut *mut u8,
        prefmaxlen: DWORD,
        entriesread: *mut DWORD,
        totalentries: *mut DWORD,
        resume_handle: *mut DWORD,
    ) -> NET_API_STATUS;
    pub fn NetUserAdd(
        servername: *const WCHAR,
        level: DWORD,
        buf: *const u8,
        parm_err: *mut DWORD,
    ) -> NET_API_STATUS;
    pub fn NetUserDel(servername: *const WCHAR, username: *const WCHAR) -> NET_API_STATUS;
    pub fn NetUserGetInfo(
        servername: *const WCHAR,
        username: *const WCHAR,
        level: DWORD,
        bufptr: *mut *mut u8,
    ) -> NET_API_STATUS;
    pub fn NetUserSetInfo(
        servername: *const WCHAR,
        username: *const WCHAR,
        level: DWORD,
        buf: *const u8,
        parm_err: *mut DWORD,
    ) -> NET_API_STATUS;
    pub fn NetLocalGroupEnum(
        servername: *const WCHAR,
        level: DWORD,
        bufptr: *mut *mut u8,
        prefmaxlen: DWORD,
        entriesread: *mut DWORD,
        totalentries: *mut DWORD,
        resume_handle: *mut DWORD_PTR,
    ) -> NET_API_STATUS;
    pub fn NetLocalGroupGetMembers(
        servername: *const WCHAR,
        groupname: *const WCHAR,
        level: DWORD,
        bufptr: *mut *mut u8,
        prefmaxlen: DWORD,
        entriesread: *mut DWORD,
        totalentries: *mut DWORD,
        resume_handle: *mut DWORD_PTR,
    ) -> NET_API_STATUS;
    pub fn NetLocalGroupAddMembers(
        servername: *const WCHAR,
        groupname: *const WCHAR,
        level: DWORD,
        buf: *const u8,
        totalentries: DWORD,
    ) -> NET_API_STATUS;
    pub fn NetLocalGroupDelMembers(
        servername: *const WCHAR,
        groupname: *const WCHAR,
        level: DWORD,
        buf: *const u8,
        totalentries: DWORD,
    ) -> NET_API_STATUS;
    pub fn NetApiBufferFree(buffer: *mut c_void) -> NET_API_STATUS;
}

#[link(name = "shell32")]
extern "system" {
    pub fn SHEmptyRecycleBinW(hwndOwner: isize, pszRootPath: *const WCHAR, dwFlags: DWORD) -> i32; // HRESULT
}

#[link(name = "dnsapi")]
extern "system" {
    pub fn DnsFlushResolverCache() -> BOOL;
}

#[link(name = "advapi32")]
extern "system" {
    pub fn ChangeServiceConfigW(
        hService: SC_HANDLE,
        dwServiceType: DWORD,
        dwStartType: DWORD,
        dwErrorControl: DWORD,
        lpBinaryPathName: *const WCHAR,
        lpLoadOrderGroup: *const WCHAR,
        lpdwTagId: *mut DWORD,
        lpDependencies: *const WCHAR,
        lpServiceStartName: *const WCHAR,
        lpPassword: *const WCHAR,
        lpDisplayName: *const WCHAR,
    ) -> BOOL;
}

// 结构体布局断言 (x86/x64)
const _: () = {
    const X64: bool = std::mem::size_of::<usize>() == 8;
    assert!(std::mem::size_of::<USER_INFO_1>() == if X64 { 56 } else { 32 });
    assert!(std::mem::offset_of!(USER_INFO_1, usri1_password_age) == if X64 { 16 } else { 8 });
    assert!(std::mem::offset_of!(USER_INFO_1, usri1_priv) == if X64 { 20 } else { 12 });
    assert!(std::mem::offset_of!(USER_INFO_1, usri1_home_dir) == if X64 { 24 } else { 16 });
    assert!(std::mem::offset_of!(USER_INFO_1, usri1_comment) == if X64 { 32 } else { 20 });
    assert!(std::mem::offset_of!(USER_INFO_1, usri1_flags) == if X64 { 40 } else { 24 });
    assert!(std::mem::offset_of!(USER_INFO_1, usri1_script_path) == if X64 { 48 } else { 28 });
    assert!(std::mem::size_of::<USER_INFO_1003>() == if X64 { 8 } else { 4 });
    assert!(std::mem::size_of::<USER_INFO_1008>() == 4);
    assert!(std::mem::size_of::<LOCALGROUP_INFO_1>() == if X64 { 16 } else { 8 });
    assert!(std::mem::size_of::<LOCALGROUP_MEMBERS_INFO_3>() == if X64 { 8 } else { 4 });
};

// ===========================================================================
// v0.2 追加绑定: 线程消息 / 提权 / 定时器 / 剪贴板监听 / 弹出菜单 / 格式化错误
// ===========================================================================

// --- 自定义窗口消息 (WM_APP+N) ---
pub const WM_APP: u32 = 0x8000;
pub const WM_APP_TASK_DONE: u32 = WM_APP + 1; // 工作线程结果 (lparam = Box<Done>)
pub const WM_APP_TASK_PROGRESS: u32 = WM_APP + 2; // 进度 (wparam=gen, lparam = Box<Progress>)
pub const WM_TIMER: u32 = 0x0113;
pub const WM_CLIPBOARDUPDATE: u32 = 0x031D;

// --- 定时器 ---
// --- 进程/令牌 (提权检测) ---
pub const TOKEN_QUERY: u32 = 0x0008;
pub const TOKEN_ADJUST_PRIVILEGES: u32 = 0x0020;
pub const TokenElevation: u32 = 20;
pub const SE_PRIVILEGE_ENABLED: u32 = 0x0000_0002;
pub const ERROR_NOT_ALL_ASSIGNED: u32 = 1300;
pub const ERROR_CANCELLED: u32 = 1223;
pub const ERROR_ACCESS_DENIED: u32 = 5;
pub const ERROR_SHARING_VIOLATION: u32 = 32;

#[repr(C)]
pub struct LUID {
    pub LowPart: u32,
    pub HighPart: i32,
}
#[repr(C)]
pub struct LUID_AND_ATTRIBUTES {
    pub Luid: LUID,
    pub Attributes: u32,
}
#[repr(C)]
pub struct TOKEN_PRIVILEGES {
    pub PrivilegeCount: u32,
    pub Privileges: LUID_AND_ATTRIBUTES,
}
#[repr(C)]
pub struct TOKEN_ELEVATION {
    pub TokenIsElevated: u32,
}
const _: () = assert!(std::mem::size_of::<TOKEN_PRIVILEGES>() == 16);
const _: () = assert!(std::mem::size_of::<TOKEN_ELEVATION>() == 4);

// --- 关机/重启 (ExitWindowsEx) ---
pub const EWX_SHUTDOWN: u32 = 0x0000_0001;
pub const EWX_REBOOT: u32 = 0x0000_0002;
pub const EWX_FORCE: u32 = 0x0000_0004;
pub const EWX_FORCEIFHUNG: u32 = 0x0000_0010;

// --- 剪贴板 ---
pub const CF_UNICODETEXT: u32 = 13;

// --- 弹出菜单 / 消息 (结果导出右键) ---
pub const MF_STRING: u32 = 0x0000_0000;
pub const MF_SEPARATOR: u32 = 0x0000_0800;
pub const MF_DISABLED: u32 = 0x0000_0002;
pub const MF_GRAYED: u32 = 0x0000_0001;
pub const TPM_RETURNCMD: u32 = 0x0100;
pub const TPM_RIGHTBUTTON: u32 = 0x0002;
pub const NM_RCLICK: i32 = -5;
pub const IDI_SHIELD_RES: usize = 32517;
pub const BM_SETIMAGE: u32 = 0x00F7;
pub const IMAGE_ICON: u32 = 1;
pub const SS_ICON: u32 = 0x0000_0003;

// --- TreeView (SysTreeView32, v0.3 4.2 占用分析) + 自绘占比条 ---
pub const TV_FIRST: u32 = 0x1100;
pub const TVM_INSERTITEMW: u32 = TV_FIRST + 50; // 0x1132
pub const TVM_DELETEITEM: u32 = TV_FIRST + 1;
pub const TVM_EXPAND: u32 = TV_FIRST + 2;
pub const TVM_GETITEMRECT: u32 = TV_FIRST + 4;
pub const TVM_GETNEXTITEM: u32 = TV_FIRST + 10;
pub const TVM_SELECTITEM: u32 = TV_FIRST + 11;
pub const TVM_GETITEMW: u32 = TV_FIRST + 62;

pub const TVIF_TEXT: u32 = 0x1;
pub const TVIF_PARAM: u32 = 0x4;
pub const TVIF_CHILDREN: u32 = 0x40;
pub const TVI_ROOT: isize = -0x10000;
pub const TVI_LAST: isize = -0xFFFE;
pub const TVI_FIRST: isize = -0xFFFF;
pub const TVE_EXPAND: usize = 0x2;
pub const TVGN_CHILD: u32 = 0x4;
pub const TVGN_ROOT: u32 = 0x0;

pub const TVS_HASBUTTONS: DWORD = 0x0001;
pub const TVS_HASLINES: DWORD = 0x0002;
pub const TVS_LINESATROOT: DWORD = 0x0004;
pub const TVS_SHOWSELALWAYS: DWORD = 0x0020;
pub const TVS_FULLROWSELECT: DWORD = 0x1000;

pub const TVN_FIRST: i32 = -400;
pub const TVN_CUSTOMDRAW: i32 = TVN_FIRST - 12; // -412
pub const NM_CUSTOMDRAW: i32 = -12;

// 自定义绘制阶段/返回值
pub const CDRF_DODEFAULT: isize = 0x0;
pub const CDRF_NEWFONT: isize = 0x2;
pub const CDRF_NOTIFYPOSTPAINT: isize = 0x10;
pub const CDRF_NOTIFYITEMDRAW: isize = 0x20;
pub const CDDS_PREPAINT: u32 = 0x1;
pub const CDDS_ITEMPREPAINT: u32 = 0x10001;
pub const CDDS_ITEMPOSTPAINT: u32 = 0x10002;

#[repr(C)]
pub struct TVITEMW {
    pub mask: u32,
    pub hItem: isize,
    pub state: u32,
    pub stateMask: u32,
    pub pszText: *mut u16,
    pub cchTextMax: i32,
    pub iImage: i32,
    pub iSelectedImage: i32,
    pub cChildren: i32,
    pub lParam: isize,
}

#[repr(C)]
pub struct TVINSERTSTRUCTW {
    pub hParent: isize,
    pub hInsertAfter: isize,
    pub item: TVITEMW,
}

#[repr(C)]
pub struct NMCUSTOMDRAW {
    pub hdr: NMHDR,
    pub dwDrawStage: u32,
    pub hdc: isize,
    pub rc: RECT,
    pub dwItemSpec: usize,
    pub uItemState: u32,
    pub lParam: isize,
}

#[repr(C)]
pub struct NMTVCUSTOMDRAW {
    pub nmcd: NMCUSTOMDRAW,
    pub clrText: u32,
    pub clrTextBk: u32,
    pub iLevel: i32,
}

const _: () = {
    const X64: bool = std::mem::size_of::<usize>() == 8;
    assert!(std::mem::size_of::<TVITEMW>() == if X64 { 56 } else { 40 });
    assert!(std::mem::size_of::<TVINSERTSTRUCTW>() == if X64 { 72 } else { 48 });
    assert!(std::mem::size_of::<NMCUSTOMDRAW>() == if X64 { 80 } else { 48 });
};

// --- PDH (v0.3 4.4 磁盘性能; 生命周期: Open→Collect每秒→Close, 页面负责) ---
pub const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
pub const PDH_FMT_COUNTERVALUE_SIZE: usize = 16; // CStatus(4)+pad(4)+union(8)

#[repr(C)]
pub struct PDH_FMT_COUNTERVALUE {
    pub CStatus: u32,
    pub value: f64, // union 首选 double (按 PDH_FMT_DOUBLE 读)
}

#[link(name = "pdh")]
extern "system" {
    pub fn PdhOpenQueryW(szDataSource: *const u16, dwUserData: usize, phQuery: *mut isize) -> i32;
    pub fn PdhAddEnglishCounterW(
        hQuery: isize,
        szFullCounterPath: *const u16,
        dwUserData: usize,
        phCounter: *mut isize,
    ) -> i32;
    pub fn PdhCollectQueryData(hQuery: isize) -> i32;
    pub fn PdhGetFormattedCounterValue(
        hCounter: isize,
        dwFormat: u32,
        lpdwType: *mut u32,
        pValue: *mut PDH_FMT_COUNTERVALUE,
    ) -> i32;
    pub fn PdhCloseQuery(hQuery: isize) -> i32;
}

// --- SHFileOperationW (4.3: 重复文件移入回收站, 可恢复) ---
pub const FO_DELETE: u32 = 0x3;
pub const FOF_NOCONFIRMATION: u16 = 0x0010; // 已有二次确认, 跳过系统再确认
pub const FOF_ALLOWUNDO: u16 = 0x0040; // 送回收站 (可恢复)
pub const FOF_NOERRORUI: u16 = 0x0400;

#[repr(C)]
pub struct SHFILEOPSTRUCTW {
    pub hwnd: isize,
    pub wFunc: u32,
    pub pFrom: *const u16,
    pub pTo: *const u16,
    pub fFlags: u16,
    pub fAnyOperationsAborted: BOOL,
    pub hNameMappings: *mut core::ffi::c_void,
    pub lpszProgressTitle: *const u16,
}

// --- FormatMessage (系统错误 → 文本) ---
pub const FORMAT_MESSAGE_FROM_HMODULE: DWORD = 0x0000_0800;
pub const FORMAT_MESSAGE_ARGUMENT_ARRAY: DWORD = 0x0000_2000;

// --- 文件属性 ---
pub const INVALID_FILE_ATTRIBUTES: DWORD = 0xFFFF_FFFF;

// --- 文件 I/O (v0.3 4.1 扫描器 / 4.3 重复文件流式哈希) ---
pub const FILE_READ_DATA: DWORD = 0x0001;
pub const FILE_READ_ATTRIBUTES: DWORD = 0x0080;
pub const FILE_SHARE_READ: DWORD = 0x0000_0001;
pub const FILE_SHARE_WRITE: DWORD = 0x0000_0002;
pub const FILE_SHARE_DELETE: DWORD = 0x0000_0004;
pub const OPEN_EXISTING: DWORD = 3;
pub const FILE_FLAG_NO_RECALL: DWORD = 0x0040_0000; // 云端占位: 只取元数据, 绝不触发下载
pub const FILE_FLAG_SEQUENTIAL_SCAN: DWORD = 0x0800_0000;
pub const GENERIC_READ: DWORD = 0x8000_0000;

/// FILE_INFO_BY_HANDLE_CLASS
pub const FileStandardInfo: u32 = 1;
pub const FileIdInfo: u32 = 18;

#[repr(C)]
pub struct FILE_STANDARD_INFO {
    pub AllocationSize: u64,
    pub EndOfFile: u64,
    pub NumberOfLinks: u32,
    pub DeletePending: i8,
    pub Directory: i8,
}

#[repr(C)]
pub struct FILE_ID_128 {
    pub Identifier: [u8; 16],
}

#[repr(C)]
pub struct FILE_ID_INFO {
    pub VolumeSerialNumber: u64,
    pub FileId: FILE_ID_128,
}

extern "system" {
    pub fn GetFileAttributesW(lpFileName: *const WCHAR) -> DWORD;
    pub fn CreateFileW(
        lpFileName: *const WCHAR,
        dwDesiredAccess: DWORD,
        dwShareMode: DWORD,
        lpSecurityAttributes: *mut c_void,
        dwCreationDisposition: DWORD,
        dwFlagsAndAttributes: DWORD,
        hTemplateFile: HANDLE,
    ) -> HANDLE;
    pub fn ReadFile(
        hFile: HANDLE,
        lpBuffer: *mut c_void,
        nNumberOfBytesToRead: DWORD,
        lpNumberOfBytesRead: *mut DWORD,
        lpOverlapped: *mut c_void,
    ) -> BOOL;
    pub fn GetFileInformationByHandleEx(
        hFile: HANDLE,
        FileInformationClass: u32,
        lpFileInformation: *mut c_void,
        dwBufferSize: u32,
    ) -> BOOL;
}

// --- 文件扫描约定 (云占位属性) ---
pub const FILE_ATTRIBUTE_OFFLINE: DWORD = 0x0000_1000;
pub const FILE_ATTRIBUTE_ARCHIVE: DWORD = 0x0000_0020;
pub const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: DWORD = 0x0400_0000;

pub type BCRYPT_ALG_HANDLE = *mut std::ffi::c_void;

pub const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;

#[link(name = "bcrypt")]
extern "system" {
    pub fn GetProcAddress(hModule: HANDLE, lpProcName: *const CHAR) -> *const std::ffi::c_void;
    pub fn GetDlgItem(hDlg: isize, nIDDlgItem: i32) -> HANDLE;

    pub fn BCryptOpenAlgorithmProvider(
        phAlgorithm: *mut BCRYPT_ALG_HANDLE,
        pszAlgId: *const WCHAR,
        pszImplementation: *const WCHAR,
        dwFlags: u32,
    ) -> i32; // NTSTATUS
    pub fn BCryptGenRandom(
        hAlgorithm: BCRYPT_ALG_HANDLE,
        pbBuffer: *mut u8,
        cbBuffer: ULONG,
        dwFlags: u32,
    ) -> i32;
    pub fn BCryptCloseAlgorithmProvider(hAlgorithm: BCRYPT_ALG_HANDLE, dwFlags: u32) -> i32;
}

extern "system" {
    pub fn PostMessageW(hWnd: isize, Msg: u32, wParam: usize, lParam: isize) -> BOOL;
    pub fn SetTimer(hWnd: isize, nIDEvent: usize, uElapse: u32, lpTimerFunc: isize) -> usize;
    pub fn KillTimer(hWnd: isize, nIDEvent: usize) -> BOOL;

    pub fn GetCurrentProcess() -> HANDLE;
    pub fn OpenProcessToken(
        ProcessHandle: HANDLE,
        DesiredAccess: u32,
        TokenHandle: *mut HANDLE,
    ) -> BOOL;
    pub fn GetTokenInformation(
        TokenHandle: HANDLE,
        TokenInformationClass: u32,
        TokenInformation: *mut c_void,
        TokenInformationLength: u32,
        ReturnLength: *mut u32,
    ) -> BOOL;
    pub fn LookupPrivilegeNameW(
        lpSystemName: *const WCHAR,
        lpLuid: *const LUID,
        lpName: *mut WCHAR,
        cchName: *mut u32,
    ) -> BOOL;
    pub fn LookupPrivilegeValueW(
        lpSystemName: *const WCHAR,
        lpName: *const WCHAR,
        lpLuid: *mut LUID,
    ) -> BOOL;
    pub fn AdjustTokenPrivileges(
        TokenHandle: HANDLE,
        DisableAllPrivileges: BOOL,
        NewState: *const TOKEN_PRIVILEGES,
        BufferLength: u32,
        PreviousState: *mut TOKEN_PRIVILEGES,
        ReturnLength: *mut u32,
    ) -> BOOL;

    pub fn ExitWindowsEx(uFlags: u32, dwReason: u32) -> BOOL;
    pub fn AbortSystemShutdownW(lpMachineName: *const WCHAR) -> BOOL;

    pub fn AddClipboardFormatListener(hwnd: isize) -> BOOL;
    pub fn RemoveClipboardFormatListener(hwnd: isize) -> BOOL;
    pub fn GetClipboardData(uFormat: u32) -> HANDLE;
    pub fn RegisterClipboardFormatW(lpszFormat: *const WCHAR) -> u32;
    pub fn EnumClipboardFormats(format: u32) -> u32;
    pub fn GetClipboardFormatNameW(
        format: u32,
        lpszFormatName: *mut WCHAR,
        cchMaxCount: u32,
    ) -> i32;
    pub fn CountClipboardFormats() -> i32;

    pub fn CreatePopupMenu() -> HANDLE;
    pub fn AppendMenuW(
        hMenu: HANDLE,
        uFlags: u32,
        uIDNewItem: usize,
        lpNewItem: *const WCHAR,
    ) -> BOOL;
    pub fn DestroyMenu(hMenu: HANDLE) -> BOOL;
    pub fn TrackPopupMenu(
        hMenu: HANDLE,
        uFlags: u32,
        x: i32,
        y: i32,
        nReserved: i32,
        hWnd: isize,
        prcRect: *const RECT,
    ) -> u32;
    pub fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    pub fn GetDlgCtrlID(hwnd: isize) -> i32;

    pub fn LoadLibraryW(lpLibFileName: *const WCHAR) -> HANDLE;
    pub fn FreeLibrary(hLibModule: HANDLE) -> BOOL;
}

// --- MIB_IF_ROW2 (netioapi.h 真值, v0.3 4.4 网络差分) ---
#[repr(C)]
pub struct MIB_IF_ROW2 {
    pub InterfaceLuid: u64, // NET_LUID
    pub InterfaceIndex: u32,
    pub InterfaceGuid: [u8; 16],
    pub Alias: [u16; 257], // IF_MAX_STRING_SIZE(256)+1
    pub Description: [u16; 257],
    pub PhysicalAddressLength: u32,
    pub PhysicalAddress: [u8; 32],
    pub PermanentPhysicalAddress: [u8; 32],
    pub Mtu: u32,
    pub Type: u32,
    pub TunnelType: u32,
    pub MediaType: u32,
    pub PhysicalMediumType: u32,
    pub AccessType: u32,
    pub DirectionType: u32,
    pub InterfaceAndOperStatusFlags: u8, // 8 个 1-bit 位域
    pub OperStatus: u32,
    pub AdminStatus: u32,
    pub MediaConnectState: u32,
    pub NetworkGuid: [u8; 16],
    pub ConnectionType: u32,
    pub TransmitLinkSpeed: u64,
    pub ReceiveLinkSpeed: u64,
    pub InOctets: u64,
    pub InUcastPkts: u64,
    pub InNUcastPkts: u64,
    pub InDiscards: u64,
    pub InErrors: u64,
    pub InUnknownProtos: u64,
    pub InUcastOctets: u64,
    pub InMulticastOctets: u64,
    pub InBroadcastOctets: u64,
    pub OutOctets: u64,
    pub OutUcastPkts: u64,
    pub OutNUcastPkts: u64,
    pub OutDiscards: u64,
    pub OutErrors: u64,
    pub OutUcastOctets: u64,
    pub OutMulticastOctets: u64,
    pub OutBroadcastOctets: u64,
    pub OutQLen: u64, // netioapi.h 尾字段 (漏抄曾致 size 差 8)
}
const _: () = assert!(std::mem::size_of::<MIB_IF_ROW2>() == 1352); // zig cc _Static_assert 对照 C sizeof=1352, 关键偏移逐一对齐

#[repr(C)]
pub struct MIB_IF_TABLE2 {
    pub NumEntries: u32,
    pub Table: [MIB_IF_ROW2; 1], // 尾部柔性数组 — 按长度读取
}

#[link(name = "iphlpapi")]
extern "system" {
    pub fn GetIfEntry2(Row: *mut MIB_IF_ROW2) -> u32;
    pub fn GetIfTable2(Table: *mut *mut MIB_IF_TABLE2) -> u32;
    pub fn FreeMibTable(Table: *mut core::ffi::c_void);
}

// --- SetupAPI (v0.3 4.5 电池设备枚举; GUID 真值见 devguid.h) ---
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GUID {
    pub Data1: u32,
    pub Data2: u16,
    pub Data3: u16,
    pub Data4: [u8; 8],
}

#[repr(C)]
pub struct SP_DEVINFO_DATA {
    pub cbSize: u32,
    pub ClassGuid: GUID,
    pub DevInst: u32,
    pub Reserved: usize,
}

#[repr(C)]
pub struct SP_DEVICE_INTERFACE_DATA {
    pub cbSize: u32,
    pub InterfaceClassGuid: GUID,
    pub Flags: u32,
    pub Reserved: usize,
}

#[link(name = "setupapi")]
extern "system" {
    pub fn SetupDiGetClassDevsW(
        ClassGuid: *const GUID,
        Enumerator: *const u16,
        hwndParent: isize,
        Flags: u32,
    ) -> isize;
    pub fn SetupDiEnumDeviceInterfaces(
        DeviceInfoSet: isize,
        DeviceInfoData: *mut SP_DEVINFO_DATA,
        InterfaceClassGuid: *const GUID,
        MemberIndex: u32,
        DeviceInterfaceData: *mut SP_DEVICE_INTERFACE_DATA,
    ) -> BOOL;
    pub fn SetupDiGetDeviceInterfaceDetailW(
        DeviceInfoSet: isize,
        DeviceInterfaceData: *const SP_DEVICE_INTERFACE_DATA,
        DeviceInterfaceDetailData: *mut core::ffi::c_void,
        DeviceInterfaceDetailDataSize: u32,
        RequiredSize: *mut u32,
        DeviceInfoData: *mut SP_DEVINFO_DATA,
    ) -> BOOL;
    pub fn SetupDiDestroyDeviceInfoList(DeviceInfoSet: isize) -> BOOL;
}

// --- Restart Manager (v0.3 4.6 文件解锁; restartmanager.h 真值, zig cc 对照 size=668) ---
#[repr(C)]
pub struct RM_UNIQUE_PROCESS {
    pub dwProcessId: u32,
    pub ProcessStartTime: FILETIME,
}

#[repr(C)]
pub struct RM_PROCESS_INFO {
    pub Process: RM_UNIQUE_PROCESS,
    pub strAppName: [u16; 256],         // CCH_RM_MAX_APP_NAME(255)+1
    pub strServiceShortName: [u16; 64], // CCH_RM_MAX_SVC_NAME(63)+1
    pub ApplicationType: u32,           // RM_APP_TYPE
    pub AppStatus: u32,
    pub TSSessionId: u32,
    pub bRestartable: BOOL,
}
const _: () = assert!(std::mem::size_of::<RM_UNIQUE_PROCESS>() == 12);
const _: () = assert!(std::mem::size_of::<RM_PROCESS_INFO>() == 668);

#[link(name = "rstrtmgr")]
extern "system" {
    pub fn RmStartSession(
        pSessionHandle: *mut u32,
        dwSessionFlags: u32,
        strSessionKey: *mut u16,
    ) -> u32;
    pub fn RmEndSession(dwSessionHandle: u32) -> u32;
    pub fn RmRegisterResources(
        dwSessionHandle: u32,
        nFiles: u32,
        rgsFileNames: *const *const u16,
        nApplications: u32,
        rgApplications: *mut RM_UNIQUE_PROCESS,
        nServices: u32,
        rgsServiceNames: *const *const u16,
    ) -> u32;
    pub fn RmGetList(
        dwSessionHandle: u32,
        pnProcInfoNeeded: *mut u32,
        pnProcInfo: *mut u32,
        rgAffectedApps: *mut RM_PROCESS_INFO,
        lpdwRebootReasons: *mut u32,
    ) -> u32;
}

// --- 激活上下文与 DPI (v0.3 4.8/4.9; winbase.h/winuser.h 真值) ---
#[repr(C)]
pub struct ACTCTXW {
    pub cbSize: u32,
    pub dwFlags: u32,
    pub lpSource: *const u16,
    pub wProcessorArchitecture: u16,
    pub wLangId: u16,
    pub lpAssemblyDirectory: *const u16,
    pub lpResourceName: *const u16,
    pub lpApplicationName: *const u16,
    pub hModule: isize,
}
const _: () = {
    const X64: bool = std::mem::size_of::<usize>() == 8;
    assert!(std::mem::size_of::<ACTCTXW>() == if X64 { 56 } else { 32 });
};

#[repr(C)]
pub struct MINMAXINFO {
    pub ptReserved: POINT,
    pub ptMaxSize: POINT,
    pub ptMaxPosition: POINT,
    pub ptMinTrackSize: POINT,
    pub ptMaxTrackSize: POINT,
}
const _: () = assert!(std::mem::size_of::<MINMAXINFO>() == 40);
