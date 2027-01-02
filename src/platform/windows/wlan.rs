//! Native Wi-Fi (wlanapi) 安全封装。
//!
//! WLAN API 分配的列表必须交给 `WlanFreeMemory`；通知回调只拷贝本次操作
//! 需要的 GUID、原因码和 SSID，不拷贝 profile XML。仅显式的 `profile_key`
//! 方法在用户确认后获取配置，并在平台层仅提取校验后的 keyMaterial，不写日志。

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use super::ffi::{GUID, HANDLE};
use crate::util::{wbuf, wide};
use std::os::raw::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

pub const ERROR_SUCCESS: u32 = 0;
pub const ERROR_INVALID_HANDLE: u32 = 6;
pub const ERROR_INVALID_PARAMETER: u32 = 87;
pub const ERROR_INVALID_DATA: u32 = 13;
pub const ERROR_GEN_FAILURE: u32 = 31;
pub const ERROR_ACCESS_DENIED: u32 = 5;
pub const ERROR_INVALID_STATE: u32 = 5601;

pub const WLAN_CLIENT_VERSION_2: u32 = 2;
pub const WLAN_NOTIFICATION_SOURCE_NONE: u32 = 0;
pub const WLAN_NOTIFICATION_SOURCE_ACM: u32 = 0x0000_0008;
pub const WLAN_INTF_OPCODE_CURRENT_CONNECTION: u32 = 7;
pub const WLAN_CONNECTION_MODE_PROFILE: u32 = 0;
pub const WLAN_CONNECTION_MODE_DISCOVERY_SECURE: u32 = 2;
pub const WLAN_CONNECTION_MODE_DISCOVERY_UNSECURE: u32 = 3;
pub const WLAN_AVAILABLE_NETWORK_CONNECTED: u32 = 0x0000_0001;
pub const WLAN_AVAILABLE_NETWORK_HAS_PROFILE: u32 = 0x0000_0002;
pub const WLAN_PROFILE_GROUP_POLICY: u32 = 0x0000_0001;
pub const WLAN_PROFILE_USER: u32 = 0x0000_0002;
pub const WLAN_PROFILE_GET_PLAINTEXT_KEY: u32 = 0x0000_0004;

pub const WLAN_NOTIFICATION_ACM_SCAN_COMPLETE: u32 = 7;
pub const WLAN_NOTIFICATION_ACM_SCAN_FAIL: u32 = 8;
pub const WLAN_NOTIFICATION_ACM_CONNECTION_START: u32 = 9;
pub const WLAN_NOTIFICATION_ACM_CONNECTION_COMPLETE: u32 = 10;
pub const WLAN_NOTIFICATION_ACM_CONNECTION_ATTEMPT_FAIL: u32 = 11;
pub const WLAN_NOTIFICATION_ACM_DISCONNECTED: u32 = 21;

pub const DOT11_SSID_MAX_LENGTH: usize = 32;
pub const DOT11_BSS_TYPE_ANY: u32 = 3;
pub const WLAN_MAX_NAME_LENGTH: usize = 256;
pub const WLAN_MAX_PHY_TYPE_NUMBER: usize = 8;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dot11Ssid {
    pub uSSIDLength: u32,
    pub ucSSID: [u8; DOT11_SSID_MAX_LENGTH],
}

impl Dot11Ssid {
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > DOT11_SSID_MAX_LENGTH {
            return None;
        }
        let mut raw = Self {
            uSSIDLength: bytes.len() as u32,
            ucSSID: [0; DOT11_SSID_MAX_LENGTH],
        };
        raw.ucSSID[..bytes.len()].copy_from_slice(bytes);
        Some(raw)
    }

    pub fn bytes(&self) -> &[u8] {
        let len = (self.uSSIDLength as usize).min(DOT11_SSID_MAX_LENGTH);
        &self.ucSSID[..len]
    }

    /// 比较有效长度和字节，忽略结构体末尾未使用的零填充。
    pub fn same_bytes(&self, other: &Self) -> bool {
        if self.uSSIDLength > DOT11_SSID_MAX_LENGTH as u32
            || other.uSSIDLength > DOT11_SSID_MAX_LENGTH as u32
            || self.uSSIDLength != other.uSSIDLength
        {
            return false;
        }
        self.bytes() == other.bytes()
    }
}

