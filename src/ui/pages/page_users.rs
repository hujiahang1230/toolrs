//! 用户账户页：本地用户与组管理（写操作需要管理员）。

use crate::app_state::{AppState, InputContext, PendingAction};
use crate::core::events::{OperationRequest, OperationRisk};
use crate::tools::users;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::Ui;

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if !state.users_loaded {
        state.refresh_users();
    }
    let users_loading = state.task_running(state.task_ui.users_task);
    let members_loading = state.task_running(state.task_ui.group_members_task);
    page_scaffold(
        ui,
        "用户账户",
        "本地用户与组管理（netapi32）；写操作需要管理员权限。",
        |ui| {
            card(ui, palette, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("本地用户");
                    if ui.button("新建用户").with_mouse().clicked() {
                        if state.ensure_admin("新建用户") {
                            state.open_input(
                                "新建本地用户",
                                &[("账户名", ""), ("密码", "")],
                                true,
                                InputContext::NewUser,
                            );
                        }
                    }
                    if ui.button("禁用/启用").with_mouse().clicked() {
                        toggle_user(state);
                    }
                    if ui.button("修改密码").with_mouse().clicked() {
                        set_password(state);
                    }
                    if ui.button("删除账户").with_mouse().clicked() {
                        delete_user(state);
                    }
                    if ui
                        .add_enabled(!users_loading, egui::Button::new("刷新"))
                        .with_mouse()
                        .clicked()
                    {
                        state.refresh_users();
                    }
                    if users_loading {
                        ui.label("正在后台读取…");
                    }
                });
                let rows: Vec<Vec<String>> = state
                    .users
                    .iter()
                    .map(|u| {
                        vec![
                            u.name.clone(),
                            users::user_state(u.flags).to_string(),
                            u.comment.clone(),
                        ]
                    })
                    .collect();
                let mut sel = state.user_selected;
                data_table_rows(
                    ui,
                    "local_users",
                    &["账户", "状态", "描述"],
                    &[
                        ColSpec::Exact(200.0),
                        ColSpec::Exact(90.0),
                        ColSpec::Remainder(1.0),
                    ],
                    &rows,
                    &mut sel,
                );
                state.user_selected = sel;
                ui.label(state.users_status.as_str());
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("本地组");
                    if ui
                        .add_enabled(!members_loading, egui::Button::new("查询成员"))
                        .with_mouse()
                        .clicked()
                    {
                        state.query_group_members();
                    }
                    if ui.button("加入成员").with_mouse().clicked() {
                        add_member(state);
                    }
                    if ui.button("移除成员").with_mouse().clicked() {
                        remove_member(state);
                    }
                    if ui
                        .add_enabled(!users_loading, egui::Button::new("刷新组"))
                        .with_mouse()
                        .clicked()
                    {
                        state.refresh_groups();
                    }
                });
                ui.columns(2, |cols| {
                    let group_rows: Vec<Vec<String>> = state
                        .groups
                        .iter()
                        .map(|g| vec![g.name.clone(), g.comment.clone()])
                        .collect();
                    let mut gsel = state.group_selected;
                    data_table_rows(
                        &mut cols[0],
                        "local_groups",
                        &["组名", "描述"],
                        &[ColSpec::Exact(160.0), ColSpec::Remainder(1.0)],
                        &group_rows,
                        &mut gsel,
                    );
                    state.set_group_selected(gsel);

                    let member_rows: Vec<Vec<String>> = if state.members.is_empty() {
                        vec![vec!["（该组暂无成员或尚未查询）".to_string()]]
                    } else {
                        state.members.iter().map(|m| vec![m.clone()]).collect()
                    };
                    let mut msel = state.member_selected;
                    data_table_rows(
                        &mut cols[1],
                        "group_members",
                        &["成员（域\\账户）"],
                        &[ColSpec::Remainder(1.0)],
                        &member_rows,
                        &mut msel,
                    );
                    state.member_selected = msel;
                });
                ui.label(state.group_members_status.as_str());
                ui.label("提示：“查询成员”先选左侧组；移除成员先选右侧成员；操作需要管理员权限。");
            });
        },
    );
}

