//! Wi-Fi 页面状态：网卡选择、当前连接、可用网络和已保存配置。
//! 所有系统操作仍由 AppState 的后台任务执行。

use crate::tools::wifi::{CurrentConnection, Interface, Network, Profile, ProfilePassword};

#[derive(Debug, Default)]
pub struct WifiState {
    pub interfaces: Vec<Interface>,
    pub interface_selected: Option<usize>,
    pub current: Option<CurrentConnection>,
    pub current_error: Option<String>,
    pub networks: Vec<Network>,
    pub network_selected: Option<usize>,
    pub profiles: Vec<Profile>,
    pub profile_selected: Option<usize>,
    /// 仅当前页面会话；ProfilePassword 的 Debug 已脱敏。
    pub profile_password: Option<ProfilePassword>,
    pub profile_password_profile: Option<String>,
    pub profile_password_revealed: bool,
    pub loaded: bool,
    pub status: String,
}

impl WifiState {
    pub fn new() -> Self {
        Self {
            status: "点击“刷新网卡”开始；扫描和读取当前连接需要显式操作。".into(),
            ..Self::default()
        }
    }

    pub fn selected_interface(&self) -> Option<&Interface> {
        self.interface_selected
            .and_then(|index| self.interfaces.get(index))
    }

    pub fn selected_network(&self) -> Option<&Network> {
        self.network_selected
            .and_then(|index| self.networks.get(index))
    }

    pub fn connected_network(&self) -> Option<&Network> {
        self.networks.iter().find(|network| network.connected)
    }

    pub fn selected_profile(&self) -> Option<&Profile> {
        self.profile_selected
            .and_then(|index| self.profiles.get(index))
    }

    pub fn set_profile_selected(&mut self, selected: Option<usize>) {
        let selected = selected.filter(|index| *index < self.profiles.len());
        if selected == self.profile_selected {
            return;
        }
        self.profile_selected = selected;
        self.clear_profile_password();
    }

    pub fn set_profiles(&mut self, profiles: Vec<Profile>) {
        self.profiles = profiles;
        self.profile_selected = None;
        self.clear_profile_password();
    }

    pub fn clear_profile_password(&mut self) {
        self.profile_password = None;
        self.profile_password_profile = None;
        self.profile_password_revealed = false;
    }

    fn clear_interface_data(&mut self) {
        self.current = None;
        self.current_error = None;
        self.networks.clear();
        self.network_selected = None;
        self.profiles.clear();
        self.profile_selected = None;
        self.clear_profile_password();
    }

    /// 按 GUID 保留选择，避免刷新后下标漂移到另一张网卡。
    pub fn set_interfaces(&mut self, interfaces: Vec<Interface>) {
        let previous = self
            .selected_interface()
            .map(|interface| (interface.guid, interface.state));
        let previous_guid = previous.as_ref().map(|value| value.0);
        let previous_state = previous.as_ref().map(|value| value.1);
        self.interfaces = interfaces;
        let next = previous_guid
            .and_then(|guid| {
                self.interfaces
                    .iter()
                    .position(|interface| interface.guid == guid)
            })
            .or(if self.interfaces.is_empty() {
                None
            } else {
                Some(0)
            });
        let next_interface = next.and_then(|index| self.interfaces.get(index));
        let next_guid = next_interface.map(|interface| interface.guid);
        let next_state = next_interface.map(|interface| interface.state);
        let state_changed =
            previous_guid.is_some() && previous_guid == next_guid && previous_state != next_state;
        self.interface_selected = next;
        if previous_guid != next_guid || self.interfaces.is_empty() || state_changed {
            self.clear_interface_data();
        }
        if state_changed {
            self.current_error = Some("网卡状态已变化，请重新读取当前连接。".into());
        }
    }

    pub fn select_interface(&mut self, index: usize) {
        if index >= self.interfaces.len() || self.interface_selected == Some(index) {
            return;
        }
        self.interface_selected = Some(index);
        self.clear_interface_data();
    }