impl Default for Dot11Ssid {
    fn default() -> Self {
        Self {
            uSSIDLength: 0,
            ucSSID: [0; DOT11_SSID_MAX_LENGTH],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WlanInterfaceInfo {
    pub InterfaceGuid: GUID,
    pub strInterfaceDescription: [u16; WLAN_MAX_NAME_LENGTH],
    pub isState: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WlanAvailableNetwork {
    pub strProfileName: [u16; WLAN_MAX_NAME_LENGTH],
    pub dot11Ssid: Dot11Ssid,
    pub dot11BssType: u32,
    pub uNumberOfBssids: u32,
    pub bNetworkConnectable: i32,
    pub wlanNotConnectableReason: u32,
    pub uNumberOfPhyTypes: u32,
    pub dot11PhyTypes: [u32; WLAN_MAX_PHY_TYPE_NUMBER],
    pub bMorePhyTypes: i32,
    pub wlanSignalQuality: u32,
    pub bSecurityEnabled: i32,
    pub dot11DefaultAuthAlgorithm: u32,
    pub dot11DefaultCipherAlgorithm: u32,
    pub dwFlags: u32,
    pub dwReserved: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WlanProfileInfo {
    pub strProfileName: [u16; WLAN_MAX_NAME_LENGTH],
    pub dwFlags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WlanAssociationAttributes {
    pub dot11Ssid: Dot11Ssid,
    pub dot11BssType: u32,
    pub dot11Bssid: [u8; 6],
    pub dot11PhyType: u32,
    pub uDot11PhyIndex: u32,
    pub wlanSignalQuality: u32,
    pub ulRxRate: u32,
    pub ulTxRate: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WlanSecurityAttributes {
    pub bSecurityEnabled: i32,
    pub bOneXEnabled: i32,
    pub dot11AuthAlgorithm: u32,
    pub dot11CipherAlgorithm: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WlanConnectionAttributes {
    pub isState: u32,
    pub wlanConnectionMode: u32,
    pub strProfileName: [u16; WLAN_MAX_NAME_LENGTH],
    pub wlanAssociationAttributes: WlanAssociationAttributes,
    pub wlanSecurityAttributes: WlanSecurityAttributes,
}

#[repr(C)]
struct WlanConnectionParameters {
    wlanConnectionMode: u32,
    strProfile: *const u16,
    pDot11Ssid: *mut Dot11Ssid,
    pDesiredBssidList: *mut c_void,
    dot11BssType: u32,
    dwFlags: u32,
}

#[repr(C)]
struct WlanNotificationData {
    NotificationSource: u32,
    NotificationCode: u32,
    InterfaceGuid: GUID,
    dwDataSize: u32,
    pData: *mut c_void,
}

// 仅用于取得字段偏移；回调不复制 strProfileXml。
#[repr(C)]
struct WlanConnectionNotificationData {
    wlanConnectionMode: u32,
    strProfileName: [u16; WLAN_MAX_NAME_LENGTH],
    dot11Ssid: Dot11Ssid,
    dot11BssType: u32,
    bSecurityEnabled: i32,
    wlanReasonCode: u32,
    dwFlags: u32,
    strProfileXml: [u16; 1],
}

#[repr(C)]
struct ListHeader {
    dwNumberOfItems: u32,
    dwIndex: u32,
}

#[link(name = "wlanapi")]
extern "system" {
    fn WlanOpenHandle(
        dwClientVersion: u32,
        pReserved: *mut c_void,
        pdwNegotiatedVersion: *mut u32,
        phClientHandle: *mut HANDLE,
    ) -> u32;
    fn WlanCloseHandle(hClientHandle: HANDLE, pReserved: *mut c_void) -> u32;
    fn WlanFreeMemory(pMemory: *mut c_void);
    fn WlanEnumInterfaces(
        hClientHandle: HANDLE,
        pReserved: *mut c_void,
        ppInterfaceList: *mut *mut c_void,
    ) -> u32;
    fn WlanGetAvailableNetworkList(
        hClientHandle: HANDLE,
        pInterfaceGuid: *const GUID,
        dwFlags: u32,
        pReserved: *mut c_void,
        ppAvailableNetworkList: *mut *mut c_void,
    ) -> u32;
    fn WlanGetProfileList(
        hClientHandle: HANDLE,
        pInterfaceGuid: *const GUID,
        pReserved: *mut c_void,
        ppProfileList: *mut *mut c_void,
    ) -> u32;
    fn WlanGetProfile(
        hClientHandle: HANDLE,
        pInterfaceGuid: *const GUID,
        strProfileName: *const u16,
        pReserved: *mut c_void,
        pstrProfileXml: *mut *mut u16,
        pdwFlags: *mut u32,
        pdwGrantedAccess: *mut u32,
    ) -> u32;
    fn WlanQueryInterface(
        hClientHandle: HANDLE,
        pInterfaceGuid: *const GUID,
        OpCode: u32,
        pReserved: *mut c_void,
        pdwDataSize: *mut u32,
        ppData: *mut *mut c_void,
        pWlanOpcodeValueType: *mut u32,
    ) -> u32;
    fn WlanScan(
        hClientHandle: HANDLE,
        pInterfaceGuid: *const GUID,
        pDot11Ssid: *const Dot11Ssid,
        pIeData: *const c_void,
        pReserved: *mut c_void,
    ) -> u32;
    fn WlanConnect(
        hClientHandle: HANDLE,
        pInterfaceGuid: *const GUID,
        pConnectionParameters: *const WlanConnectionParameters,
        pReserved: *mut c_void,
    ) -> u32;
    fn WlanDisconnect(
        hClientHandle: HANDLE,
        pInterfaceGuid: *const GUID,
        pReserved: *mut c_void,
    ) -> u32;
    fn WlanRegisterNotification(
        hClientHandle: HANDLE,
        dwNotifSource: u32,
        bIgnoreDuplicate: i32,
        funcCallback: Option<unsafe extern "system" fn(*mut WlanNotificationData, *mut c_void)>,
        pCallbackContext: *mut c_void,
        pReserved: *mut c_void,
        pdwPrevNotifSource: *mut u32,
    ) -> u32;
    fn WlanReasonCodeToString(
        dwReasonCode: u32,
        dwBufferSize: u32,
        pStringBuffer: *mut u16,
        pReserved: *mut c_void,
    ) -> u32;
}

// 以下大小与 mingw-w64/SDK 的 C 结构一致；指针相关结构同时覆盖 x86/x64。
const _: () = {
    const X64: bool = std::mem::size_of::<usize>() == 8;

    assert!(WLAN_CLIENT_VERSION_2 == 2);
    assert!(WLAN_NOTIFICATION_SOURCE_ACM == 8);
    assert!(WLAN_INTF_OPCODE_CURRENT_CONNECTION == 7);
    assert!(WLAN_CONNECTION_MODE_PROFILE == 0);
    assert!(WLAN_CONNECTION_MODE_DISCOVERY_UNSECURE == 3);
    assert!(WLAN_NOTIFICATION_ACM_SCAN_COMPLETE == 7);
    assert!(WLAN_NOTIFICATION_ACM_SCAN_FAIL == 8);
    assert!(WLAN_NOTIFICATION_ACM_CONNECTION_COMPLETE == 10);
    assert!(WLAN_NOTIFICATION_ACM_CONNECTION_ATTEMPT_FAIL == 11);
    assert!(WLAN_NOTIFICATION_ACM_DISCONNECTED == 21);
    assert!(WLAN_AVAILABLE_NETWORK_CONNECTED == 1);
    assert!(WLAN_AVAILABLE_NETWORK_HAS_PROFILE == 2);
    assert!(WLAN_PROFILE_GROUP_POLICY == 1);
    assert!(WLAN_PROFILE_USER == 2);
    assert!(WLAN_PROFILE_GET_PLAINTEXT_KEY == 0x0000_0004);

    assert!(std::mem::size_of::<GUID>() == 16);
    assert!(std::mem::align_of::<GUID>() == 4);
    assert!(std::mem::size_of::<Dot11Ssid>() == 36);
    assert!(std::mem::align_of::<Dot11Ssid>() == 4);
    assert!(std::mem::offset_of!(Dot11Ssid, ucSSID) == 4);

    assert!(std::mem::size_of::<WlanInterfaceInfo>() == 532);
    assert!(std::mem::offset_of!(WlanInterfaceInfo, strInterfaceDescription) == 16);
    assert!(std::mem::offset_of!(WlanInterfaceInfo, isState) == 528);

    assert!(std::mem::size_of::<WlanAvailableNetwork>() == 628);
    assert!(std::mem::offset_of!(WlanAvailableNetwork, dot11Ssid) == 512);
    assert!(std::mem::offset_of!(WlanAvailableNetwork, dot11BssType) == 548);
    assert!(std::mem::offset_of!(WlanAvailableNetwork, wlanSignalQuality) == 604);
    assert!(std::mem::offset_of!(WlanAvailableNetwork, dwFlags) == 620);

    assert!(std::mem::size_of::<WlanProfileInfo>() == 516);
    assert!(std::mem::offset_of!(WlanProfileInfo, dwFlags) == 512);

    assert!(std::mem::size_of::<WlanAssociationAttributes>() == 68);
    assert!(std::mem::offset_of!(WlanAssociationAttributes, dot11Bssid) == 40);
    assert!(std::mem::offset_of!(WlanAssociationAttributes, dot11PhyType) == 48);
    assert!(std::mem::offset_of!(WlanAssociationAttributes, ulTxRate) == 64);
    assert!(std::mem::size_of::<WlanSecurityAttributes>() == 16);

    assert!(std::mem::size_of::<WlanConnectionAttributes>() == 604);
    assert!(std::mem::offset_of!(WlanConnectionAttributes, strProfileName) == 8);
    assert!(std::mem::offset_of!(WlanConnectionAttributes, wlanAssociationAttributes) == 520);
    assert!(std::mem::offset_of!(WlanConnectionAttributes, wlanSecurityAttributes) == 588);

    assert!(std::mem::size_of::<WlanConnectionParameters>() == if X64 { 40 } else { 24 });
    assert!(std::mem::align_of::<WlanConnectionParameters>() == if X64 { 8 } else { 4 });
    assert!(std::mem::offset_of!(WlanConnectionParameters, strProfile) == if X64 { 8 } else { 4 });
    assert!(std::mem::offset_of!(WlanConnectionParameters, pDot11Ssid) == if X64 { 16 } else { 8 });
    assert!(
        std::mem::offset_of!(WlanConnectionParameters, pDesiredBssidList)
            == if X64 { 24 } else { 12 }
    );
    assert!(
        std::mem::offset_of!(WlanConnectionParameters, dot11BssType) == if X64 { 32 } else { 16 }
    );
    assert!(std::mem::offset_of!(WlanConnectionParameters, dwFlags) == if X64 { 36 } else { 20 });

    assert!(std::mem::size_of::<WlanNotificationData>() == if X64 { 40 } else { 32 });
    assert!(std::mem::align_of::<WlanNotificationData>() == if X64 { 8 } else { 4 });
    assert!(std::mem::offset_of!(WlanNotificationData, NotificationSource) == 0);
    assert!(std::mem::offset_of!(WlanNotificationData, NotificationCode) == 4);
    assert!(std::mem::offset_of!(WlanNotificationData, InterfaceGuid) == 8);
    assert!(std::mem::offset_of!(WlanNotificationData, dwDataSize) == 24);
    assert!(std::mem::offset_of!(WlanNotificationData, pData) == if X64 { 32 } else { 28 });

    assert!(std::mem::size_of::<WlanConnectionNotificationData>() == 572);
    assert!(std::mem::align_of::<WlanConnectionNotificationData>() == 4);
    assert!(std::mem::offset_of!(WlanConnectionNotificationData, strProfileName) == 4);
    assert!(std::mem::offset_of!(WlanConnectionNotificationData, dot11Ssid) == 516);
    assert!(std::mem::offset_of!(WlanConnectionNotificationData, dot11BssType) == 552);
    assert!(std::mem::offset_of!(WlanConnectionNotificationData, bSecurityEnabled) == 556);
    assert!(std::mem::offset_of!(WlanConnectionNotificationData, wlanReasonCode) == 560);
    assert!(std::mem::offset_of!(WlanConnectionNotificationData, dwFlags) == 564);
    assert!(std::mem::offset_of!(WlanConnectionNotificationData, strProfileXml) == 568);

    assert!(std::mem::size_of::<ListHeader>() == 8);
    assert!(std::mem::offset_of!(ListHeader, dwNumberOfItems) == 0);
    assert!(std::mem::offset_of!(ListHeader, dwIndex) == 4);
};

struct WlanMemory(*mut c_void);

impl Drop for WlanMemory {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WlanFreeMemory(self.0) };
        }
    }
}

unsafe fn read_list_item<T: Copy>(list: *mut c_void, index: usize) -> T {
    let offset = 8usize + index * std::mem::size_of::<T>();
    std::ptr::read_unaligned((list as *const u8).add(offset) as *const T)
}

fn list_header(list: *mut c_void) -> Result<ListHeader, u32> {
    if list.is_null() {
        return Err(ERROR_INVALID_DATA);
    }
    Ok(unsafe { std::ptr::read_unaligned(list as *const ListHeader) })
}

fn item_count(count: u32, maximum: u32) -> Result<usize, u32> {
    if count > maximum {
        Err(ERROR_INVALID_DATA)
    } else {
        Ok(count as usize)
    }
}

/// 复制 WLAN 返回的列表，并确保 API 分配的内存在成功或失败时都被释放。
fn read_list<T: Copy>(list: *mut c_void, maximum: u32) -> Result<Vec<T>, u32> {
    let _memory = WlanMemory(list);
    let header = list_header(list)?;
    let count = item_count(header.dwNumberOfItems, maximum)?;
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        out.push(unsafe { read_list_item::<T>(list, index) });
    }
    Ok(out)
}

fn guid_eq(a: &GUID, b: &GUID) -> bool {
    a.Data1 == b.Data1 && a.Data2 == b.Data2 && a.Data3 == b.Data3 && a.Data4 == b.Data4
}

#[derive(Clone, Copy)]
struct NotificationEvent {
    code: u32,
    guid: GUID,
    reason: Option<u32>,
    ssid: Option<Dot11Ssid>,
}

struct NotificationSession {
    handle: HANDLE,
    context: *mut Sender<NotificationEvent>,
}

impl NotificationSession {
    fn new(handle: HANDLE) -> Result<(Self, Receiver<NotificationEvent>), u32> {
        let (tx, rx) = std::sync::mpsc::channel();
        let context = Box::into_raw(Box::new(tx));
        let mut previous = 0u32;
        let code = unsafe {
            WlanRegisterNotification(
                handle,
                WLAN_NOTIFICATION_SOURCE_ACM,
                1,
                Some(on_notification),
                context as *mut c_void,
                std::ptr::null_mut(),
                &mut previous,
            )
        };
        if code != ERROR_SUCCESS {
            unsafe { drop(Box::from_raw(context)) };
            return Err(code);
        }
        Ok((Self { handle, context }, rx))
    }
}

impl Drop for NotificationSession {
    fn drop(&mut self) {
        // 注销后 WLAN 服务才允许回收回调上下文；不要在回调内注销。
        let unregistered = unsafe {
            WlanRegisterNotification(
                self.handle,
                WLAN_NOTIFICATION_SOURCE_NONE,
                1,
                None,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if !self.context.is_null() {
            unsafe {
                let context = Box::from_raw(self.context);
                if unregistered == ERROR_SUCCESS {
                    drop(context);
                } else {
                    // 无法确认回调已经停止时不能释放上下文；少量泄漏优于留下野指针。
                    std::mem::forget(context);
                }
            }
            self.context = std::ptr::null_mut();
        }
    }
}

unsafe extern "system" fn on_notification(data: *mut WlanNotificationData, context: *mut c_void) {
    if data.is_null() || context.is_null() {
        return;
    }
    let data = &*data;
    if data.NotificationSource & WLAN_NOTIFICATION_SOURCE_ACM == 0 {
        return;
    }
    let mut event = NotificationEvent {
        code: data.NotificationCode,
        guid: data.InterfaceGuid,
        reason: None,
        ssid: None,
    };
    let bytes = data.pData as *const u8;
    match data.NotificationCode {
        WLAN_NOTIFICATION_ACM_SCAN_FAIL => {
            if !data.pData.is_null() && data.dwDataSize as usize >= 4 {
                event.reason = Some(std::ptr::read_unaligned(bytes as *const u32));
            }
        }
        WLAN_NOTIFICATION_ACM_CONNECTION_COMPLETE
        | WLAN_NOTIFICATION_ACM_CONNECTION_ATTEMPT_FAIL => {
            if !data.pData.is_null() {
                let reason_offset =
                    std::mem::offset_of!(WlanConnectionNotificationData, wlanReasonCode);
                if data.dwDataSize as usize >= reason_offset + 4 {
                    event.reason = Some(std::ptr::read_unaligned(
                        bytes.add(reason_offset) as *const u32
                    ));
                }
                let ssid_offset = std::mem::offset_of!(WlanConnectionNotificationData, dot11Ssid);
                if data.dwDataSize as usize >= ssid_offset + std::mem::size_of::<Dot11Ssid>() {
                    event.ssid = Some(std::ptr::read_unaligned(
                        bytes.add(ssid_offset) as *const Dot11Ssid
                    ));
                }
            }
        }
        _ => {}
    }
    let tx = &*(context as *const Sender<NotificationEvent>);
    let _ = tx.send(event);
}

enum WaitControl {
    Cancelled,
    Timeout,
    Failed,
}

fn wait_matching(
    rx: &Receiver<NotificationEvent>,
    guid: &GUID,
    codes: &[u32],
    deadline: Instant,
    cancel: &AtomicBool,
) -> Result<NotificationEvent, WaitControl> {
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(WaitControl::Cancelled);
        }
        let now = Instant::now();
        if now >= deadline {
            return Err(WaitControl::Timeout);
        }
        let wait = deadline
            .saturating_duration_since(now)
            .min(Duration::from_millis(100));
        match rx.recv_timeout(wait) {
            Ok(event) if guid_eq(&event.guid, guid) && codes.contains(&event.code) => {
                return Ok(event);
            }
            Ok(_) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                return Err(WaitControl::Failed);
            }
        }
    }
}

pub enum ScanOutcome {
    Completed,
    Cancelled,
    Timeout,
    Failed(Option<u32>),
}

pub enum ConnectOutcome {
    Connected,
    Cancelled,
    Timeout,
    Failed(Option<u32>),
}

fn validate_connection_parameters(
    mode: u32,
    profile: Option<&str>,
    bss_type: u32,
) -> Result<(), u32> {
    if mode == WLAN_CONNECTION_MODE_PROFILE && profile.map_or(true, |value| value.is_empty()) {
        return Err(ERROR_INVALID_PARAMETER);
    }
    // WlanConnect 对 discovery 模式明确拒绝 dot11_BSS_type_any。
    if matches!(
        mode,
        WLAN_CONNECTION_MODE_DISCOVERY_SECURE | WLAN_CONNECTION_MODE_DISCOVERY_UNSECURE
    ) && bss_type == DOT11_BSS_TYPE_ANY
    {
        return Err(ERROR_INVALID_PARAMETER);
    }
    Ok(())
}

/// 将一次 ACM 通知转换为最终连接结果。attempt_fail 只表示本次尝试失败；
/// WLAN 可能随后重试并发送 connection_complete，因此不能在这里提前失败。
fn connection_event_outcome(
    event: &NotificationEvent,
    target: &Dot11Ssid,
    last_attempt_failure: &mut Option<u32>,
) -> Option<ConnectOutcome> {
    // 同一网卡可能同时有其他连接通知；只有目标 SSID 才算本次结果。
    if !event
        .ssid
        .as_ref()
        .is_some_and(|other| other.same_bytes(target))
    {
        return None;
    }
    match event.code {
        WLAN_NOTIFICATION_ACM_CONNECTION_ATTEMPT_FAIL => {
            // 保留最近一个已知原因；最终 complete 可能没有单独的原因码。
            *last_attempt_failure = event.reason.or(*last_attempt_failure);
            None
        }
        WLAN_NOTIFICATION_ACM_CONNECTION_COMPLETE => {
            if event.reason == Some(ERROR_SUCCESS) {
                Some(ConnectOutcome::Connected)
            } else {
                Some(ConnectOutcome::Failed(
                    event.reason.or(*last_attempt_failure),
                ))
            }
        }
        _ => None,
    }
}

pub enum DisconnectOutcome {
    Disconnected,
    Cancelled,
    Timeout,
}

/// 只保存校验后的明文密钥字段，Debug 永远脱敏。
#[derive(PartialEq, Eq)]
pub struct ProfileKeyMaterial(String);

impl ProfileKeyMaterial {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl std::fmt::Debug for ProfileKeyMaterial {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ProfileKeyMaterial([redacted])")
    }
}

pub struct ProfileKey {
    pub key_material: ProfileKeyMaterial,
}

impl std::fmt::Debug for ProfileKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProfileKey")
            .field("key_material", &self.key_material)
            .finish()
    }
}

/// API 错误与配置语义错误分开，确保错误文本不会包含 XML 或密钥内容。
#[derive(Debug)]
pub enum ProfileKeyError {
    Api(u32),
    Invalid(&'static str),
}

/// 从 WLAN Profile XML 中只提取并校验 sharedKey/keyMaterial。
/// 开放网络、企业认证或加密材料都会返回明确错误，不构造密码。
pub(crate) fn parse_profile_key(xml: &str) -> Result<ProfileKey, ProfileKeyError> {
    let shared = crate::util::xml::find_element(xml, "sharedKey").ok_or(
        ProfileKeyError::Invalid("该 Wi-Fi 配置没有 sharedKey，可能是开放网络或企业认证配置"),
    )?;
    let key_type_raw = crate::util::xml::find_element(shared, "keyType")
        .ok_or(ProfileKeyError::Invalid("该配置没有 keyType 字段"))?;
    let key_type = crate::util::xml::text_content(key_type_raw)
        .ok_or(ProfileKeyError::Invalid("该配置的 keyType 格式不受支持"))?;
    if key_type.trim() != "passPhrase" {
        return Err(ProfileKeyError::Invalid("该配置不包含可显示的文本密码"));
    }
    let protected_raw = crate::util::xml::find_element(shared, "protected")
        .ok_or(ProfileKeyError::Invalid("该配置没有 protected 字段"))?;
    let protected = crate::util::xml::text_content(protected_raw)
        .ok_or(ProfileKeyError::Invalid("该配置的 protected 格式不受支持"))?;
    if !protected.trim().eq_ignore_ascii_case("false") {
        return Err(ProfileKeyError::Invalid(
            "Windows 返回的是加密密钥，无法显示明文密码",
        ));
    }
    let key_material_raw = crate::util::xml::find_element(shared, "keyMaterial")
        .ok_or(ProfileKeyError::Invalid("该配置没有 keyMaterial 密码字段"))?;
    let value = crate::util::xml::text_content(key_material_raw)
        .ok_or(ProfileKeyError::Invalid("该配置的密码字段格式不受支持"))?;
    if value.is_empty() {
        return Err(ProfileKeyError::Invalid("该配置的密码为空"));
    }
    Ok(ProfileKey {
        key_material: ProfileKeyMaterial(value),
    })
}

pub struct Client {
    handle: HANDLE,
}

impl Client {
    pub fn open() -> Result<Self, u32> {
        let mut handle = 0;
        let mut negotiated = 0;
        let code = unsafe {
            WlanOpenHandle(
                WLAN_CLIENT_VERSION_2,
                std::ptr::null_mut(),
                &mut negotiated,
                &mut handle,
            )
        };
        if code != ERROR_SUCCESS {
            return Err(code);
        }
        if handle == 0 {
            return Err(ERROR_INVALID_HANDLE);
        }
        Ok(Self { handle })
    }