fn selected_user(state: &AppState) -> Option<users::UserRow> {
    state
        .user_selected
        .and_then(|i| state.users.get(i))
        .cloned()
}

fn toggle_user(state: &mut AppState) {
    let Some(u) = selected_user(state) else {
        state.notify_info("请先选中一个用户");
        return;
    };
    if !state.ensure_admin("禁用/启用用户") {
        return;
    }
    let disable = u.flags & crate::platform::windows::ffi::UF_ACCOUNTDISABLE == 0;
    let action = if disable { "禁用" } else { "启用" };
    state.request_confirm(
        OperationRequest::new(
            "变更账户状态",
            format!("确定{action}用户“{}”吗？", u.name),
            OperationRisk::SystemCritical,
            true,
        ),
        "禁用后该账户将无法登录本机。",
        PendingAction::ToggleUserDisabled {
            name: u.name,
            disable,
        },
    );
}

fn set_password(state: &mut AppState) {
    let Some(u) = selected_user(state) else {
        state.notify_info("请先选中一个用户");
        return;
    };
    if !state.ensure_admin("修改密码") {
        return;
    }
    state.open_input(
        format!("修改“{}”的密码", u.name),
        &[("新密码", "")],
        true,
        InputContext::SetPassword { user: u.name },
    );
}

fn delete_user(state: &mut AppState) {
    let Some(u) = selected_user(state) else {
        state.notify_info("请先选中一个用户");
        return;
    };
    if u.name.eq_ignore_ascii_case("administrator") || u.name.eq_ignore_ascii_case("guest") {
        state.notify_error("内置账户不允许在此删除");
        return;
    }
    if !state.ensure_admin("删除账户") {
        return;
    }
    state.request_confirm(
        OperationRequest::new(
            "删除账户",
            format!(
                "确定删除用户“{}”吗？\n\n该操作不可恢复，建议先禁用观察。",
                u.name
            ),
            OperationRisk::Destructive,
            true,
        ),
        "删除后该账户及其配置将被移除。",
        PendingAction::DeleteUser { name: u.name },
    );
}

fn add_member(state: &mut AppState) {
    let Some(group) = state.selected_group_name() else {
        state.notify_info("请先在左侧选中一个组");
        return;
    };
    if !state.ensure_admin("加入组成员") {
        return;
    }
    state.open_input(
        format!("向“{group}”加入成员"),
        &[("账户", r"用户名 或 域\用户名")],
        false,
        InputContext::AddGroupMember { group },
    );
}

fn remove_member(state: &mut AppState) {
    let Some(selected) = state.selected_group_name() else {
        state.notify_info("请先在左侧选中一个组");
        return;
    };
    if state.members_group.is_empty()
        || !state.members_group.eq_ignore_ascii_case(&selected)
    {
        state.notify_info("成员列表不属于当前组，请重新查询当前组的成员");
        return;
    }
    if state.members.is_empty() {
        state.notify_info("成员列表为空，请先查询成员");
        return;
    }
    let Some(idx) = state.member_selected else {
        state.notify_info("请先在右侧选中一个成员");
        return;
    };
    let Some(account) = state.members.get(idx).cloned() else {
        return;
    };
    if !state.ensure_admin("移除组成员") {
        return;
    }
    // 使用快照实际所属的组，而不是之后又变了的表格下标。
    let group = state.members_group.clone();
    state.request_confirm(
        OperationRequest::new(
            "移除组成员",
            format!("确定将“{account}”从“{group}”移除吗？"),
            OperationRisk::SystemCritical,
            true,
        ),
        "移除后该账户将失去该组的权限。",
        PendingAction::RemoveGroupMember { group, account },
    );
}
