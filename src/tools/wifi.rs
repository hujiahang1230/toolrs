//! Wi-Fi 数据层：Native Wi-Fi 原始结果转换与后台操作。
//!
//! UI 只看到这里的 owned 数据；原始 WLAN 内存始终在 platform/windows/wlan 中释放。

use crate::platform::windows::ffi::GUID;
use crate::platform::windows::wlan;
use crate::util::{os_error, wbuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ssid(Vec<u8>);

const HEX_DIGITS: &[u8; 16] = b"0123456789ABCDEF";

fn push_hex_byte(output: &mut String, byte: u8) {
    output.push(HEX_DIGITS[(byte >> 4) as usize] as char);
    output.push(HEX_DIGITS[(byte & 0x0f) as usize] as char);
}

fn hex_display(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(2 + bytes.len() * 2);
    output.push_str("0x");
    for &byte in bytes {
        push_hex_byte(&mut output, byte);
    }
    output
}

fn format_bssid(bytes: &[u8; 6]) -> String {
    let mut output = String::with_capacity(17);
    for (index, byte) in bytes.iter().enumerate() {
        if index != 0 {
            output.push(':');
        }
        push_hex_byte(&mut output, *byte);
    }
    output
}

impl Ssid {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > wlan::DOT11_SSID_MAX_LENGTH {
            return Err("SSID 长度超过 32 字节".into());
        }
        Ok(Self(bytes.to_vec()))
    }

    fn from_raw(raw: &wlan::Dot11Ssid) -> Result<Self, String> {
        if raw.uSSIDLength as usize > wlan::DOT11_SSID_MAX_LENGTH {
            return Err("WLAN 返回了无效的 SSID 长度".into());
        }
        Self::from_bytes(raw.bytes())
    }

    pub fn to_raw(&self) -> Result<wlan::Dot11Ssid, String> {
        wlan::Dot11Ssid::from_bytes(&self.0).ok_or_else(|| "SSID 长度超过 32 字节".into())
    }

    /// SSID 是任意字节，不保证 UTF-8。非文本或含控制字符时显示 hex，避免
    /// 用 replacement character 假装看到了原始名称。
    pub fn display(&self) -> String {
        if self.0.is_empty() {
            return "(隐藏 SSID)".into();
        }
        match std::str::from_utf8(&self.0) {
            Ok(text) if !text.chars().any(|c| c.is_control()) => text.to_string(),
            _ => hex_display(&self.0),
        }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interface {
    pub guid: GUID,
    pub description: String,
    pub state: u32,
}

impl Interface {
    fn from_raw(raw: &wlan::WlanInterfaceInfo) -> Self {
        Self {
            guid: raw.InterfaceGuid,
            description: wbuf(&raw.strInterfaceDescription),
            state: raw.isState,
        }
    }

    pub fn state_label(&self) -> &'static str {
        match self.state {
            0 => "未就绪",
            1 => "已连接",
            2 => "Ad Hoc 已形成",
            3 => "断开中",
            4 => "未连接",
            5 => "正在关联",
            6 => "正在发现网络",
            7 => "正在认证",
            _ => "未知状态",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub flags: u32,
}

impl Profile {
    fn from_raw(raw: &wlan::WlanProfileInfo) -> Self {
        Self {
            name: wbuf(&raw.strProfileName),
            flags: raw.dwFlags,
        }
    }

    pub fn scope(&self) -> &'static str {
        match self.flags & (wlan::WLAN_PROFILE_GROUP_POLICY | wlan::WLAN_PROFILE_USER) {
            wlan::WLAN_PROFILE_GROUP_POLICY => "组策略",
            wlan::WLAN_PROFILE_USER => "当前用户",
            _ => "未知范围",
        }
    }
}

/// 明文 Wi-Fi 密码仅保存于当前页面会话。Debug 始终脱敏，避免状态或日志
/// 无意中输出密码；调用方只能通过显式的复制操作使用 `as_str`。
#[derive(PartialEq, Eq)]
pub struct ProfilePassword(String);

impl ProfilePassword {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn masked(&self) -> &'static str {
        "••••••••"
    }
}

impl std::fmt::Debug for ProfilePassword {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ProfilePassword([redacted])")
    }
}