    pub fn set_networks(&mut self, networks: Vec<Network>) {
        self.networks = networks;
        if self
            .network_selected
            .is_some_and(|index| index >= self.networks.len())
        {
            self.network_selected = None;
        }
    }

    pub fn set_interface_state(&mut self, guid: crate::platform::windows::ffi::GUID, state: u32) {
        if let Some(interface) = self.interfaces.iter_mut().find(|item| item.guid == guid) {
            interface.state = state;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::windows::ffi::GUID;

    fn guid(value: u32) -> GUID {
        GUID {
            Data1: value,
            Data2: 0,
            Data3: 0,
            Data4: [0; 8],
        }
    }

    fn interface(value: u32) -> Interface {
        Interface {
            guid: guid(value),
            description: format!("Wi-Fi {value}"),
            state: 4,
        }
    }

    fn network() -> Network {
        Network {
            ssid: crate::tools::wifi::Ssid::from_bytes(b"old").unwrap(),
            profile_name: String::new(),
            signal_quality: 1,
            security_enabled: false,
            auth: String::new(),
            cipher: String::new(),
            connectable: true,
            has_profile: false,
            connected: false,
            bss_type: 1,
            not_connectable_reason: 0,
        }
    }

    #[test]
    fn refresh_preserves_selected_interface_by_guid() {
        let mut state = WifiState::new();
        state.set_interfaces(vec![interface(1), interface(2)]);
        state.select_interface(1);
        state.set_interfaces(vec![interface(2), interface(1)]);
        assert_eq!(state.interface_selected, Some(0));
        assert_eq!(state.selected_interface().unwrap().guid, guid(2));
    }

    #[test]
    fn changing_interface_clears_stale_network_results() {
        let mut state = WifiState::new();
        state.set_interfaces(vec![interface(1), interface(2)]);
        state.networks.push(network());
        state.network_selected = Some(0);
        state.profile_password = Some(ProfilePassword::new("do-not-leak".into()));
        state.profile_password_profile = Some("old".into());
        state.select_interface(1);
        assert!(state.networks.is_empty());
        assert_eq!(state.network_selected, None);
        assert!(state.current.is_none());
        assert!(state.profile_password.is_none());
        assert!(state.profile_password_profile.is_none());
    }

    #[test]
    fn profile_password_is_cleared_on_selection_refresh_and_debug() {
        let mut state = WifiState::new();
        state.set_profiles(vec![
            Profile {
                name: "one".into(),
                flags: 0,
            },
            Profile {
                name: "two".into(),
                flags: 0,
            },
        ]);
        state.profile_selected = Some(0);
        state.profile_password = Some(ProfilePassword::new("do-not-leak".into()));
        state.profile_password_profile = Some("one".into());
        state.profile_password_revealed = true;
        assert!(!format!("{state:?}").contains("do-not-leak"));

        state.set_profile_selected(Some(1));
        assert!(state.profile_password.is_none());
        assert!(state.profile_password_profile.is_none());
        assert!(!state.profile_password_revealed);

        state.profile_selected = Some(0);
        state.profile_password = Some(ProfilePassword::new("do-not-leak".into()));
        state.set_profiles(vec![Profile {
            name: "new".into(),
            flags: 0,
        }]);
        assert!(state.profile_password.is_none());
        assert_eq!(state.profile_selected, None);
    }

    #[test]
    fn interface_state_change_invalidates_stale_connection_results() {
        let mut state = WifiState::new();
        state.set_interfaces(vec![interface(1)]);
        state.current = Some(CurrentConnection::from_connected_network(&network()));
        state.networks.push(network());
        state.profiles.push(Profile {
            name: "old".into(),
            flags: 0,
        });

        let mut connected = interface(1);
        connected.state = 1;
        state.set_interfaces(vec![connected]);

        assert_eq!(state.interface_selected, Some(0));
        assert!(state.current.is_none());
        assert!(state.networks.is_empty());
        assert!(state.profiles.is_empty());
        assert!(state.current_error.is_some());
    }
}
