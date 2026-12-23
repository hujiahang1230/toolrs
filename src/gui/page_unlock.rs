//! 页面23：文件解锁 (v0.3 4.6) — Restart Manager 列占用进程 + 结束进程
//!
//! - 路径可多填 (; 分隔), 浏览为追加; 相对路径由 tools 层补全
//! - 结论口径如实: RM 未报告 ≠ 绝对无人占用 (特殊打开方式可能检测不到)
//! - 结束复用 ps::kill (二次确认); 自身进程与关键进程 (RmCritical) 拒绝结束
//! - 查询为快速同步调用 (会话在 tools 内 Start→End 配对关闭), 不另起线程

use super::ctl;
use crate::ffi;
use crate::tools::ps;
use crate::tools::unlock::{self, LockerInfo};

pub struct Page {
    pub ctrls: Vec<isize>,
    edit_path: isize,
    lv: isize,
    lbl_sum: isize,
    main: isize,
    /// 与 LV 行序一致的占用进程列表
    rows: Vec<LockerInfo>,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "路径", x, y + 6, 44, 18));
        let edit_path = ctl::edit_line(m, super::ID_UL_PATH, x + 48, y + 3, w - 48 - 96 - 8 - 124 - 8, 24, false);
        ctrls.push(edit_path);
        let btn_browse = ctl::button(m, "浏览追加…", super::ID_UL_BROWSE, x + w - 96 - 8 - 124, y + 2, 96, 26);
        ctrls.push(btn_browse);
        let btn_run = ctl::button(m, "查找占用进程", super::ID_UL_RUN, x + w - 124, y + 2, 124, 26);
        ctrls.push(btn_run);

        let lbl_hint = ctl::label(
            m,
            "多个路径用 ; 分隔 (浏览为追加) · 相对路径按当前目录补全 · 依据 Windows Restart Manager 检测",
            x,
            y + 32,
            w,
            18,
        );
        ctrls.push(lbl_hint);

        let lv = ctl::listview(m, super::ID_UL_LV, x, y + 56, w, h - 56 - 62);
        ctl::lv_columns(
            lv,
            &[
                ("进程", 290, false),
                ("PID", 80, true),
                ("类型", 110, false),
                ("服务名", 180, false),
                ("状态", 120, false),
                ("会话", 64, true),
                ("可重启", 60, false),
            ],
        );
        ctrls.push(lv);

        let btn_kill = ctl::button(m, "结束选中进程", super::ID_UL_KILL, x, y + h - 58, 132, 26);
        ctrls.push(btn_kill);
        let btn_kill_all = ctl::button(m, "结束全部进程…", super::ID_UL_KILLALL, x + 140, y + h - 58, 140, 26);
        ctrls.push(btn_kill_all);
        let lbl_sum = ctl::label(
            m,
            "输入路径后点「查找占用进程」— 结束进程会丢失其未保存数据, 操作前请确认",
            x + 292,
            y + h - 54,
            w - 292,
            18,
        );
        ctrls.push(lbl_sum);

        Self {
            ctrls,
            edit_path,
            lv,
            lbl_sum,
            main: m,
            rows: Vec::new(),
        }
    }

    /// 浏览选择文件并追加进路径框 (; 分隔, 解析层去重)
    pub fn browse(&self) {
        let Some(p) = ctl::file_dialog(
            self.main,
            "选择要检测的文件 (可多次浏览逐个追加)",
            &[("所有文件", "*.*")],
            None,
            false,
        ) else {
            return;
        };
        let cur = ctl::get_text(self.edit_path);
        let next = if cur.trim().is_empty() {
            p
        } else {
            format!("{};{}", cur.trim_end_matches(';'), p)
        };
        ctl::set_text(&self.edit_path, &next);
    }

    /// 执行查询并刷新列表 (同步; 错误一律 MessageBox)
    pub fn run(&mut self) {
        let text = ctl::get_text(self.edit_path);
        let paths = unlock::parse_paths(&text);
        if paths.is_empty() {
            ctl::info(self.main, "请先输入路径, 或点「浏览追加…」选择文件");
            return;
        }
        let missing: Vec<&String> = paths
            .iter()
            .filter(|p| !std::path::Path::new(p.as_str()).exists())
            .collect();
        if !missing.is_empty() {
            let shown: Vec<&str> = missing.iter().map(|s| s.as_str()).collect();
            ctl::error(
                self.main,
                &format!("以下路径不存在, 请检查后重试:\n{}", shown.join("\n")),
            );
            return;
        }
        match unlock::query_lockers(&paths) {
            Err(e) => ctl::error(self.main, &format!("查找占用进程失败: {e}")),
            Ok(list) => {
                self.rows = list;
                ctl::lv_clear(self.lv);
                for l in &self.rows {
                    ctl::lv_add_row(
                        self.lv,
                        &[
                            if l.app_name.is_empty() {
                                "(无程序名)".to_string()
                            } else {
                                l.app_name.clone()
                            },
                            l.pid.to_string(),
                            unlock::app_type_text(l.app_type).to_string(),
                            l.service.clone(),
                            unlock::status_text(l.app_status),
                            if l.ts_session == u32::MAX {
                                "—".to_string()
                            } else {
                                l.ts_session.to_string()
                            },
                            if l.restartable { "是" } else { "否" }.to_string(),
                        ],
                    );
                }
                let sum = if self.rows.is_empty() {
                    format!(
                        "Restart Manager 未报告占用进程 (共 {} 个路径) — 以特殊方式打开的文件可能检测不到, 不保证绝对无人占用",
                        paths.len()
                    )
                } else {
                    format!(
                        "共 {} 个进程占用所选路径 ({} 个路径) — 选中可结束单个, 或点「结束全部进程」",
                        self.rows.len(),
                        paths.len()
                    )
                };
                ctl::set_text(&self.lbl_sum, &sum);
            }
        }
    }

    fn self_pid(&self) -> u32 {
        unsafe { ffi::GetCurrentProcessId() }
    }

    fn refusal_reason(&self, l: &LockerInfo) -> Option<&'static str> {
        if l.pid == self.self_pid() {
            Some("不能结束自身进程")
        } else if l.app_type == unlock::RM_CRITICAL {
            Some("关键进程 (RmCritical), 拒绝结束以免系统崩溃")
        } else if l.pid == 0 {
            Some("PID 0 不可结束")
        } else {
            None
        }
    }

    /// 结束选中进程 (复用 ps::kill; 二次确认; 成功后自动刷新列表)
    pub fn kill_selected(&mut self) {
        let Some(row) = ctl::lv_selected(self.lv) else {
            ctl::info(self.main, "先选中一行进程");
            return;
        };
        let Some(l) = self.rows.get(row as usize).cloned() else {
            return;
        };
        if let Some(r) = self.refusal_reason(&l) {
            ctl::error(self.main, r);
            return;
        }
        if !ctl::confirm(
            self.main,
            &format!(
                "结束进程 {} (PID {})?\n\n该进程可能有未保存的数据, 结束后文件占用随之解除, 数据不可恢复。确定?",
                l.app_name, l.pid
            ),
        ) {
            return;
        }
        match ps::kill(l.pid) {
            Ok(()) => {
                ctl::info(self.main, &format!("已结束 {} (PID {})", l.app_name, l.pid));
                self.run();
            }
            Err(e) => ctl::error(self.main, &format!("结束 {} (PID {}) 失败: {e}", l.app_name, l.pid)),
        }
    }

    /// 结束全部可结束进程 (预览=当前列表; 确认清单逐个列明; 失败逐条汇总)
    pub fn kill_all(&mut self) {
        if self.rows.is_empty() {
            ctl::info(self.main, "列表为空, 先点「查找占用进程」");
            return;
        }
        let self_pid = self.self_pid();
        let targets: Vec<LockerInfo> = self
            .rows
            .iter()
            .filter(|l| unlock::is_killable(l, self_pid))
            .cloned()
            .collect();
        let skipped = self.rows.len() - targets.len();
        if targets.is_empty() {
            ctl::error(self.main, "列表中的进程均不可结束 (自身/关键进程)");
            return;
        }
        let listing: Vec<String> = targets
            .iter()
            .map(|l| format!("{} (PID {})", l.app_name, l.pid))
            .collect();
        let mut prompt = format!(
            "将结束以下 {} 个进程:\n{}\n\n它们可能有未保存的数据, 结束后不可恢复。确定?",
            targets.len(),
            listing.join("\n")
        );
        if skipped > 0 {
            prompt.push_str(&format!("\n另有 {skipped} 个进程为自身/关键进程, 将跳过。"));
        }
        if !ctl::confirm(self.main, &prompt) {
            return;
        }
        let mut failures: Vec<String> = Vec::new();
        let mut done = 0usize;
        for l in &targets {
            match ps::kill(l.pid) {
                Ok(()) => done += 1,
                Err(e) => failures.push(format!("{} (PID {}): {}", l.app_name, l.pid, e)),
            }
        }
        self.run(); // 刷新为当前剩余占用
        if failures.is_empty() {
            ctl::info(self.main, &format!("已结束全部 {done} 个进程"));
        } else {
            ctl::error(
                self.main,
                &format!(
                    "已结束 {done} 个, 以下 {} 个失败:\n{}",
                    failures.len(),
                    failures.join("\n")
                ),
            );
        }
    }
}