    pub fn interfaces(&self) -> Result<Vec<WlanInterfaceInfo>, u32> {
        let mut list: *mut c_void = std::ptr::null_mut();
        let code = unsafe { WlanEnumInterfaces(self.handle, std::ptr::null_mut(), &mut list) };
        if code != ERROR_SUCCESS {
            return Err(code);
        }
        read_list::<WlanInterfaceInfo>(list, 256)
    }

    pub fn available_networks(&self, guid: &GUID) -> Result<Vec<WlanAvailableNetwork>, u32> {
        let mut list: *mut c_void = std::ptr::null_mut();
        let code = unsafe {
            WlanGetAvailableNetworkList(self.handle, guid, 0, std::ptr::null_mut(), &mut list)
        };
        if code != ERROR_SUCCESS {
            return Err(code);
        }
        read_list::<WlanAvailableNetwork>(list, 4096)
    }

    pub fn profiles(&self, guid: &GUID) -> Result<Vec<WlanProfileInfo>, u32> {
        let mut list: *mut c_void = std::ptr::null_mut();
        let code =
            unsafe { WlanGetProfileList(self.handle, guid, std::ptr::null_mut(), &mut list) };
        if code != ERROR_SUCCESS {
            return Err(code);
        }
        read_list::<WlanProfileInfo>(list, 4096)
    }

