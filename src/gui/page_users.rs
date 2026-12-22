//! 页面11：本地用户与组管理 (netapi32: NetUser*/NetLocalGroup*)

use super::ctl;
use super::dialog;
use crate::tools::users::{self, GroupRow, UserRow};

pub struct Page {
    pub ctrls: Vec<isize>,
    lv_users: isize,
    lv_groups: isize,
    lv_members: isize,
    main: isize,
    users: Vec<UserRow>,
    groups: Vec<GroupRow>,
    members: Vec<String>,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        // —— 用户段 ——
        ctrls.push(ctl::label(m, "本地用户", x, y + 4, 120, 18));
        let btn_new = ctl::button(m, "新建用户", super::ID_U_NEW, x + w - 484, y + 2, 92, 26);
        let btn_toggle = ctl::button(m, "禁用/启用", super::ID_U_TOGGLE, x + w - 386, y + 2, 92, 26);
        let btn_pass = ctl::button(m, "修改密码", super::ID_U_PASS, x + w - 288, y + 2, 92, 26);
        let btn_del = ctl::button(m, "删除账户", super::ID_U_DELETE, x + w - 190, y + 2, 92, 26);
        let btn_refresh = ctl::button(m, "刷新", super::ID_U_REFRESH, x + w - 92, y + 2, 92, 26);
        for b in [btn_new, btn_toggle, btn_pass, btn_del, btn_refresh] {
            ctrls.push(b);
        }

        let lv_users = ctl::listview(m, super::ID_LV_USERS, x, y + 30, w, 190);
        ctl::lv_columns(
            lv_users,
            &[
                ("账户", 180, false),
                ("状态", 80, false),
                ("描述", w - 180 - 80 - 2, false),
            ],
        );
        ctrls.push(lv_users);

        // —— 组段 ——
        let gy = y + 30 + 190 + 10;
        ctrls.push(ctl::label(m, "本地组", x, gy + 4, 120, 18));
        let btn_query = ctl::button(m, "查询成员", super::ID_G_QUERY, x + w - 386, gy + 2, 92, 26);
        let btn_add = ctl::button(m, "加入成员", super::ID_G_ADD, x + w - 288, gy + 2, 92, 26);
        let btn_rm = ctl::button(m, "移除成员", super::ID_G_DEL, x + w - 190, gy + 2, 92, 26);
        let btn_gref = ctl::button(m, "刷新组", super::ID_G_REFRESH, x + w - 92, gy + 2, 92, 26);
        for b in [btn_query, btn_add, btn_rm, btn_gref] {
            ctrls.push(b);
        }

        let ly = gy + 30;
        let lh = h - (ly - y) - 24;
        let lw = 340;
        let lv_groups = ctl::listview(m, super::ID_LV_GROUPS, x, ly, lw, lh);
        ctl::lv_columns(lv_groups, &[("组名", 170, false), ("描述", lw - 170 - 2, false)]);
        ctrls.push(lv_groups);

        let mx = x + lw + 8;
        let mw = w - lw - 8;
        let lv_members = ctl::listview(m, super::ID_LV_MEMBERS, mx, ly, mw, lh);
        ctl::lv_columns(lv_members, &[("成员 (域\\账户)", mw - 2, false)]);
        ctrls.push(lv_members);

        ctrls.push(ctl::label(
            m,
            "提示: “查询成员”先选左侧组; 移除成员先选右侧成员; 操作需要管理员权限",
            x,
            ly + lh + 4,
            700,
            18,
        ));