pub struct WifiProfileKeyOutput {
    pub interface: Interface,
    pub profile_name: String,
    pub password: ProfilePassword,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub ssid: Ssid,
    pub profile_name: String,
    pub signal_quality: u32,
    pub security_enabled: bool,
    pub auth: String,
    pub cipher: String,
    pub connectable: bool,
    pub has_profile: bool,
    pub connected: bool,
    pub bss_type: u32,
    pub not_connectable_reason: u32,
}

impl Network {
    fn from_raw(raw: &wlan::WlanAvailableNetwork) -> Result<Self, String> {
        Ok(Self {
            ssid: Ssid::from_raw(&raw.dot11Ssid)?,
            profile_name: wbuf(&raw.strProfileName),
            signal_quality: raw.wlanSignalQuality.min(100),
            security_enabled: raw.bSecurityEnabled != 0,
            auth: auth_name(raw.dot11DefaultAuthAlgorithm),
            cipher: cipher_name(raw.dot11DefaultCipherAlgorithm),
            connectable: raw.bNetworkConnectable != 0,
            has_profile: raw.dwFlags & wlan::WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0,
            connected: raw.dwFlags & wlan::WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
            bss_type: raw.dot11BssType,
            not_connectable_reason: raw.wlanNotConnectableReason,
        })
    }

    /// 是否可以由当前实现发起连接。加密网络必须有可使用的已有配置；
    /// 开放网络可使用 discovery_unsecure，不保存新配置。
    pub fn connection_profile(&self) -> Result<Option<&str>, String> {
        if !self.connectable {
            return Err(format!(
                "网络“{}”当前不可连接（原因码 0x{:08X}）",
                self.ssid.display(),
                self.not_connectable_reason
            ));
        }
        if self.has_profile || !self.profile_name.is_empty() {
            if self.profile_name.is_empty() {
                return Err("WLAN 标记了已有配置，但未返回配置名称".into());
            }
            return Ok(Some(&self.profile_name));
        }
        if self.security_enabled {
            return Err(format!(
                "加密网络“{}”尚无可用配置。请先在 Windows「网络和 Internet > Wi-Fi > 管理已知网络」中添加，或选择已有配置的网络。",
                self.ssid.display()
            ));
        }
        Ok(None)
    }

    pub fn bss_type_label(&self) -> &'static str {
        bss_type_name(self.bss_type)
    }

    pub fn status_label(&self) -> &'static str {
        if self.connected {
            "已连接"
        } else if !self.connectable {
            "不可连接"
        } else {
            "可连接"
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentConnection {
    pub state: u32,
    pub ssid: Ssid,
    pub profile_name: String,
    pub bss_type: u32,
    pub bssid: Option<[u8; 6]>,
    pub signal_quality: u32,
    pub rx_rate: Option<u32>,
    pub tx_rate: Option<u32>,
    pub security_enabled: bool,
    pub one_x_enabled: bool,
    pub auth: String,
    pub cipher: String,
}

impl CurrentConnection {
    fn from_raw(raw: &wlan::WlanConnectionAttributes) -> Result<Self, String> {
        let association = raw.wlanAssociationAttributes;
        let security = raw.wlanSecurityAttributes;
        Ok(Self {
            state: raw.isState,
            ssid: Ssid::from_raw(&association.dot11Ssid)?,
            profile_name: wbuf(&raw.strProfileName),
            bss_type: association.dot11BssType,
            bssid: Some(association.dot11Bssid),
            signal_quality: association.wlanSignalQuality.min(100),
            rx_rate: Some(association.ulRxRate),
            tx_rate: Some(association.ulTxRate),
            security_enabled: security.bSecurityEnabled != 0,
            one_x_enabled: security.bOneXEnabled != 0,
            auth: auth_name(security.dot11AuthAlgorithm),
            cipher: cipher_name(security.dot11CipherAlgorithm),
        })
    }

    pub fn bss_type_label(&self) -> &'static str {
        bss_type_name(self.bss_type)
    }

    pub fn bssid_display(&self) -> String {
        self.bssid
            .as_ref()
            .map(|bytes| format_bssid(bytes))
            .unwrap_or_else(|| "-".into())
    }

    /// 连接通知确认后立即显示目标网络；速率和 BSSID 留空，直到下次读取当前连接。
    pub fn from_connected_network(network: &Network) -> Self {
        Self {
            state: 1,
            ssid: network.ssid.clone(),
            profile_name: network.profile_name.clone(),
            bss_type: network.bss_type,
            bssid: None,
            signal_quality: network.signal_quality,
            rx_rate: None,
            tx_rate: None,
            security_enabled: network.security_enabled,
            one_x_enabled: false,
            auth: network.auth.clone(),
            cipher: network.cipher.clone(),
        }
    }
}

