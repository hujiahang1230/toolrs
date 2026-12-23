//! 页面11：文件搜索 (大文件 / 按文件名)

use super::ctl;
use super::task::{Outcome, Runner};
use crate::ffi;
use crate::tools::find;
use crate::util::{human_size, wide, wbuf};

pub struct Page {
    pub ctrls: Vec<isize>,
    edit_dir: isize,
    edit_mb: isize,
    edit_limit: isize,
    edit_pattern: isize,
    btn_big: isize,
    btn_name: isize,
    lv_big: isize,
    lv_found: isize,
    main: isize,
    /// 与 lv_big 行一一对应的完整路径 (双击定位用)
    big_paths: Vec<String>,
    found_paths: Vec<String>,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        // --- 大文件 ---
        ctrls.push(ctl::label(m, "目录", x, y + 6, 34, 18));
        let edit_dir = ctl::edit_line(m, super::ID_FIND_DIR, x + 36, y + 3, w - 452, 24, false);
        ctl::set_text(&edit_dir, r"C:\");
        ctrls.push(edit_dir);
        let btn_browse = ctl::button(m, "浏览…", super::ID_FIND_BROWSE, x + w - 410, y + 2, 84, 26);
        ctrls.push(btn_browse);
        ctrls.push(ctl::label(m, "≥", x + w - 318, y + 6, 14, 18));
        let edit_mb = ctl::edit_line(m, super::ID_FIND_MB, x + w - 302, y + 3, 60, 24, false);
        ctl::set_text(&edit_mb, "100");
        ctrls.push(edit_mb);
        ctrls.push(ctl::label(m, "MB · 最多", x + w - 236, y + 6, 66, 18));
        let edit_limit = ctl::edit_line(m, super::ID_FIND_LIMIT, x + w - 168, y + 3, 60, 24, false);
        ctl::set_text(&edit_limit, "500");
        ctrls.push(edit_limit);
        let btn_big = ctl::button(m, "搜索大文件", super::ID_FIND_BIG, x + w - 100, y + 2, 100, 26);
        ctrls.push(btn_big);

        let lv_big = ctl::listview(m, super::ID_LV_BIG, x, y + 32, w, 244);
        ctl::lv_columns(
            lv_big,
            &[
                ("完整路径", w - 130, false),
                ("大小", 128, true),
            ],
        );
        ctrls.push(lv_big);

        // --- 按名搜索 ---
        ctrls.push(ctl::label(m, "文件名包含", x, y + 292, 80, 18));
        let edit_pattern = ctl::edit_line(m, super::ID_FIND_PATTERN, x + 84, y + 289, w - 200, 24, false);
        ctl::set_text(&edit_pattern, ".log");
        ctrls.push(edit_pattern);
        let btn_name = ctl::button(m, "搜索", super::ID_FIND_NAME, x + w - 100, y + 288, 100, 26);
        ctrls.push(btn_name);

        let lv_found = ctl::listview(m, super::ID_LV_FOUND, x, y + 320, w, h - 320);
        ctl::lv_columns(
            lv_found,
            &[
                ("完整路径", w - 130, false),
                ("大小", 128, true),
            ],
        );
        ctrls.push(lv_found);

        Self {
            ctrls,
            edit_dir,
            edit_mb,
            edit_limit,
            edit_pattern,
            btn_big,
            btn_name,
            lv_big,
            lv_found,
            main: m,
            big_paths: Vec::new(),
            found_paths: Vec::new(),
        }
    }

    fn dir(&self) -> String {
        let d = ctl::get_text(&self.edit_dir);
        let d = d.trim().to_string();
        if d.is_empty() {
            r"C:\".to_string()
        } else {
            d
        }
    }

    pub fn browse_dir(&self) {
        let title = wide("选择要搜索的目录");
        let mut display = vec![0u16; 260];
        let bi = ffi::BROWSEINFOW {
            hwndOwner: self.main,
            pidlRoot: std::ptr::null_mut(),
            pszDisplayName: display.as_mut_ptr(),
            lpszTitle: title.as_ptr(),
            ulFlags: ffi::BIF_RETURNONLYFSDIRS,
            lpfn: std::ptr::null_mut(),
            lParam: 0,
            iImage: 0,
        };
        unsafe {
            let pidl = ffi::SHBrowseForFolderW(&bi);
            if pidl.is_null() {
                return;
            }
            let mut buf = vec![0u16; 512];
            if ffi::SHGetPathFromIDListW(pidl, buf.as_mut_ptr()) != 0 {
                let path = wbuf(&buf);
                ctl::set_text(&self.edit_dir, &path);
            }
            ffi::CoTaskMemFree(pidl);
        }
    }