    /// 获取指定配置的明文密钥。明确传入明文密钥标志，并在平台层立即解析；
    /// 不向调用方返回整段 profile XML，也不会把 XML 写入日志或持久化状态。
    pub fn profile_key(
        &self,
        guid: &GUID,
        profile_name: &str,
    ) -> Result<ProfileKey, ProfileKeyError> {
        if profile_name.is_empty() {
            return Err(ProfileKeyError::Api(ERROR_INVALID_PARAMETER));
        }
        let profile_name_w = wide(profile_name);
        let mut xml = std::ptr::null_mut();
        let mut flags = WLAN_PROFILE_GET_PLAINTEXT_KEY;
        let code = unsafe {
            WlanGetProfile(
                self.handle,
                guid,
                profile_name_w.as_ptr(),
                std::ptr::null_mut(),
                &mut xml,
                &mut flags,
                std::ptr::null_mut(),
            )
        };
        let _memory = WlanMemory(xml as *mut c_void);
        if code != ERROR_SUCCESS {
            return Err(ProfileKeyError::Api(code));
        }
        if xml.is_null() {
            return Err(ProfileKeyError::Api(ERROR_INVALID_DATA));
        }
        let xml_text = unsafe { crate::util::wstr(xml) };
        let result = parse_profile_key(&xml_text);
        // 整段 XML 只在平台层短期存在，解析后立即放弃，不交给上层。
        drop(xml_text);
        result
    }