pub struct ScanOutput {
    pub interface: Interface,
    pub networks: Vec<Network>,
}

pub enum WifiScanOutcome {
    Completed(ScanOutput),
    Cancelled,
}

pub struct ConnectOutput {
    pub interface: Interface,
    pub network: Network,
}

pub enum WifiConnectOutcome {
    Connected(ConnectOutput),
    Cancelled,
}

pub struct DisconnectOutput {
    pub interface: Interface,
}

pub enum WifiDisconnectOutcome {
    Disconnected(DisconnectOutput),
    Cancelled,
}

pub fn auth_name(value: u32) -> String {
    match value {
        1 => "开放系统",
        2 => "共享密钥",
        3 => "WPA",
        4 => "WPA-PSK",
        5 => "WPA None",
        6 => "RSNA",
        7 => "WPA2-PSK",
        8 => "WPA3",
        9 => "WPA3-SAE",
        10 => "OWE",
        11 => "WPA3-ENT",
        _ => return format!("未知 (0x{value:08X})"),
    }
    .into()
}

pub fn cipher_name(value: u32) -> String {
    match value {
        0x00 => "无",
        0x01 => "WEP40",
        0x02 => "TKIP",
        0x04 => "CCMP",
        0x05 => "WEP104",
        0x06 => "BIP",
        0x08 => "GCMP",
        0x09 => "GCMP-256",
        0x0a => "CCMP-256",
        0x0b => "BIP-GMAC-128",
        0x0c => "BIP-GMAC-256",
        0x0d => "BIP-CMAC-256",
        0x100 => "WPA/RSN 组密钥",
        0x101 => "WEP",
        _ => return format!("未知 (0x{value:08X})"),
    }
    .into()
}

pub fn bss_type_name(value: u32) -> &'static str {
    match value {
        1 => "基础设施模式",
        2 => "Ad Hoc",
        3 => "任意类型",
        _ => "未知类型",
    }
}

fn api_error(operation: &str, code: u32) -> String {
    if code == wlan::ERROR_ACCESS_DENIED {
        format!(
            "{operation}失败：访问被拒绝。请检查 Windows「隐私和安全 > 定位」中是否允许 ToolRS 使用精确位置，以及 WLAN AutoConfig 服务和无线网卡驱动。"
        )
    } else if code == wlan::ERROR_INVALID_STATE {
        format!("{operation}失败：当前网卡状态不允许此操作，请刷新后重试")
    } else {
        format!("{operation}失败：{}", os_error(code))
    }
}

fn reason_error(operation: &str, reason: Option<u32>) -> String {
    match reason {
        Some(code) => format!(
            "{operation}失败：{}（0x{code:08X}）",
            wlan::reason_code_to_string(code)
        ),
        None => format!("{operation}失败：WLAN 通知未携带原因码"),
    }
}

pub fn interfaces() -> Result<Vec<Interface>, String> {
    let client = wlan::Client::open().map_err(|e| api_error("打开 WLAN", e))?;
    client
        .interfaces()
        .map(|rows| rows.iter().map(Interface::from_raw).collect())
        .map_err(|e| api_error("枚举无线网卡", e))
}

pub fn profiles(interface: &Interface) -> Result<Vec<Profile>, String> {
    let client = wlan::Client::open().map_err(|e| api_error("打开 WLAN", e))?;
    client
        .profiles(&interface.guid)
        .map(|rows| rows.iter().map(Profile::from_raw).collect())
        .map_err(|e| api_error("读取 Wi-Fi 配置", e))
}

fn profile_key_error(code: u32) -> String {
    if code == wlan::ERROR_ACCESS_DENIED {
        "读取 Wi-Fi 密码失败：访问被拒绝。请以管理员身份运行 ToolRS 后重试。".into()
    } else {
        format!("读取 Wi-Fi 密码失败：{}", os_error(code))
    }
}

