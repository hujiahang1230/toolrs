//! 页面21：重复文件查找 (v0.3 4.3) — 三级漏斗结果 + 每组留一份 + 回收站删除

use super::ctl;
use super::task::{Outcome, Runner};
use crate::ffi;
use crate::tools::dup::{self, DupOut};
use crate::util::{human_size, wide, wbuf};

pub struct Page {
    pub ctrls: Vec<isize>,
    edit_dir: isize,
    btn_run: isize,
    lv: isize,
    lbl_sum: isize,
    main: isize,
    /// 行 → 路径 (与 LV 行序一致)
    rows: Vec<String>,
    /// 行 → 组号 (0-based; 用于「每组保留一份」)
    row_group: Vec<usize>,
    out: Option<DupOut>,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "目录", x, y + 6, 34, 18));
        let edit_dir = ctl::edit_line(m, super::ID_DP_DIR, x + 36, y + 3, w - 460, 24, false);
        ctl::set_text(&edit_dir, r"C:\");
        ctrls.push(edit_dir);
        ctrls.push(ctl::button(m, "浏览…", super::ID_DP_BROWSE, x + w - 418, y + 2, 84, 26));
        let btn_run = ctl::button(m, "开始查找", super::ID_DP_RUN, x + w - 100, y + 2, 100, 26);
        ctrls.push(btn_run);

        let lv = ctl::listview(m, super::ID_DP_LV, x, y + 34, w - 124, h - 96);
        ctl::lv_columns(
            lv,
            &[
                ("组", 50, false),
                ("路径", 520, false),
                ("大小", 90, true),
                ("SHA-256", 180, false),
            ],
        );
        // 复选框 = 将被删除 (默认全不选 = 不删任何东西)
        unsafe {
            ffi::SendMessageW(
                lv,
                ffi::LVM_SETEXTENDEDLISTVIEWSTYLE,
                (ffi::LVS_EX_CHECKBOXES | ffi::LVS_EX_FULLROWSELECT) as usize,
                (ffi::LVS_EX_CHECKBOXES | ffi::LVS_EX_FULLROWSELECT) as isize,
            );
        }
        ctrls.push(lv);

        ctrls.push(ctl::button(m, "每组保留一份", super::ID_DP_KEEP, x, y + h - 58, 132, 26));
        ctrls.push(ctl::button(m, "删除勾选项…", super::ID_DP_DEL, x + 140, y + h - 58, 132, 26));
        let lbl_sum = ctl::label(
            m,
            "三级漏斗: 大小分组 → 前64KB部分哈希 → 全量SHA-256 · 云占位不打开 · 硬链接不误报 · 删除=回收站(可恢复)",
            x + 284,
            y + h - 54,
            w - 284,
            18,
        );
        ctrls.push(lbl_sum);

        Self {
            ctrls,
            edit_dir,
            btn_run,
            lv,
            lbl_sum,
            main: m,
            rows: Vec::new(),
            row_group: Vec::new(),
            out: None,
        }
    }

    pub fn browse(&self) {
        let title = wide("选择要扫描的目录");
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
                ctl::set_text(&self.edit_dir, &wbuf(&buf));
            }
            ffi::CoTaskMemFree(pidl);
        }
    }

    pub fn run(&mut self, tasks: &Runner) {
        let dir = ctl::get_text(&self.edit_dir);
        let dir = dir.trim().to_string();
        if dir.is_empty() {
            ctl::info(self.main, "请先填写目录");
            return;
        }
        let btn = self.btn_run;
        ctl::lv_clear(self.lv);
        self.rows.clear();
        self.row_group.clear();
        self.out = None;
        tasks.start(btn, "正在扫描查找重复文件…", move |cancel, tx| {
            let r = dup::find(&dir, &cancel, &mut |s| tx.report(s));
            tx.finish(Outcome::Dup(r));
        });
    }

    /// 结果到达 (UI 线程, 当前代)
    pub fn on_dup(&mut self, res: Result<DupOut, String>) -> Option<String> {
        match res {
            Ok(out) => {
                ctl::lv_clear(self.lv);
                self.rows.clear();
                self.row_group.clear();
                for (gi, g) in out.groups.iter().enumerate() {
                    for f in &g.files {
                        let cells = vec![
                            format!("#{}", gi + 1),
                            f.path.clone(),
                            human_size(f.size),
                            format!("{}…", &g.sha256[..12]),
                        ];
                        ctl::lv_add_row(self.lv, &cells);
                        self.rows.push(f.path.clone());
                        self.row_group.push(gi);
                    }
                }
                let s = &out.stats;
                let sum = format!(
                    "重复组 {} · 待选文件 {} · 跳过云端 {} · 无法读取 {} · 硬链接折叠 {} · 零字节 {}",
                    s.dup_groups, self.rows.len(), s.cloud_skipped, s.unreadable,
                    s.links_collapsed, s.zero_skipped
                );
                ctl::set_text(&self.lbl_sum, &sum);
                self.out = Some(out);
                Some(format!("找到 {} 个重复组", self.rows.len().min(999)))
            }
            Err(e) => {
                if e != "已取消" {
                    ctl::error(self.main, &e);
                } else {
                    ctl::set_text(&self.lbl_sum, "已取消");
                }
                None
            }
        }
    }

    /// 「每组保留一份」: 每组首行不勾 (保留), 其余勾选 (待删)
    pub fn keep_one(&self) {
        if self.rows.is_empty() {
            ctl::info(self.main, "还没有结果");
            return;
        }
        let mut last_group: Option<usize> = None;
        for (i, &g) in self.row_group.iter().enumerate() {
            let first = last_group != Some(g);
            last_group = Some(g);
            // 勾选 = 待删; 每组第一份保留 (不勾)
            self.set_checked(i, !first);
        }
    }

    fn set_checked(&self, row: usize, checked: bool) {
        let mut it: ffi::LVITEMW = unsafe { std::mem::zeroed() };
        it.mask = ffi::LVIF_STATE;
        it.iItem = row as i32;
        it.stateMask = ffi::LVIS_STATEIMAGEMASK;
        // 状态映像: 1=不勾 2=勾 (位于 bit12-15)
        it.state = if checked { 0x2000 } else { 0x1000 };
        unsafe {
            ffi::SendMessageW(self.lv, ffi::LVM_SETITEMSTATE, row, &it as *const _ as isize);
        }
    }

    fn is_checked(&self, row: usize) -> bool {
        let mut it: ffi::LVITEMW = unsafe { std::mem::zeroed() };
        it.mask = ffi::LVIF_STATE;
        it.iItem = row as i32;
        it.stateMask = ffi::LVIS_STATEIMAGEMASK;
        unsafe {
            ffi::SendMessageW(
                self.lv,
                ffi::LVM_GETITEMSTATE,
                row,
                &mut it as *mut _ as isize,
            );
        }
        (it.state & ffi::LVIS_STATEIMAGEMASK) >> 12 == 2
    }

    /// 删除勾选项 → 回收站 (可恢复); 失败/残留如实列出
    pub fn del_checked(&self) {
        let picked: Vec<&String> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(i, _)| self.is_checked(*i))
            .map(|(_, p)| p)
            .collect();
        if picked.is_empty() {
            ctl::info(self.main, "没有勾选任何文件。\n提示: 「每组保留一份」可快速勾选每组的重复项。");
            return;
        }
        // 破坏性操作三件套: 预览 + 二次确认 + 可回滚 (回收站)
        let mut preview = String::from("将把以下文件移入回收站 (每组保留的未勾选, 不受影响):\n\n");
        for p in picked.iter().take(10) {
            preview.push_str(&format!("  {p}\n"));
        }
        if picked.len() > 10 {
            preview.push_str(&format!("  … 共 {} 个\n", picked.len()));
        }
        preview.push_str("\n文件可从回收站恢复。继续?");
        if !ctl::confirm(self.main, &preview) {
            return;
        }
        // SHFileOperationW 不接受 \\?\ 前缀 → strip; 双 NUL 结尾清单
        let mut list: Vec<u16> = Vec::new();
        for p in &picked {
            let plain = crate::tools::scan::strip_prefix(p);
            list.extend(plain.encode_utf16());
            list.push(0);
        }
        list.push(0); // 整表结尾
        let mut op: ffi::SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
        op.hwnd = self.main;
        op.wFunc = ffi::FO_DELETE;
        op.pFrom = list.as_ptr();
        op.pTo = std::ptr::null();
        op.fFlags = ffi::FOF_ALLOWUNDO | ffi::FOF_NOCONFIRMATION | ffi::FOF_NOERRORUI;
        let hr = unsafe { ffi::SHFileOperationW(&mut op) };
        // 残留核对 (SHFileOperation 无逐文件错误 → 以存在性为准, 如实报告)
        let mut left: Vec<String> = Vec::new();
        for p in &picked {
            let plain = crate::tools::scan::strip_prefix(p);
            let wide_plain: Vec<u16> = plain.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                if ffi::GetFileAttributesW(wide_plain.as_ptr()) != ffi::INVALID_FILE_ATTRIBUTES {
                    left.push((*p).to_string());
                }
            }
        }
        let ok_n = picked.len() - left.len();
        if hr != 0 && left.is_empty() {
            // 返回码非0但全部已删: 仍按成功报 (常见于用户取消部分 — 存在性为准)
        }
        if left.is_empty() {
            crate::tools::log::info(&format!("重复文件删除: {ok_n} 个已移入回收站"));
            ctl::info(self.main, &format!("{ok_n} 个文件已移入回收站 (可恢复)"));
            ctl::set_text(
                &self.lbl_sum,
                &format!("已删除 {ok_n} 个 → 回收站; 保留的文件未动"),
            );
        } else {
            let mut msg = format!(
                "{} 个已移入回收站; {} 个未能删除 (路径过长/占用等):\n",
                ok_n,
                left.len()
            );
            for p in left.iter().take(8) {
                msg.push_str(&format!("  {p}\n"));
            }
            crate::tools::log::error(&format!("重复文件删除残留 {} 个", left.len()));
            ctl::error(self.main, &msg);
        }
    }
}