        Self {
            ctrls,
            lv_users,
            lv_groups,
            lv_members,
            main: m,
            users: Vec::new(),
            groups: Vec::new(),
            members: Vec::new(),
        }
    }

    pub fn refresh(&mut self) {
        match users::list_users() {
            Ok(rows) => {
                ctl::lv_clear(self.lv_users);
                self.users.clear();
                for u in &rows {
                    ctl::lv_add_row(
                        self.lv_users,
                        &[u.name.clone(), users::user_state(u.flags).to_string(), u.comment.clone()],
                    );
                    self.users.push(u.clone());
                }
            }
            Err(e) => ctl::error(self.main, &e),
        }
        self.refresh_groups();
    }

    fn refresh_groups(&mut self) {
        match users::list_groups() {
            Ok(rows) => {
                ctl::lv_clear(self.lv_groups);
                self.groups.clear();
                for g in &rows {
                    ctl::lv_add_row(self.lv_groups, &[g.name.clone(), g.comment.clone()]);
                    self.groups.push(g.clone());
                }
            }
            Err(e) => ctl::error(self.main, &e),
        }
    }

    fn selected_user(&self) -> Option<&UserRow> {
        let row = ctl::lv_selected(self.lv_users)?;
        self.users.get(row as usize)
    }

    fn selected_group(&self) -> Option<&GroupRow> {
        let row = ctl::lv_selected(self.lv_groups)?;
        self.groups.get(row as usize)
    }

    pub fn new_user(&mut self) {
        let Some(fields) = dialog::input_dialog(self.main, "新建本地用户", &[("账户名", ""), ("密码", "")])
        else {
            return;
        };
        let name = fields[0].trim().to_string();
        if name.is_empty() {
            ctl::error(self.main, "账户名不能为空");
            return;
        }
        match users::create_user(&name, &fields[1]) {
            Ok(()) => {
                ctl::info(self.main, &format!("用户 “{name}” 已创建"));
                self.refresh();
            }
            Err(e) => ctl::error(self.main, &e),
        }
    }

    pub fn toggle_disable(&mut self) {
        let Some(u) = self.selected_user() else {
            ctl::info(self.main, "请先选中一个用户");
            return;
        };
        let disable = u.flags & crate::ffi::UF_ACCOUNTDISABLE == 0;
        let action = if disable { "禁用" } else { "启用" };
        if !ctl::confirm(
            self.main,
            &format!("确定{action}用户 “{}” 吗?", u.name),
        ) {
            return;
        }
        match users::set_disabled(&u.name, u.flags, disable) {
            Ok(()) => self.refresh(),
            Err(e) => ctl::error(self.main, &e),
        }
    }

    pub fn set_password(&mut self) {
        let Some(u) = self.selected_user() else {
            ctl::info(self.main, "请先选中一个用户");
            return;
        };
        let Some(fields) =
            dialog::input_dialog(self.main, &format!("修改 “{}” 的密码", u.name), &[("新密码", "")])
        else {
            return;
        };
        match users::set_password(&u.name, &fields[0]) {
            Ok(()) => ctl::info(self.main, "密码已更新"),
            Err(e) => ctl::error(self.main, &e),
        }
    }

    pub fn delete_user(&mut self) {
        let Some(u) = self.selected_user() else {
            ctl::info(self.main, "请先选中一个用户");
            return;
        };
        if u.name.eq_ignore_ascii_case("administrator") || u.name.eq_ignore_ascii_case("guest") {
            ctl::error(self.main, "内置账户不允许在此删除");
            return;
        }
        if !ctl::confirm(
            self.main,
            &format!(
                "确定删除用户 “{}” 吗?\n\n该操作不可恢复, 建议先禁用观察。",
                u.name
            ),
        ) {
            return;
        }
        match users::delete_user(&u.name) {
            Ok(()) => {
                ctl::info(self.main, "账户已删除");
                self.refresh();
            }
            Err(e) => ctl::error(self.main, &e),
        }
    }

    pub fn query_members(&mut self) {
        let Some(g) = self.selected_group() else {
            ctl::info(self.main, "请先在左侧选中一个组");
            return;
        };
        match users::list_members(&g.name) {
            Ok(rows) => {
                ctl::lv_clear(self.lv_members);
                self.members.clear();
                for r in &rows {
                    ctl::lv_add_row(self.lv_members, &[r.account.clone()]);
                    self.members.push(r.account.clone());
                }
                if self.members.is_empty() {
                    ctl::lv_add_row(self.lv_members, &["(该组暂无成员)".to_string()]);
                }
            }
            Err(e) => ctl::error(self.main, &e),
        }
    }

    pub fn add_member(&mut self) {
        let Some(g) = self.selected_group() else {
            ctl::info(self.main, "请先在左侧选中一个组");
            return;
        };
        let Some(fields) = dialog::input_dialog(
            self.main,
            &format!("向 “{}” 加入成员", g.name),
            &[("账户", "用户名 或 域\\用户名")],
        ) else {
            return;
        };
        let account = fields[0].trim().to_string();
        if account.is_empty() {
            return;
        }
        match users::add_member(&g.name, &account) {
            Ok(()) => {
                ctl::info(self.main, "已加入");
                self.query_members();
            }
            Err(e) => ctl::error(self.main, &e),
        }
    }

    pub fn del_member(&mut self) {
        let Some(g) = self.selected_group() else {
            ctl::info(self.main, "请先在左侧选中一个组");
            return;
        };
        let Some(row) = ctl::lv_selected(self.lv_members) else {
            ctl::info(self.main, "请先在右侧选中一个成员");
            return;
        };
        let Some(account) = self.members.get(row as usize) else {
            return;
        };
        if !ctl::confirm(
            self.main,
            &format!("确定将 “{account}” 从 “{}” 移除吗?", g.name),
        ) {
            return;
        }
        match users::del_member(&g.name, account) {
            Ok(()) => self.query_members(),
            Err(e) => ctl::error(self.main, &e),
        }
    }
}