/// 在用户确认并具备管理员权限后读取一个已保存配置的文本密码。
/// 返回前不写日志，也不把整段 profile XML 暴露给 UI 或任务历史。
pub fn profile_password(
    interface: &Interface,
    profile_name: &str,
    cancel: &AtomicBool,
) -> Result<WifiProfileKeyOutput, String> {
    if cancel.load(Ordering::SeqCst) {
        return Err("已取消".into());
    }
    if profile_name.is_empty() {
        return Err("请选择要查看密码的 Wi-Fi 配置".into());
    }
    let client = wlan::Client::open().map_err(profile_key_error)?;
    let key = client
        .profile_key(&interface.guid, profile_name)
        .map_err(|error| match error {
            wlan::ProfileKeyError::Api(code) => profile_key_error(code),
            wlan::ProfileKeyError::Invalid(message) => {
                format!("读取 Wi-Fi 密码失败：{message}")
            }
        })?;
    if cancel.load(Ordering::SeqCst) {
        return Err("已取消".into());
    }
    Ok(WifiProfileKeyOutput {
        interface: interface.clone(),
        profile_name: profile_name.to_string(),
        password: ProfilePassword::new(key.key_material.into_string()),
    })
}

pub fn current_connection(interface: &Interface) -> Result<CurrentConnection, String> {
    let client = wlan::Client::open().map_err(|e| api_error("打开 WLAN", e))?;
    let raw = client
        .current_connection(&interface.guid)
        .map_err(|e| api_error("读取当前连接", e))?;
    CurrentConnection::from_raw(&raw)
}

pub fn scan(
    interface: &Interface,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(String),
) -> Result<WifiScanOutcome, String> {
    if cancel.load(Ordering::SeqCst) {
        return Ok(WifiScanOutcome::Cancelled);
    }
    let client = wlan::Client::open().map_err(|e| api_error("打开 WLAN", e))?;
    let mut report = |text: &str| progress(text.to_string());
    let outcome = client
        .scan(&interface.guid, cancel, &mut report)
        .map_err(|e| api_error("扫描 Wi-Fi", e))?;
    match outcome {
        wlan::ScanOutcome::Completed => {
            if cancel.load(Ordering::SeqCst) {
                return Ok(WifiScanOutcome::Cancelled);
            }
            let rows = client
                .available_networks(&interface.guid)
                .map_err(|e| api_error("读取可用 Wi-Fi 网络", e))?;
            let networks = rows
                .iter()
                .map(Network::from_raw)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(WifiScanOutcome::Completed(ScanOutput {
                interface: interface.clone(),
                networks,
            }))
        }
        wlan::ScanOutcome::Cancelled => Ok(WifiScanOutcome::Cancelled),
        wlan::ScanOutcome::Timeout => {
            Err("Wi-Fi 扫描超时，请稍后重试；Windows 可能仍在完成扫描".into())
        }
        wlan::ScanOutcome::Failed(reason) => Err(reason_error("Wi-Fi 扫描", reason)),
    }
}

pub fn connect(
    interface: &Interface,
    network: &Network,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(String),
) -> Result<WifiConnectOutcome, String> {
    let profile = network.connection_profile()?;
    let raw_ssid = network.ssid.to_raw()?;
    if cancel.load(Ordering::SeqCst) {
        return Ok(WifiConnectOutcome::Cancelled);
    }
    let client = wlan::Client::open().map_err(|e| api_error("打开 WLAN", e))?;
    let mut report = |text: &str| progress(text.to_string());
    let outcome = client
        .connect(
            &interface.guid,
            profile,
            &raw_ssid,
            network.bss_type,
            cancel,
            &mut report,
        )
        .map_err(|e| api_error("连接 Wi-Fi", e))?;
    match outcome {
        wlan::ConnectOutcome::Connected => Ok(WifiConnectOutcome::Connected(ConnectOutput {
            interface: interface.clone(),
            network: network.clone(),
        })),
        wlan::ConnectOutcome::Cancelled => Ok(WifiConnectOutcome::Cancelled),
        wlan::ConnectOutcome::Timeout => {
            Err("等待连接结果超时；Windows 可能仍在继续连接，请刷新当前连接后重试".into())
        }
        wlan::ConnectOutcome::Failed(reason) => Err(reason_error("连接 Wi-Fi", reason)),
    }
}

