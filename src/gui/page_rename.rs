//! 页面24：批量重命名 (v0.3 4.7) — 双列实时预览 + 冲突检测 + 两阶段执行 + 撤销
//!
//! - 添加文件 (可多次) / 添加文件夹 (仅直属文件, 不递归)
//! - 规则修改即刷新预览 (变更通知 → refresh_preview, 与执行共用 build_plan)
//! - 执行: 破坏性三件套 = 预览 + 二次确认 + 撤销日志 (逆序反向重命名)
//! - 撤销日志仅本次会话内存保存 (关闭程序即失效), 页内列表可见

use super::ctl;
use crate::ffi;
use crate::tools::batchrename::{self, PlanItem, Rules, UndoEntry};
use crate::util::{wide, wbuf};

pub struct Page {
    pub ctrls: Vec<isize>,
    main: isize,
    lv: isize,
    lv_log: isize,
    lbl_sum: isize,
    edit_prefix: isize,
    edit_suffix: isize,
    edit_find: isize,
    edit_to: isize,
    edit_seqstart: isize,
    edit_seqwidth: isize,
    chk_seq: isize,
    chk_head: isize,
    combo_case: isize,
    btn_undo: isize,
    files: Vec<String>,
    plan: Vec<PlanItem>,
    undo_stack: Vec<UndoEntry>,
}

