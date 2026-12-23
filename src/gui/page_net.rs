//! 页面3：网络 (netstat — 适配器 / TCP 表 / 端口探测)

use super::ctl;
use super::task::{Outcome, Runner};
use crate::tools::{net, netstat};

pub struct Page {
    pub ctrls: Vec<isize>,
    lv_ad: isize,
    lv_tcp: isize,
    edit_host: isize,
    edit_port: isize,
    btn_probe: isize,
    lbl_probe: isize,
    main: isize,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        let btn_refresh = ctl::button(m, "刷新", super::ID_NET_REFRESH, x + w - 88, y, 88, 26);
        ctrls.push(btn_refresh);
        ctrls.push(ctl::label(m, "网络适配器", x, y + 4, 300, 18));
        let lv_ad = ctl::listview(m, super::ID_LV_AD, x, y + 24, w, 160);
        ctl::lv_columns(
            lv_ad,
            &[
                ("索引", 50, true),
                ("名称", 150, false),
                ("类型", 70, false),
                ("状态", 70, false),
                ("地址", 60, true),
                ("MAC", 140, false),
                ("MTU", 60, true),
                ("IP 地址", w - 50 - 150 - 70 - 70 - 60 - 140 - 60 - 2, false),
            ],
        );
        ctrls.push(lv_ad);

        ctrls.push(ctl::label(m, "TCP 连接", x, y + 192, 300, 18));
        let lv_tcp = ctl::listview(m, super::ID_LV_TCP, x, y + 212, w, h - 212 - 56);
        ctl::lv_columns(
            lv_tcp,
            &[
                ("协议", 60, false),
                ("本地地址", 210, false),
                ("远程地址", 210, false),
                ("状态", 100, false),
                ("PID", 70, true),
                ("进程", w - 60 - 210 - 210 - 100 - 70 - 2, false),
            ],
        );
        ctrls.push(lv_tcp);

        // 端口探测行
        let py = y + h - 44;
        ctrls.push(ctl::label(m, "端口探测:", x, py + 3, 70, 18));
        let edit_host = ctl::edit_line(m, super::ID_NET_HOST, x + 74, py, 180, 22, false);
        ctl::set_text(&edit_host, "127.0.0.1");
        ctrls.push(edit_host);
        let edit_port = ctl::edit_line(m, super::ID_NET_PORT, x + 260, py, 66, 22, false);
        ctl::set_text(&edit_port, "80");
        ctrls.push(edit_port);
        let btn_probe = ctl::button(m, "探测", super::ID_NET_PROBE, x + 332, py - 1, 72, 24);
        ctrls.push(btn_probe);
        let lbl_probe = ctl::label(m, "输入主机与端口后点击探测", x + 414, py + 3, w - 414, 18);
        ctrls.push(lbl_probe);

        Self {
            ctrls,
            lv_ad,
            lv_tcp,
            edit_host,
            edit_port,
            btn_probe,
            lbl_probe,
            main: m,
        }
    }

    pub fn refresh(&mut self) {
        match net::collect_adapters() {
            Ok(rows) => {
                ctl::lv_clear(self.lv_ad);
                for row in rows {
                    let mut cells = row;
                    cells.resize(8, String::new());
                    ctl::lv_add_row(self.lv_ad, &cells);
                }
            }
            Err(e) => ctl::error(self.main, &format!("枚举网卡失败: {e}")),
        }

        match netstat::collect() {
            Ok(conns) => {
                ctl::lv_clear(self.lv_tcp);
                for c in &conns {
                    ctl::lv_add_row(
                        self.lv_tcp,
                        &[
                            c.proto.to_string(),
                            c.local.clone(),
                            c.remote.clone(),
                            c.state.to_string(),
                            c.pid.to_string(),
                            c.name.clone(),
                        ],
                    );
                }
            }
            Err(e) => ctl::error(self.main, &format!("枚举 TCP 连接失败: {e}")),
        }
    }

    /// 端口探测 (2.1 首批迁移: 工作线程 + 可取消 + 进度)
    pub fn probe(&self, tasks: &Runner) {
        let host = ctl::get_text(self.edit_host);
        let host = host.trim().to_string();
        if host.is_empty() {
            ctl::info(self.main, "请输入主机 (IP 或域名)");
            return;
        }
        let port_str = ctl::get_text(self.edit_port);
        let port_str = port_str.trim().to_string();
        if port_str.is_empty() {
            ctl::info(self.main, "请输入端口号 (1-65535)");
            return;
        }
        let p: u16 = match port_str.parse() {
            Ok(v) if v > 0 => v,
            _ => {
                ctl::error(self.main, "端口号必须是 1-65535 的整数");
                return;
            }
        };
        let btn = self.btn_probe;
        ctl::set_text(&self.lbl_probe, "探测中…");
        tasks.start(btn, "正在探测端口…", move |cancel, tx| {
            let r = crate::tools::port::probe(&host, p, &cancel, &mut |s| tx.report(s));
            let out = match r {
                Ok((lines, c)) => (Ok(lines), c),
                Err(e) => (Err(e), false),
            };
            tx.finish(Outcome::Port(out.0, out.1));
        });
    }

    /// 探测完成回调 (UI 线程, 当前代)
    pub fn on_probe(&self, res: Result<Vec<String>, String>, cancelled: bool) {
        match res {
            Ok(lines) => {
                if cancelled {
                    ctl::set_text(&self.lbl_probe, "已取消 (部分结果见详情)");
                    ctl::info(self.main, &lines.join("\n"));
                } else if lines.len() == 1 {
                    ctl::set_text(&self.lbl_probe, &lines[0]);
                } else {
                    ctl::set_text(&self.lbl_probe, "完成 (多地址结果见详情)");
                    ctl::info(self.main, &lines.join("\n"));
                }
            }
            Err(e) => ctl::error(self.main, &e),
        }
    }
}
