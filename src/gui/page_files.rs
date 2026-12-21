//! 页面6：文件 (SHA-256 校验 / hosts / 环境变量)

use super::ctl;
use crate::tools::{env, hash, hosts};

pub struct Page {
    pub ctrls: Vec<isize>,
    edit_hashpath: isize,
    edit_hashresult: isize,
    edit_hosts: isize,
    edit_env: isize,
    main: isize,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        // --- SHA-256 ---
        ctrls.push(ctl::label(m, "SHA-256 文件校验", x, y + 2, 300, 18));
        let edit_hashpath = ctl::edit_line(m, super::ID_F_HASHFILE, x, y + 22, w - 206, 24, true);
        ctrls.push(edit_hashpath);
        let btn_browse = ctl::button(m, "选择文件…", super::ID_F_HASHBROWSE, x + w - 200, y + 21, 96, 26);
        let btn_hash = ctl::button(m, "计算哈希", super::ID_F_HASH, x + w - 98, y + 21, 98, 26);
        ctrls.push(btn_browse);
        ctrls.push(btn_hash);
        let edit_hashresult = ctl::edit_line(m, super::ID_F_HASHRESULT, x, y + 52, w, 24, true);
        ctl::set_text(&edit_hashresult, "尚未计算 — 选择文件后点击“计算哈希”");
        ctrls.push(edit_hashresult);

        // --- hosts ---
        ctrls.push(ctl::label(m, "hosts 文件", x, y + 90, 300, 18));
        let btn_hostedit = ctl::button(m, "用记事本编辑", super::ID_F_HOSTEDIT, x + w - 216, y + 86, 112, 26);
        let btn_hostrefresh = ctl::button(m, "重新读取", super::ID_F_HOSTREFRESH, x + w - 96, y + 86, 96, 26);
        ctrls.push(btn_hostedit);
        ctrls.push(btn_hostrefresh);
        let edit_hosts = ctl::edit_multi(m, super::ID_F_HOSTS, x, y + 110, w, 208, true);
        ctrls.push(edit_hosts);

        // --- 环境变量 ---
        ctrls.push(ctl::label(m, "环境变量 (只读)", x, y + 328, 300, 18));
        let btn_envrefresh = ctl::button(m, "重新读取", super::ID_F_ENVREFRESH, x + w - 96, y + 324, 96, 26);
        ctrls.push(btn_envrefresh);
        let edit_env = ctl::edit_multi(m, super::ID_F_ENV, x, y + 348, w, h - 348, true);
        ctrls.push(edit_env);

        let page = Self {
            ctrls,
            edit_hashpath,
            edit_hashresult,
            edit_hosts,
            edit_env,
            main: m,
        };
        page
    }

    pub fn browse_hash(&self) {
        let Some(path) = ctl::file_dialog(
            self.main,
            "选择要计算哈希的文件",
            &[("所有文件", "*.*")],
            None,
            false,
        ) else {
            return;
        };
        ctl::set_text(&self.edit_hashpath, &path);
        self.hash_file();
    }

    pub fn hash_file(&self) {
        let path = ctl::get_text(&self.edit_hashpath);
        let path = path.trim();
        if path.is_empty() {
            ctl::info(self.main, "请先选择一个文件");
            return;
        }
        match hash::hash_file(path) {
            Ok(digest) => {
                let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
                ctl::set_text(
                    &self.edit_hashresult,
                    &format!("{name}  SHA-256:  {digest}"),
                );
            }
            Err(e) => {
                ctl::set_text(&self.edit_hashresult, "计算失败");
                ctl::error(self.main, &format!("计算哈希失败: {e}"));
            }
        }
    }

    pub fn refresh_hosts(&self) {
        match hosts::read_hosts() {
            Ok(text) => ctl::set_text(&self.edit_hosts, &text),
            Err(e) => ctl::error(self.main, &e),
        }
    }

    /// 用记事本打开 hosts 文件 (需管理员权限才能保存)
    pub fn edit_hosts(&self) {
        let path = std::env::var("SystemRoot")
            .map(|r| format!("{r}\\System32\\drivers\\etc\\hosts"))
            .unwrap_or_else(|_| r"C:\\Windows\\System32\\drivers\\etc\\hosts".into());
        let notepad = crate::util::wide("notepad.exe");
        let path_w = crate::util::wide(&path);
        unsafe {
            crate::ffi::ShellExecuteW(
                self.main,
                crate::util::wide("open").as_ptr(),
                notepad.as_ptr(),
                path_w.as_ptr(),
                std::ptr::null(),
                crate::ffi::SW_SHOWNORMAL,
            );
        }
    }

    pub fn refresh_env(&self) {
        let rows = env::collect(None);
        let mut text = String::with_capacity(rows.len() * 48);
        for (k, v) in rows {
            text.push_str(&k);
            text.push_str("=");
            text.push_str(&v);
            text.push_str("\r\n");
        }
        ctl::set_text(&self.edit_env, &text);
    }
}
