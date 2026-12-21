//! 页面10：网络工具 (Ping / DNS 记录查询)

use super::ctl;
use crate::tools::{dns, ping};

pub struct Page {
    pub ctrls: Vec<isize>,
    edit_host: isize,
    edit_pingout: isize,
    edit_domain: isize,
    combo_type: isize,
    lv_dns: isize,
    main: isize,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        // --- Ping ---
        ctrls.push(ctl::label(m, "Ping 目标 (IPv4)", x, y + 6, 140, 18));
        let edit_host = ctl::edit_line(m, super::ID_NETKIT_HOST, x + 142, y + 3, w - 250, 24, false);
        ctl::set_text(&edit_host, "127.0.0.1");
        ctrls.push(edit_host);
        let btn_ping = ctl::button(m, "开始 Ping", super::ID_NETKIT_PING, x + w - 100, y + 2, 100, 26);
        ctrls.push(btn_ping);

        let edit_pingout = ctl::edit_multi(m, 0, x, y + 32, w, 176, true);
        ctl::set_text(
            &edit_pingout,
            "输入主机名或 IP 后点击“开始 Ping” — 发送 4 次 ICMP 回显, 统计丢包与延迟。",
        );
        ctrls.push(edit_pingout);

        // --- DNS ---
        ctrls.push(ctl::label(m, "DNS 查询", x, y + 224, 80, 18));
        let edit_domain = ctl::edit_line(m, super::ID_NETKIT_DOMAIN, x + 76, y + 221, w - 330, 24, false);
        ctl::set_text(&edit_domain, "example.com");
        ctrls.push(edit_domain);
        let combo_type = ctl::combo(m, super::ID_NETKIT_TYPE, x + w - 244, y + 221, 136, 24);
        for (label, _) in dns::TYPES {
            ctl::combo_add(&combo_type, label);
        }
        ctl::combo_select(&combo_type, 0);
        ctrls.push(combo_type);
        let btn_dns = ctl::button(m, "查询", super::ID_NETKIT_DNS, x + w - 100, y + 220, 100, 26);
        ctrls.push(btn_dns);

        let lv_dns = ctl::listview(m, super::ID_LV_DNS, x, y + 252, w, h - 252);
        ctl::lv_columns(
            lv_dns,
            &[
                ("类型", 80, false),
                ("数据", w - 80 - 70 - 2, false),
                ("TTL (秒)", 70, true),
            ],
        );
        ctrls.push(lv_dns);

        Self {
            ctrls,
            edit_host,
            edit_pingout,
            edit_domain,
            combo_type,
            lv_dns,
            main: m,
        }
    }

    pub fn do_ping(&self) {
        let host = ctl::get_text(&self.edit_host);
        let host = host.trim();
        if host.is_empty() {
            ctl::info(self.main, "请输入要 Ping 的主机名或 IP");
            return;
        }
        match ping::ping(host, 4, 1000) {
            Ok(lines) => ctl::set_text(&self.edit_pingout, &lines.join("\r\n")),
            Err(e) => ctl::error(self.main, &format!("Ping 失败: {e}")),
        }
    }

    pub fn do_dns(&self) {
        let domain = ctl::get_text(&self.edit_domain);
        let domain = domain.trim();
        if domain.is_empty() {
            ctl::info(self.main, "请输入要查询的域名");
            return;
        }
        let Some(idx) = ctl::combo_selected(&self.combo_type) else {
            ctl::info(self.main, "请选择记录类型");
            return;
        };
        let Some((_, ty)) = dns::TYPES.get(idx) else {
            return;
        };
        match dns::query(domain, *ty) {
            Ok(rows) => {
                ctl::lv_clear(self.lv_dns);
                if rows.is_empty() {
                    ctl::info(self.main, "查询成功, 但没有该类型的记录");
                }
                for (t, data, ttl) in rows {
                    ctl::lv_add_row(self.lv_dns, &[t, data, ttl]);
                }
            }
            Err(e) => ctl::error(self.main, &e),
        }
    }
}
