//! Wi-Fi 页：网卡、当前连接、可用网络和已保存配置。
//! 页面不直接调用 tools/Win32；系统操作经 AppState 和后台任务完成。

use crate::app_state::AppState;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::{Button, Label, RichText, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if !state.wifi.loaded {
        state.refresh_wifi_interfaces();
    }
    let busy = state.wifi_task_busy();
    page_scaffold(
        ui,
        "Wi-Fi",
        "查看无线网卡、当前连接和可用网络。扫描/读取当前连接可能触发 Windows 精确位置权限提示；只有点击后才执行。",
        |ui| {
            ui.horizontal_wrapped(|ui| {
                let current_index = state.wifi.interface_selected.unwrap_or(0);
                let selected_text = state
                    .wifi
                    .selected_interface()
                    .map(|interface| interface.description.clone())
                    .unwrap_or_else(|| "无可用无线网卡".into());
                let mut combo_index = current_index;
                egui::ComboBox::from_id_salt("wifi_interface")
                    .selected_text(selected_text)
                    .show_ui(ui, |ui| {
                        for (index, interface) in state.wifi.interfaces.iter().enumerate() {
                            ui.selectable_value(
                                &mut combo_index,
                                index,
                                interface.description.clone(),
                            );
                        }
                    });
                if combo_index != current_index {
                    state.clear_wifi_profile_password();
                    state.wifi.select_interface(combo_index);
                }
                if ui.button("刷新网卡").with_mouse().clicked() {
                    state.refresh_wifi_interfaces();
                }
                if ui.button("读取当前连接").with_mouse().clicked() {
                    state.refresh_wifi_status();
                }
                if ui
                    .add_enabled(!busy, Button::new("扫描网络"))
                    .with_mouse()
                    .clicked()
                {
                    state.start_wifi_scan();
                }
                if busy && ui.button("取消 Wi-Fi 任务").with_mouse().clicked() {
                    let task = if state.task_running(state.task_ui.wifi_scan_task) {
                        state.task_ui.wifi_scan_task
                    } else if state.task_running(state.task_ui.wifi_connect_task) {
                        state.task_ui.wifi_connect_task
                    } else if state.task_running(state.task_ui.wifi_disconnect_task) {
                        state.task_ui.wifi_disconnect_task
                    } else if state.task_running(state.task_ui.wifi_profile_key_task) {
                        state.task_ui.wifi_profile_key_task
                    } else {
                        0
                    };
                    state.cancel_task(task);
                }
                if ui.button("Windows Wi-Fi 设置").with_mouse().clicked() {
                    state.open_wifi_settings();
                }
            });
            ui.add(Label::new(RichText::new(&state.wifi.status).italics()).wrap());
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("当前连接");
                if let Some(current) = &state.wifi.current {
                    ui.add(Label::new(format!("SSID：{}", current.ssid.display())).wrap());
                    ui.add(
                        Label::new(format!(
                            "配置：{}",
                            if current.profile_name.is_empty() {
                                "-"
                            } else {
                                &current.profile_name
                            }
                        ))
                        .wrap(),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("信号：{}%", current.signal_quality));
                        ui.label(format!(
                            "安全：{}",
                            if current.security_enabled { "已启用" } else { "未启用" }
                        ));
                        ui.label(format!("认证：{}", current.auth));
                        ui.label(format!("加密：{}", current.cipher));
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("模式：{}", current.bss_type_label()));
                        ui.label(format!(
                            "1X：{}",
                            if current.one_x_enabled { "启用" } else { "未启用" }
                        ));
                        ui.label(format!(
                            "Rx/Tx：{} / {} Mbps",
                            current.rx_rate.map(|v| v.to_string()).unwrap_or_else(|| "-".into()),
                            current.tx_rate.map(|v| v.to_string()).unwrap_or_else(|| "-".into())
                        ));
                    });
                    ui.add(Label::new(format!("BSSID：{}", current.bssid_display())).wrap());
                } else if let Some(network) = state.wifi.connected_network() {
                    ui.add(Label::new(format!("SSID：{}", network.ssid.display())).wrap());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("信号：{}%", network.signal_quality));
                        ui.label(format!(
                            "安全：{}",
                            if network.security_enabled { "已启用" } else { "未启用" }
                        ));
                        ui.label(format!("认证：{}", network.auth));
                        ui.label(format!("加密：{}", network.cipher));
                    });
                    ui.add(
                        Label::new("这是扫描结果中的连接标记；点击“读取当前连接”可获取速率和 BSSID。")
                            .wrap(),
                    );
                } else {
                    ui.add(
                        Label::new(
                            state
                                .wifi
                                .current_error
                                .clone()
                                .unwrap_or_else(|| "尚未读取当前连接。".into()),
                        )
                        .wrap(),
                    );
                }
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("可用网络");
                let rows: Vec<Vec<String>> = state
                    .wifi
                    .networks
                    .iter()
                    .map(|network| {
                        vec![
                            network.ssid.display(),
                            format!("{}%", network.signal_quality),
                            if network.security_enabled {
                                "加密".into()
                            } else {
                                "开放".into()
                            },
                            network.auth.clone(),
                            network.cipher.clone(),
                            if !network.profile_name.is_empty() {
                                network.profile_name.clone()
                            } else if network.has_profile {
                                "已有配置".into()
                            } else {
                                "无".into()
                            },
                            network.status_label().into(),
                        ]
                    })
                    .collect();
                if rows.is_empty() {
                    ui.add(
                        Label::new("尚无扫描结果。点击“扫描网络”后在此查看；加密网络需要已有配置才能连接。")
                            .wrap(),
                    );
                } else {
                    let mut selected = state.wifi.network_selected;
                    data_table_rows(
                        ui,
                        "wifi_networks",
                        &["SSID", "信号", "安全", "认证", "加密", "配置", "状态"],
                        &[
                            ColSpec::Remainder(1.0),
                            ColSpec::Exact(52.0),
                            ColSpec::Exact(52.0),
                            ColSpec::Exact(92.0),
                            ColSpec::Exact(72.0),
                            ColSpec::Remainder(1.0),
                            ColSpec::Exact(64.0),
                        ],
                        &rows,
                        &mut selected,
                    );
                    state.wifi.network_selected = selected;
                }
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let can_connect = !busy
                        && state
                            .wifi
                            .selected_network()
                            .is_some_and(|network| network.connectable);
                    if ui
                        .add_enabled(can_connect, Button::new("连接选中网络"))
                        .with_mouse()
                        .on_hover_text("加密网络必须先有已保存配置；开放网络不会保存新配置")
                        .clicked()
                    {
                        state.request_wifi_connect();
                    }
                    let can_disconnect = !busy
                        && state
                            .wifi
                            .selected_interface()
                            .is_some_and(|interface| interface.state == 1);
                    if ui
                        .add_enabled(can_disconnect, Button::new("断开当前连接"))
                        .with_mouse()
                        .clicked()
                    {
                        state.request_wifi_disconnect();
                    }
                    if !rows.is_empty()
                        && ui.button("导出可用网络 CSV").with_mouse().clicked()
                    {
                        state.export_table(
                            "导出 Wi-Fi 网络",
                            "wifi_networks.csv",
                            &["SSID", "信号", "安全", "认证", "加密", "配置", "状态"],
                            &rows,
                        );
                    }
                });
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.strong("已保存配置");
                if state.wifi.profiles.is_empty() {
                    ui.add(Label::new("没有已保存配置，或当前网卡未返回配置列表。").wrap());
                } else {
                    let rows: Vec<Vec<String>> = state
                        .wifi
                        .profiles
                        .iter()
                        .map(|profile| vec![profile.name.clone(), profile.scope().into()])
                        .collect();
                    let mut selected = state.wifi.profile_selected;
                    data_table_rows(
                        ui,
                        "wifi_profiles",
                        &["配置名称", "范围"],
                        &[ColSpec::Remainder(1.0), ColSpec::Exact(110.0)],
                        &rows,
                        &mut selected,
                    );
                    state.select_wifi_profile(selected);

                    let can_view = state.wifi.selected_profile().is_some()
                        && !state.wifi_task_busy();
                    if ui
                        .add_enabled(can_view, Button::new("查看密码"))
                        .with_mouse()
                        .on_hover_text("需管理员权限；密码默认隐藏，仅当前会话保留")
                        .clicked()
                    {
                        state.request_wifi_profile_password();
                    }

                    if state.wifi.profile_password.is_some() {
                        ui.add_space(6.0);
                        let profile_name = state
                            .wifi
                            .profile_password_profile
                            .clone()
                            .unwrap_or_default();
                        let mut reveal = state.wifi.profile_password_revealed;
                        let mut copy_requested = false;
                        let mut clear_requested = false;
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("配置“{profile_name}”的密码："));
                            ui.checkbox(&mut reveal, "显示");
                            if ui
                                .add_enabled(reveal, Button::new("复制密码"))
                                .with_mouse()
                                .clicked()
                            {
                                copy_requested = true;
                            }
                            if ui.button("清除").with_mouse().clicked() {
                                clear_requested = true;
                            }
                        });
                        if clear_requested {
                            state.clear_wifi_profile_password();
                        } else {
                            state.wifi.profile_password_revealed = reveal;
                            if reveal {
                                if let Some(password) = state.wifi.profile_password.as_ref() {
                                    ui.add(Label::new(password.as_str().to_string()).wrap());
                                }
                            } else if let Some(password) = state.wifi.profile_password.as_ref() {
                                ui.label(password.masked());
                            }
                            if copy_requested {
                                state.copy_wifi_profile_password();
                            }
                        }
                    }
                }
                ui.add(
                    Label::new("可见网络连接时会自动使用已有配置；新增加密网络请在 Windows Wi-Fi 设置中完成。ToolRS 不保存或导出密码；查看密码需管理员确认，默认隐藏且仅当前会话保留。复制会写入系统剪贴板。")
                        .wrap(),
                );
            });
        },
    );
}