    pub fn current_connection(&self, guid: &GUID) -> Result<WlanConnectionAttributes, u32> {
        let mut size = 0u32;
        let mut data = std::ptr::null_mut();
        let mut value_type = 0u32;
        let code = unsafe {
            WlanQueryInterface(
                self.handle,
                guid,
                WLAN_INTF_OPCODE_CURRENT_CONNECTION,
                std::ptr::null_mut(),
                &mut size,
                &mut data,
                &mut value_type,
            )
        };
        if code != ERROR_SUCCESS {
            return Err(code);
        }
        let _memory = WlanMemory(data);
        if data.is_null() || (size as usize) < std::mem::size_of::<WlanConnectionAttributes>() {
            return Err(ERROR_INVALID_DATA);
        }
        Ok(unsafe { std::ptr::read_unaligned(data as *const WlanConnectionAttributes) })
    }

    pub fn scan(
        &self,
        guid: &GUID,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(&str),
    ) -> Result<ScanOutcome, u32> {
        if cancel.load(Ordering::SeqCst) {
            return Ok(ScanOutcome::Cancelled);
        }
        let (_session, rx) = NotificationSession::new(self.handle)?;
        let code = unsafe {
            WlanScan(
                self.handle,
                guid,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
            )
        };
        if code != ERROR_SUCCESS {
            return Err(code);
        }
        progress("扫描请求已提交，等待 WLAN 完成通知");
        let deadline = Instant::now() + Duration::from_secs(6);
        let event = match wait_matching(
            &rx,
            guid,
            &[
                WLAN_NOTIFICATION_ACM_SCAN_COMPLETE,
                WLAN_NOTIFICATION_ACM_SCAN_FAIL,
            ],
            deadline,
            cancel,
        ) {
            Ok(event) => event,
            Err(WaitControl::Cancelled) => return Ok(ScanOutcome::Cancelled),
            Err(WaitControl::Timeout) => return Ok(ScanOutcome::Timeout),
            Err(WaitControl::Failed) => return Err(ERROR_GEN_FAILURE),
        };
        if event.code == WLAN_NOTIFICATION_ACM_SCAN_COMPLETE {
            Ok(ScanOutcome::Completed)
        } else {
            Ok(ScanOutcome::Failed(event.reason))
        }
    }