fn eq_ci(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "文件", x, y + 6, 44, 18));
        ctrls.push(ctl::button(m, "添加文件…", super::ID_RN_ADD, x + 50, y + 2, 104, 26));
        ctrls.push(ctl::button(m, "添加文件夹…", super::ID_RN_ADDDIR, x + 162, y + 2, 118, 26));
        ctrls.push(ctl::button(m, "移除选中", super::ID_RN_REMOVE, x + 288, y + 2, 104, 26));
        ctrls.push(ctl::button(m, "清空", super::ID_RN_CLEAR, x + 400, y + 2, 76, 26));

        let lv = ctl::listview(m, super::ID_RN_LV, x, y + 36, w, 190);
        ctl::lv_columns(
            lv,
            &[
                ("#", 36, true),
                ("当前文件名", 290, false),
                ("预览新名", 290, false),
                ("状态", w - 36 - 290 - 290, false),
            ],
        );
        ctrls.push(lv);

        ctrls.push(ctl::label(m, "命名规则 (修改即实时预览)", x, y + 234, 320, 18));

        ctrls.push(ctl::label(m, "前缀", x, y + 260, 44, 18));
        let edit_prefix = ctl::edit_line(m, super::ID_RN_PREFIX, x + 50, y + 257, 150, 24, false);
        ctrls.push(edit_prefix);
        ctrls.push(ctl::label(m, "后缀", x + 216, y + 260, 44, 18));
        let edit_suffix = ctl::edit_line(m, super::ID_RN_SUFFIX, x + 266, y + 257, 150, 24, false);
        ctrls.push(edit_suffix);
        ctrls.push(ctl::label(m, "大小写", x + 436, y + 260, 52, 18));
        let combo_case = ctl::combo(m, super::ID_RN_CASE, x + 494, y + 256, 136, 140);
        ctl::combo_add(&combo_case, "原样");
        ctl::combo_add(&combo_case, "小写 (主名)");
        ctl::combo_add(&combo_case, "大写 (主名)");
        ctl::combo_select(&combo_case, 0);
        ctrls.push(combo_case);

        ctrls.push(ctl::label(m, "替换", x, y + 290, 44, 18));
        let edit_find = ctl::edit_line(m, super::ID_RN_FIND, x + 50, y + 287, 150, 24, false);
        ctrls.push(edit_find);
        ctrls.push(ctl::label(m, "→", x + 206, y + 290, 24, 18));
        let edit_to = ctl::edit_line(m, super::ID_RN_TO, x + 236, y + 287, 180, 24, false);
        ctrls.push(edit_to);
        ctrls.push(ctl::label(m, "查找为空 = 不替换; 替换为空 = 删除该串 (仅主名)", x + 430, y + 290, 460, 18));

        let chk_seq = ctl::checkbox(m, "加序号", super::ID_RN_SEQ, x, y + 320, 110, 22);
        ctrls.push(chk_seq);
        ctrls.push(ctl::label(m, "起始", x + 122, y + 322, 40, 18));
        let edit_seqstart = ctl::edit_line(m, super::ID_RN_SEQSTART, x + 168, y + 319, 60, 24, false);
        ctl::set_text(&edit_seqstart, "1");
        ctrls.push(edit_seqstart);
        ctrls.push(ctl::label(m, "位数 (0=不补零)", x + 240, y + 322, 126, 18));
        let edit_seqwidth = ctl::edit_line(m, super::ID_RN_SEQLEN, x + 372, y + 319, 56, 24, false);
        ctl::set_text(&edit_seqwidth, "3");
        ctrls.push(edit_seqwidth);
        let chk_head = ctl::checkbox(m, "序号置于主名前", super::ID_RN_SEQHEAD, x + 442, y + 320, 172, 22);
        ctrls.push(chk_head);

        ctrls.push(ctl::label(
            m,
            "顺序: 替换 (主名) → 大小写 (主名) → 序号 → 前缀/后缀 · 扩展名保留 · 序号按列表顺序",
            x,
            y + 348,
            w,
            18,
        ));

        ctrls.push(ctl::label(m, "撤销日志 (本次会话, 最新在最后)", x, y + 374, 340, 18));
        let lv_log = ctl::listview(m, super::ID_RN_LOG, x, y + 396, w, 166);
        ctl::lv_columns(
            lv_log,
            &[
                ("#", 36, true),
                ("操作", 160, false),
                ("项数", 70, true),
                ("示例 (首项: 源 → 目标)", w - 36 - 160 - 70, false),
            ],
        );
        ctrls.push(lv_log);

        ctrls.push(ctl::label(
            m,
            "执行经同目录临时名两阶段完成 (可处理互换/仅大小写); 失败项自动回滚并逐项报告; 撤销按逆序反向重命名",
            x,
            y + 568,
            w,
            18,
        ));

        let btn_apply = ctl::button(m, "执行重命名…", super::ID_RN_APPLY, x, y + h - 58, 140, 26);
        ctrls.push(btn_apply);
        let btn_undo = ctl::button(m, "撤销上次重命名", super::ID_RN_UNDO, x + 148, y + h - 58, 164, 26);
        ctl::enable(btn_undo, false);
        ctrls.push(btn_undo);
        let lbl_sum = ctl::label(
            m,
            "先添加文件, 再设置规则 — 右侧实时预览 (添加文件夹仅直属文件, 不递归)",
            x + 324,
            y + h - 54,
            w - 324,
            18,
        );
        ctrls.push(lbl_sum);

        Self {
            ctrls,
            main: m,
            lv,
            lv_log,
            lbl_sum,
            edit_prefix,
            edit_suffix,
            edit_find,
            edit_to,
            edit_seqstart,
            edit_seqwidth,
            chk_seq,
            chk_head,
            combo_case,
            btn_undo,
            files: Vec::new(),
            plan: Vec::new(),
            undo_stack: Vec::new(),
        }
    }

    fn read_rules(&self) -> Rules {
        Rules {
            prefix: ctl::get_text(self.edit_prefix),
            suffix: ctl::get_text(self.edit_suffix),
            replace_from: ctl::get_text(self.edit_find),
            replace_to: ctl::get_text(self.edit_to),
            case_mode: batchrename::CaseMode::from_index(
                ctl::combo_selected(&self.combo_case).unwrap_or(0),
            ),
            use_seq: ctl::checked(&self.chk_seq),
            seq_start: ctl::get_text(self.edit_seqstart).trim().parse().unwrap_or(1),
            seq_width: ctl::get_text(self.edit_seqwidth)
                .trim()
                .parse()
                .unwrap_or(3),
            seq_pos: if ctl::checked(&self.chk_head) {
                batchrename::SeqPos::Head
            } else {
                batchrename::SeqPos::Tail
            },
        }
    }

    /// 规则/文件变化 → 重算计划并刷新双列预览
    pub fn refresh_preview(&mut self) {
        let rules = self.read_rules();
        self.plan = batchrename::build_plan(&self.files, &rules, &|p| {
            std::path::Path::new(p).symlink_metadata().is_ok()
        });
        ctl::lv_clear(self.lv);
        let (mut exec_n, mut unchanged_n, mut conflict_n) = (0usize, 0usize, 0usize);
        for (i, it) in self.plan.iter().enumerate() {
            if it.status.is_executable() {
                exec_n += 1;
            } else if it.status == batchrename::PlanStatus::Unchanged {
                unchanged_n += 1;
            } else {
                conflict_n += 1;
            }
            ctl::lv_add_row(
                self.lv,
                &[
                    (i + 1).to_string(),
                    it.old_name.clone(),
                    it.new_name.clone(),
                    batchrename::status_text(&it.status),
                ],
            );
        }
        let sum = if self.files.is_empty() {
            "先添加文件, 再设置规则 — 右侧实时预览 (添加文件夹仅直属文件, 不递归)".to_string()
        } else {
            format!(
                "共 {} 项 · 可执行 {} · 不变 {} · 冲突 {} — 点「执行重命名…」",
                self.plan.len(),
                exec_n,
                unchanged_n,
                conflict_n
            )
        };
        ctl::set_text(&self.lbl_sum, &sum);
    }

    fn sync_log(&mut self) {
        ctl::lv_clear(self.lv_log);
        for (i, e) in self.undo_stack.iter().enumerate() {
            let example = match e.pairs.first() {
                Some((s, d)) => format!(
                    "{} → {}",
                    batchrename::base_name(s),
                    batchrename::base_name(d)
                ),
                None => String::new(),
            };
            ctl::lv_add_row(
                self.lv_log,
                &[
                    (i + 1).to_string(),
                    "批量重命名".to_string(),
                    e.pairs.len().to_string(),
                    example,
                ],
            );
        }
        let can_undo = !self.undo_stack.is_empty();
        ctl::enable(self.btn_undo, can_undo);
    }

    fn push_file(&mut self, p: String) {
        if !p.trim().is_empty() && !self.files.iter().any(|f| eq_ci(f, &p)) {
            self.files.push(p);
        }
    }

    pub fn add_files(&mut self) {
        let Some(p) = ctl::file_dialog(
            self.main,
            "选择要重命名的文件 (可多次添加)",
            &[("所有文件", "*.*")],
            None,
            false,
        ) else {
            return;
        };
        self.push_file(p);
        self.refresh_preview();
    }

    pub fn add_dir(&mut self) {
        // 复用 dup 页同款目录选择器
        let title = wide("选择文件夹 (仅添加直属文件, 不递归)");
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
        let dir = unsafe {
            let pidl = ffi::SHBrowseForFolderW(&bi);
            if pidl.is_null() {
                return;
            }
            let mut buf = vec![0u16; 512];
            let ok = ffi::SHGetPathFromIDListW(pidl, buf.as_mut_ptr()) != 0;
            ffi::CoTaskMemFree(pidl);
            if ok {
                wbuf(&buf)
            } else {
                String::new()
            }
        };
        if dir.is_empty() {
            return;
        }
        let rd = match std::fs::read_dir(&dir) {
            Ok(r) => r,
            Err(e) => {
                ctl::error(self.main, &format!("无法读取文件夹 {dir}: {e}"));
                return;
            }
        };
        let mut found: Vec<(String, String)> = Vec::new();
        for ent in rd.flatten() {
            let is_file = ent
                .file_type()
                .map(|t| t.is_file() || t.is_symlink())
                .unwrap_or(false);
            if is_file {
                found.push((
                    ent.file_name().to_string_lossy().into_owned(),
                    ent.path().to_string_lossy().into_owned(),
                ));
            }
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));
        let truncated = found.len() > 10_000;
        for (_, p) in found.into_iter().take(10_000) {
            self.push_file(p);
        }
        self.refresh_preview();
        if truncated {
            ctl::info(self.main, "文件夹文件超过 10000 项, 仅添加前 10000 项 (按名称排序)");
        }
    }

    pub fn remove_selected(&mut self) {
        let Some(row) = ctl::lv_selected(self.lv) else {
            ctl::info(self.main, "先选中一行文件");
            return;
        };
        let idx = row as usize;
        if idx < self.files.len() {
            self.files.remove(idx);
        }
        self.refresh_preview();
    }

    pub fn clear_files(&mut self) {
        self.files.clear();
        self.refresh_preview();
    }

    /// 执行重命名 (预览 + 二次确认 + 撤销日志)
    pub fn apply(&mut self) {
        if self.plan.is_empty() {
            ctl::info(self.main, "列表为空, 先添加文件");
            return;
        }
        let exec_items: Vec<PlanItem> = self
            .plan
            .iter()
            .filter(|it| it.status.is_executable())
            .cloned()
            .collect();
        if exec_items.is_empty() {
            ctl::error(self.main, "没有可执行的项 (全部为冲突或不变), 请先调整规则");
            return;
        }
        let skipped = self.plan.len() - exec_items.len();
        let mut listing: Vec<String> = exec_items
            .iter()
            .take(5)
            .map(|it| format!("{} → {}", it.old_name, it.new_name))
            .collect();
        if exec_items.len() > 5 {
            listing.push(format!("… 等共 {} 项", exec_items.len()));
        }
        let mut prompt = format!(
            "将重命名 {} 个文件:\n{}\n\n",
            exec_items.len(),
            listing.join("\n")
        );
        if skipped > 0 {
            prompt.push_str(&format!("另有 {skipped} 项冲突/不变, 将跳过。\n\n"));
        }
        prompt.push_str("执行后可用「撤销上次重命名」按逆序恢复。继续?");
        if !ctl::confirm(self.main, &prompt) {
            return;
        }

        let (done, failures) = batchrename::execute(&exec_items);
        for (s, d) in &done {
            for f in self.files.iter_mut() {
                if eq_ci(f, s) {
                    *f = d.clone();
                }
            }
        }
        if !done.is_empty() {
            self.undo_stack.push(UndoEntry { pairs: done.clone() });
            crate::tools::log::info(&format!("批量重命名 {} 项", done.len()));
        }
        self.refresh_preview();
        self.sync_log();
        if failures.is_empty() {
            ctl::info(self.main, &format!("已重命名 {} 个文件 (可撤销)", done.len()));
        } else {
            let list: Vec<String> = failures
                .iter()
                .map(|(s, e)| format!("{}: {}", batchrename::base_name(s), e))
                .collect();
            ctl::error(
                self.main,
                &format!(
                    "已重命名 {} 项, {} 项失败 (失败项已回滚到原名):\n{}",
                    done.len(),
                    failures.len(),
                    list.join("\n")
                ),
            );
        }
    }

    /// 撤销最近一次批次 (逆序反向重命名; 部分失败时保留失败对可再撤销)
    pub fn undo_last(&mut self) {
        let Some(entry) = self.undo_stack.pop() else {
            ctl::info(self.main, "没有可撤销的重命名记录 (仅限本次会话)");
            return;
        };
        if entry.pairs.is_empty() {
            self.sync_log();
            return;
        }
        let example = match entry.pairs.first() {
            Some((s, d)) => format!("{} → {}", batchrename::base_name(s), batchrename::base_name(d)),
            None => String::new(),
        };
        if !ctl::confirm(
            self.main,
            &format!(
                "将撤销最近一次批量重命名 ({} 项)?\n示例: {}\n\n按逆序反向改回原名。",
                entry.pairs.len(),
                example
            ),
        ) {
            self.undo_stack.push(entry);
            self.sync_log();
            return;
        }
        let (restored, failures) = batchrename::undo(&entry);
        for (cur, orig) in &restored {
            for f in self.files.iter_mut() {
                if eq_ci(f, cur) {
                    *f = orig.clone();
                }
            }
        }
        if !failures.is_empty() {
            // 未恢复成功的对重新入栈 (仍按原逆序对再试)
            let mut remain: Vec<(String, String)> = Vec::new();
            for (cur, _) in &failures {
                if let Some(pair) = entry.pairs.iter().find(|(_, d)| eq_ci(d, cur)) {
                    remain.push(pair.clone());
                }
            }
            if !remain.is_empty() {
                self.undo_stack.push(UndoEntry { pairs: remain });
            }
        }
        self.refresh_preview();
        self.sync_log();
        if failures.is_empty() {
            ctl::info(
                self.main,
                &format!("已撤销 {} 项, 文件名恢复原状", restored.len()),
            );
        } else {
            let list: Vec<String> = failures
                .iter()
                .map(|(s, e)| format!("{}: {}", batchrename::base_name(s), e))
                .collect();
            ctl::error(
                self.main,
                &format!(
                    "已恢复 {} 项, {} 项失败 (已保留在撤销日志可再试):\n{}",
                    restored.len(),
                    failures.len(),
                    list.join("\n")
                ),
            );
        }
    }
}