    /// 搜索大文件 (2.1 迁移: 工作线程 + 可取消 + 进度; 2.5 扫描约定)
    pub fn search_big(&mut self, tasks: &Runner) {
        let dir = self.dir();
        let mb: u64 = ctl::get_text(&self.edit_mb).trim().parse().unwrap_or(100);
        let limit: usize = ctl::get_text(&self.edit_limit).trim().parse().unwrap_or(500);
        let limit = limit.clamp(1, 5000);
        let btn = self.btn_big;
        ctl::lv_clear(self.lv_big);
        self.big_paths.clear();
        tasks.start(btn, "正在扫描大文件…", move |cancel, tx| {
            let r = find::find_large(
                &dir,
                mb.saturating_mul(1024 * 1024),
                limit,
                &cancel,
                &mut |s| tx.report(s),
            );
            tx.finish(Outcome::FindBig(r));
        });
    }

    /// 大文件搜索完成 (UI 线程, 当前代) → 汇总文案给侧栏状态
    pub fn on_find_big(&mut self, res: Result<find::FindOut, String>) -> Option<String> {
        match res {
            Ok(out) => {
                ctl::lv_clear(self.lv_big);
                self.big_paths.clear();
                for (path, size) in &out.files {
                    ctl::lv_add_row(self.lv_big, &[path.clone(), human_size(*size)]);
                    self.big_paths.push(path.clone());
                }
                Some(Self::summary("大文件", &out))
            }
            Err(e) => {
                ctl::error(self.main, &e);
                None
            }
        }
    }

    /// 按文件名搜索 (2.1 迁移)
    pub fn search_name(&mut self, tasks: &Runner) {
        let dir = self.dir();
        let pat = ctl::get_text(&self.edit_pattern);
        let pat = pat.trim().to_string();
        if pat.is_empty() {
            ctl::info(self.main, "请输入文件名关键字");
            return;
        }
        let btn = self.btn_name;
        ctl::lv_clear(self.lv_found);
        self.found_paths.clear();
        tasks.start(btn, "正在搜索文件…", move |cancel, tx| {
            let r = find::search_files(&dir, &pat, 1000, &cancel, &mut |s| tx.report(s));
            tx.finish(Outcome::FindName(r));
        });
    }

    pub fn on_find_name(&mut self, res: Result<find::FindOut, String>) -> Option<String> {
        match res {
            Ok(out) => {
                ctl::lv_clear(self.lv_found);
                self.found_paths.clear();
                for (path, size) in &out.files {
                    ctl::lv_add_row(self.lv_found, &[path.clone(), human_size(*size)]);
                    self.found_paths.push(path.clone());
                }
                Some(Self::summary("文件名搜索", &out))
            }
            Err(e) => {
                ctl::error(self.main, &e);
                None
            }
        }
    }

    /// 扫描汇总 (2.5: 计数齐全不静默)
    fn summary(what: &str, out: &find::FindOut) -> String {
        let mut s = format!(
            "{what}: {} 项 (访问 {})",
            out.hits(),
            out.visited
        );
        if out.cloud > 0 {
            s.push_str(&format!(", 云占位跳过 {}", out.cloud));
        }
        if out.reparse > 0 {
            s.push_str(&format!(", reparse 跳过 {}", out.reparse));
        }
        if out.denied > 0 {
            s.push_str(&format!(", 不可访问 {}", out.denied));
        }
        if out.cancelled {
            s.push_str(" [已取消, 部分结果]");
        }
        s
    }

    /// 双击大文件列表 → 打开资源管理器并选中该文件
    pub fn reveal_selected(&self) {
        let Some(row) = ctl::lv_selected(self.lv_big) else {
            return;
        };
        let Some(path) = self.big_paths.get(row as usize) else {
            return;
        };
        let explorer = wide("explorer.exe");
        let params = format!("/select,\"{path}\"");
        let params = wide(&params);
        unsafe {
            ffi::ShellExecuteW(
                self.main,
                wide("open").as_ptr(),
                explorer.as_ptr(),
                params.as_ptr(),
                std::ptr::null(),
                ffi::SW_SHOWNORMAL,
            );
        }
    }
}