    pub fn connect(
        &self,
        guid: &GUID,
        profile: Option<&str>,
        ssid: &Dot11Ssid,
        bss_type: u32,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(&str),
    ) -> Result<ConnectOutcome, u32> {
        if cancel.load(Ordering::SeqCst) {
            return Ok(ConnectOutcome::Cancelled);
        }
        let mode = if profile.is_some() {
            WLAN_CONNECTION_MODE_PROFILE
        } else {
            WLAN_CONNECTION_MODE_DISCOVERY_UNSECURE
        };
        validate_connection_parameters(mode, profile, bss_type)?;
        let profile_w = profile.map(wide);
        let parameters = WlanConnectionParameters {
            wlanConnectionMode: mode,
            strProfile: profile_w.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
            pDot11Ssid: ssid as *const Dot11Ssid as *mut Dot11Ssid,
            pDesiredBssidList: std::ptr::null_mut(),
            dot11BssType: bss_type,
            dwFlags: 0, // 开放网络使用临时发现模式，不持久化配置
        };
        let (_session, rx) = NotificationSession::new(self.handle)?;
        let code = unsafe { WlanConnect(self.handle, guid, &parameters, std::ptr::null_mut()) };
        if code != ERROR_SUCCESS {
            return Err(code);
        }
        progress("连接请求已提交，等待 WLAN 连接结果");
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut last_attempt_failure = None;
        loop {
            let event = match wait_matching(
                &rx,
                guid,
                &[
                    WLAN_NOTIFICATION_ACM_CONNECTION_COMPLETE,
                    WLAN_NOTIFICATION_ACM_CONNECTION_ATTEMPT_FAIL,
                ],
                deadline,
                cancel,
            ) {
                Ok(event) => event,
                Err(WaitControl::Cancelled) => return Ok(ConnectOutcome::Cancelled),
                Err(WaitControl::Timeout) => return Ok(ConnectOutcome::Timeout),
                Err(WaitControl::Failed) => return Err(ERROR_GEN_FAILURE),
            };
            if let Some(outcome) = connection_event_outcome(&event, ssid, &mut last_attempt_failure)
            {
                return Ok(outcome);
            }
        }
    }