pub fn disconnect(
    interface: &Interface,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(String),
) -> Result<WifiDisconnectOutcome, String> {
    if cancel.load(Ordering::SeqCst) {
        return Ok(WifiDisconnectOutcome::Cancelled);
    }
    let client = wlan::Client::open().map_err(|e| api_error("打开 WLAN", e))?;
    let mut report = |text: &str| progress(text.to_string());
    let outcome = client
        .disconnect(&interface.guid, cancel, &mut report)
        .map_err(|e| api_error("断开 Wi-Fi", e))?;
    match outcome {
        wlan::DisconnectOutcome::Disconnected => {
            Ok(WifiDisconnectOutcome::Disconnected(DisconnectOutput {
                interface: interface.clone(),
            }))
        }
        wlan::DisconnectOutcome::Cancelled => Ok(WifiDisconnectOutcome::Cancelled),
        wlan::DisconnectOutcome::Timeout => {
            Err("等待断开结果超时；Windows 可能仍在处理断开操作，请刷新后重试".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(security: bool, has_profile: bool, profile: &str) -> Network {
        Network {
            ssid: Ssid::from_bytes(b"TestNet").unwrap(),
            profile_name: profile.into(),
            signal_quality: 80,
            security_enabled: security,
            auth: "WPA2-PSK".into(),
            cipher: "CCMP".into(),
            connectable: true,
            has_profile,
            connected: false,
            bss_type: 1,
            not_connectable_reason: 0,
        }
    }

    #[test]
    fn ssid_preserves_non_utf8_and_rejects_overflow() {
        let ssid = Ssid::from_bytes(&[0x66, 0x80, 0x61]).unwrap();
        assert_eq!(ssid.display(), "0x668061");
        assert_eq!(ssid.to_raw().unwrap().bytes(), &[0x66, 0x80, 0x61]);
        assert!(Ssid::from_bytes(&[0; 33]).is_err());
        assert_eq!(Ssid::from_bytes(b"").unwrap().display(), "(隐藏 SSID)");
    }

    #[test]
    fn hex_display_preserves_every_nibble_and_max_length() {
        let ssid = Ssid::from_bytes(&[0x00, 0x01, 0x0f, 0x10, 0xab, 0xff]).unwrap();
        assert_eq!(ssid.display(), "0x00010F10ABFF");

        let max_length = Ssid::from_bytes(&[0xa5; 32]).unwrap();
        let display = max_length.display();
        assert_eq!(display.len(), 2 + 32 * 2);
        assert!(display.starts_with("0xA5A5"));
        assert!(display.ends_with("A5A5"));
    }

    #[test]
    fn bssid_display_is_colon_separated_uppercase_hex() {
        assert_eq!(
            format_bssid(&[0x00, 0x1a, 0x2b, 0x3c, 0x4d, 0xff]),
            "00:1A:2B:3C:4D:FF"
        );
    }

    #[test]
    fn profile_password_debug_and_mask_never_expose_the_value() {
        let password = ProfilePassword::new("p&ss<word>".into());
        assert_eq!(password.as_str(), "p&ss<word>");
        assert_eq!(password.masked(), "••••••••");
        assert!(!format!("{password:?}").contains("p&ss"));
    }

    #[test]
    fn utf8_ssid_is_displayed_without_replacement() {
        assert_eq!(
            Ssid::from_bytes("咖啡".as_bytes()).unwrap().display(),
            "咖啡"
        );
        assert_eq!(
            Ssid::from_bytes(b"bad\nname").unwrap().display(),
            "0x6261640A6E616D65"
        );
    }

    #[test]
    fn open_network_uses_discovery_without_profile() {
        assert_eq!(
            network(false, false, "").connection_profile().unwrap(),
            None
        );
    }

    #[test]
    fn secured_network_requires_a_named_profile() {
        assert!(network(true, false, "").connection_profile().is_err());
        assert_eq!(
            network(true, true, "Home").connection_profile().unwrap(),
            Some("Home")
        );
        assert!(network(true, true, "").connection_profile().is_err());
    }

    #[test]
    fn algorithm_names_cover_common_and_unknown_values() {
        assert_eq!(auth_name(7), "WPA2-PSK");
        assert_eq!(auth_name(9), "WPA3-SAE");
        assert_eq!(cipher_name(4), "CCMP");
        assert!(auth_name(0xdead).contains("未知"));
    }

    #[test]
    fn access_denied_explains_location_permission() {
        let message = api_error("扫描 Wi-Fi", wlan::ERROR_ACCESS_DENIED);
        assert!(message.contains("精确位置"));
    }
}