    pub fn disconnect(
        &self,
        guid: &GUID,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(&str),
    ) -> Result<DisconnectOutcome, u32> {
        if cancel.load(Ordering::SeqCst) {
            return Ok(DisconnectOutcome::Cancelled);
        }
        let (_session, rx) = NotificationSession::new(self.handle)?;
        let code = unsafe { WlanDisconnect(self.handle, guid, std::ptr::null_mut()) };
        if code != ERROR_SUCCESS {
            return Err(code);
        }
        progress("断开请求已提交，等待 WLAN 断开通知");
        let deadline = Instant::now() + Duration::from_secs(10);
        match wait_matching(
            &rx,
            guid,
            &[WLAN_NOTIFICATION_ACM_DISCONNECTED],
            deadline,
            cancel,
        ) {
            Ok(_) => Ok(DisconnectOutcome::Disconnected),
            Err(WaitControl::Cancelled) => Ok(DisconnectOutcome::Cancelled),
            Err(WaitControl::Timeout) => Ok(DisconnectOutcome::Timeout),
            Err(WaitControl::Failed) => Err(ERROR_GEN_FAILURE),
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.handle, std::ptr::null_mut());
        }
    }
}

pub fn reason_code_to_string(code: u32) -> String {
    let mut buffer = [0u16; 512];
    let result = unsafe {
        WlanReasonCodeToString(
            code,
            buffer.len() as u32,
            buffer.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    };
    if result == ERROR_SUCCESS {
        wbuf(&buffer)
    } else {
        format!("WLAN 原因码 0x{code:08X}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_key_parser_handles_namespaces_entities_and_redacts_debug() {
        let xml = r#"<WLANProfile xmlns:w="urn:test"><w:sharedKey><w:keyType>passPhrase</w:keyType><w:protected>false</w:protected><w:keyMaterial>p&amp;ss&#x21;</w:keyMaterial></w:sharedKey></WLANProfile>"#;
        let key = parse_profile_key(xml).unwrap();
        assert_eq!(key.key_material.as_str(), "p&ss!");
        assert!(!format!("{key:?}").contains("p&ss"));
    }

    #[test]
    fn profile_key_parser_rejects_protected_and_missing_keys() {
        let protected = r#"<WLANProfile><sharedKey><keyType>passPhrase</keyType><protected>true</protected><keyMaterial>do-not-display</keyMaterial></sharedKey></WLANProfile>"#;
        let error = parse_profile_key(protected).unwrap_err();
        assert!(!format!("{error:?}").contains("do-not-display"));
        assert!(matches!(
            error,
            ProfileKeyError::Invalid(message) if message.contains("加密")
        ));
        assert!(parse_profile_key("<WLANProfile/>").is_err());
        let network_key = r#"<WLANProfile><sharedKey><keyType>networkKey</keyType><protected>false</protected><keyMaterial>0123456789</keyMaterial></sharedKey></WLANProfile>"#;
        assert!(parse_profile_key(network_key).is_err());
        let empty = r#"<WLANProfile><sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial></keyMaterial></sharedKey></WLANProfile>"#;
        assert!(parse_profile_key(empty).is_err());
    }

    #[test]
    fn ssid_roundtrip_uses_only_declared_length() {
        let raw = Dot11Ssid::from_bytes(b"ToolRS").unwrap();
        assert_eq!(raw.bytes(), b"ToolRS");
        let mut padded = raw;
        padded.ucSSID[6] = 99;
        assert!(raw.same_bytes(&padded));
        assert!(Dot11Ssid::from_bytes(&[0; 33]).is_none());
    }

    #[test]
    fn invalid_ssid_length_never_matches() {
        let mut a = Dot11Ssid::default();
        let mut b = Dot11Ssid::default();
        a.uSSIDLength = 33;
        assert!(!a.same_bytes(&b));
        b.uSSIDLength = 33;
        assert!(!a.same_bytes(&b));
    }

    #[test]
    fn list_items_use_header_offset_and_unaligned_reads() {
        let first = Dot11Ssid::from_bytes(b"one").unwrap();
        let second = Dot11Ssid::from_bytes(b"two").unwrap();
        let item_size = std::mem::size_of::<Dot11Ssid>();
        let mut bytes = vec![0u8; 8 + 2 * item_size];
        unsafe {
            std::ptr::write_unaligned(bytes.as_mut_ptr().add(8) as *mut Dot11Ssid, first);
            std::ptr::write_unaligned(
                bytes.as_mut_ptr().add(8 + item_size) as *mut Dot11Ssid,
                second,
            );
        }
        let list = bytes.as_mut_ptr() as *mut std::os::raw::c_void;
        let first_read = unsafe { read_list_item::<Dot11Ssid>(list, 0) };
        let second_read = unsafe { read_list_item::<Dot11Ssid>(list, 1) };
        assert_eq!(first_read.bytes(), b"one");
        assert_eq!(second_read.bytes(), b"two");
    }

    #[test]
    fn connection_parameters_reject_invalid_discovery_and_profile_values() {
        assert_eq!(
            validate_connection_parameters(
                WLAN_CONNECTION_MODE_DISCOVERY_UNSECURE,
                None,
                DOT11_BSS_TYPE_ANY,
            ),
            Err(ERROR_INVALID_PARAMETER)
        );
        assert_eq!(
            validate_connection_parameters(
                WLAN_CONNECTION_MODE_DISCOVERY_SECURE,
                None,
                DOT11_BSS_TYPE_ANY,
            ),
            Err(ERROR_INVALID_PARAMETER)
        );
        assert!(
            validate_connection_parameters(WLAN_CONNECTION_MODE_DISCOVERY_UNSECURE, None, 1,)
                .is_ok()
        );
        assert!(
            validate_connection_parameters(WLAN_CONNECTION_MODE_PROFILE, Some("Home"), 1,).is_ok()
        );
        assert_eq!(
            validate_connection_parameters(WLAN_CONNECTION_MODE_PROFILE, Some(""), 1),
            Err(ERROR_INVALID_PARAMETER)
        );
    }

    #[test]
    fn notification_callback_reads_connection_data_and_acm_bitmask() {
        let target = Dot11Ssid::from_bytes(b"ToolRS").unwrap();
        let mut connection = WlanConnectionNotificationData {
            wlanConnectionMode: WLAN_CONNECTION_MODE_PROFILE,
            strProfileName: [0; WLAN_MAX_NAME_LENGTH],
            dot11Ssid: target,
            dot11BssType: 1,
            bSecurityEnabled: 1,
            wlanReasonCode: 123,
            dwFlags: 0,
            strProfileXml: [0],
        };
        let mut data = WlanNotificationData {
            NotificationSource: WLAN_NOTIFICATION_SOURCE_ACM | 0x0000_0010,
            NotificationCode: WLAN_NOTIFICATION_ACM_CONNECTION_ATTEMPT_FAIL,
            InterfaceGuid: GUID {
                Data1: 0,
                Data2: 0,
                Data3: 0,
                Data4: [0; 8],
            },
            dwDataSize: std::mem::size_of::<WlanConnectionNotificationData>() as u32,
            pData: (&mut connection as *mut WlanConnectionNotificationData)
                as *mut std::os::raw::c_void,
        };
        let (tx, rx) = std::sync::mpsc::channel::<NotificationEvent>();
        let context = (&tx as *const Sender<NotificationEvent>) as *mut std::os::raw::c_void;
        unsafe { on_notification(&mut data, context) };

        let event = rx.recv().unwrap();
        assert_eq!(event.code, WLAN_NOTIFICATION_ACM_CONNECTION_ATTEMPT_FAIL);
        assert_eq!(event.reason, Some(123));
        assert!(event.ssid.as_ref().unwrap().same_bytes(&target));
    }

    fn connection_event(code: u32, ssid: &Dot11Ssid, reason: Option<u32>) -> NotificationEvent {
        NotificationEvent {
            code,
            guid: GUID {
                Data1: 0,
                Data2: 0,
                Data3: 0,
                Data4: [0; 8],
            },
            reason,
            ssid: Some(*ssid),
        }
    }

    #[test]
    fn connection_attempt_failure_waits_for_final_complete() {
        let target = Dot11Ssid::from_bytes(b"ToolRS").unwrap();
        let mut last_failure = None;
        let failed_attempt = connection_event(
            WLAN_NOTIFICATION_ACM_CONNECTION_ATTEMPT_FAIL,
            &target,
            Some(123),
        );
        assert!(connection_event_outcome(&failed_attempt, &target, &mut last_failure).is_none());
        assert_eq!(last_failure, Some(123));

        let completed = connection_event(
            WLAN_NOTIFICATION_ACM_CONNECTION_COMPLETE,
            &target,
            Some(ERROR_SUCCESS),
        );
        assert!(matches!(
            connection_event_outcome(&completed, &target, &mut last_failure),
            Some(ConnectOutcome::Connected)
        ));
    }

    #[test]
    fn final_connection_failure_uses_attempt_reason_when_needed() {
        let target = Dot11Ssid::from_bytes(b"ToolRS").unwrap();
        let mut last_failure = None;
        let failed_attempt = connection_event(
            WLAN_NOTIFICATION_ACM_CONNECTION_ATTEMPT_FAIL,
            &target,
            Some(123),
        );
        assert!(connection_event_outcome(&failed_attempt, &target, &mut last_failure).is_none());

        let completed = connection_event(WLAN_NOTIFICATION_ACM_CONNECTION_COMPLETE, &target, None);
        match connection_event_outcome(&completed, &target, &mut last_failure) {
            Some(ConnectOutcome::Failed(reason)) => assert_eq!(reason, Some(123)),
            _ => panic!("expected a final connection failure"),
        }
    }

    #[test]
    fn connection_events_for_other_ssids_are_ignored() {
        let target = Dot11Ssid::from_bytes(b"ToolRS").unwrap();
        let other = Dot11Ssid::from_bytes(b"OtherNet").unwrap();
        let mut last_failure = None;
        let event = connection_event(
            WLAN_NOTIFICATION_ACM_CONNECTION_ATTEMPT_FAIL,
            &other,
            Some(123),
        );
        assert!(connection_event_outcome(&event, &target, &mut last_failure).is_none());
        assert_eq!(last_failure, None);
    }
}
