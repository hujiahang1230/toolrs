//! 页面20：文件夹占用分析 (v0.3 4.2) — TreeView 逐层展开 + GDI 自绘占比条

use super::ctl;
use super::task::{Outcome, Runner};
use crate::ffi;
use crate::tools::du::{self, Analysis};
use crate::util::{human_size, wide, wbuf};

pub struct Page {
    pub ctrls: Vec<isize>,
    edit_dir: isize,
    btn_run: isize,
    tree: isize,
    lbl_sum: isize,
    main: isize,
    /// 当前结果 (导出用)
    analysis: Option<Analysis>,
    /// HTREEITEM(lParam) → 占比 (自绘条)
    rows: Vec<f64>,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        ctrls.push(ctl::label(m, "目录", x, y + 6, 34, 18));
        let edit_dir = ctl::edit_line(m, super::ID_DU_DIR, x + 36, y + 3, w - 460, 24, false);
        ctl::set_text(&edit_dir, r"C:\");
        ctrls.push(edit_dir);
        let btn_browse = ctl::button(m, "浏览…", super::ID_DU_BROWSE, x + w - 418, y + 2, 84, 26);
        ctrls.push(btn_browse);
        let btn_run = ctl::button(m, "开始分析", super::ID_DU_RUN, x + w - 100, y + 2, 100, 26);
        ctrls.push(btn_run);

        // TreeView (行高较矮, 占比条自绘在标签右侧)
        let tree = ctl::create(
            m,
            "SysTreeView32",
            "",
            ffi::WS_CHILD
                | ffi::WS_VISIBLE
                | ffi::WS_TABSTOP
                | ffi::TVS_HASBUTTONS
                | ffi::TVS_HASLINES
                | ffi::TVS_LINESATROOT
                | ffi::TVS_SHOWSELALWAYS
                | ffi::TVS_FULLROWSELECT,
            ffi::WS_EX_CLIENTEDGE,
            super::ID_DU_TREE,
            x,
            y + 34,
            w,
            h - 66,
        );
        ctrls.push(tree);

        let btn_export = ctl::button(m, "导出结果…", super::ID_DU_EXPORT, x + w - 116, y + h - 28, 116, 24);
        ctrls.push(btn_export);
        let lbl_sum = ctl::label(m, "选择目录后点“开始分析” — 口径: 逻辑大小 (目录项), 云端/无法读取单独计数", x, y + h - 24, w - 124, 18);
        ctrls.push(lbl_sum);

        Self {
            ctrls,
            edit_dir,
            btn_run,
            tree,
            lbl_sum,
            main: m,
            analysis: None,
            rows: Vec::new(),
        }
    }

    pub fn browse(&self) {
        let title = wide("选择要分析的目录");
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

    /// 开始分析 (4.2: 工作线程 + 可取消 + 进度)
    pub fn run(&mut self, tasks: &Runner) {
        let dir = ctl::get_text(&self.edit_dir);
        let dir = dir.trim().to_string();
        if dir.is_empty() {
            ctl::info(self.main, "请先选择目录");
            return;
        }
        let btn = self.btn_run;
        self.clear_tree();
        self.rows.clear();
        self.analysis = None;
        tasks.start(btn, "正在分析目录占用…", move |cancel, tx| {
            let r = du::analyze(&dir, &cancel, &mut |s| tx.report(s));
            tx.finish(Outcome::Du(r));
        });
    }

    /// 分析完成 (UI 线程, 当前代) → 摘要文案给侧栏
    pub fn on_du(&mut self, res: Result<Analysis, String>) -> Option<String> {
        match res {
            Ok(a) => {
                let sum = du::summary_line(&a);
                self.fill_tree(&a);
                self.analysis = Some(a);
                ctl::set_text(&self.lbl_sum, &format!("完成 — {sum}"));
                None // 摘要留在页内标签 (侧栏留给进度类信息)
            }
            Err(e) => {
                ctl::error(self.main, &e);
                None
            }
        }
    }

    fn clear_tree(&self) {
        unsafe {
            ffi::SendMessageW(self.tree, ffi::TVM_DELETEITEM, ffi::TVI_ROOT as usize, 0);
        }
        // lParam 索引表清空在 fill 前由调用方处理
    }

    fn fill_tree(&mut self, a: &Analysis) {
        self.clear_tree();
        self.rows.clear();
        let root_total = a.root_total().max(1);
        let root_item = self.insert_node(ffi::TVI_ROOT, &a.root, root_total);
        // 展开根 (显示第一层)
        unsafe {
            ffi::SendMessageW(self.tree, ffi::TVM_EXPAND, ffi::TVE_EXPAND, root_item as isize);
        }
        // 根下第一层展开 (直接子节点)
        let mut child = unsafe {
            ffi::SendMessageW(self.tree, ffi::TVM_GETNEXTITEM, ffi::TVGN_CHILD as usize, root_item as isize)
        };
        while child != 0 {
            unsafe {
                ffi::SendMessageW(self.tree, ffi::TVM_EXPAND, ffi::TVE_EXPAND, child as isize);
            }
            child = unsafe {
                ffi::SendMessageW(
                    self.tree,
                    ffi::TVM_GETNEXTITEM,
                    0x1, // TVGN_NEXT
                    child as isize,
                )
            };
        }
    }

    fn insert_node(&mut self, parent: isize, node: &du::Node, root_total: u64) -> isize {
        let agg = &node.agg;
        let pct = agg.total as f64 * 100.0 / root_total as f64;
        let idx = self.rows.len();
        self.rows.push(pct);
        let has_children = !node.children.is_empty();
        let text = format!(
            "{}  {}  ({pct:.1}%){}",
            agg.name,
            human_size(agg.total),
            if agg.unreadable { "  [无法读取]" } else { "" }
        );
        let mut tw = wide(&text);
        let mut ins: ffi::TVINSERTSTRUCTW = unsafe { std::mem::zeroed() };
        ins.hParent = parent;
        ins.hInsertAfter = ffi::TVI_LAST;
        ins.item.mask = ffi::TVIF_TEXT | if has_children { ffi::TVIF_CHILDREN } else { 0 };
        ins.item.pszText = tw.as_mut_ptr();
        ins.item.cchTextMax = tw.len() as i32;
        ins.item.cChildren = if has_children { 1 } else { 0 };
        ins.item.lParam = idx as isize;
        let hitem = unsafe {
            ffi::SendMessageW(
                self.tree,
                ffi::TVM_INSERTITEMW,
                0,
                &ins as *const ffi::TVINSERTSTRUCTW as isize,
            )
        };
        if hitem == 0 {
            return 0;
        }
        for c in &node.children {
            self.insert_node(hitem, c, root_total);
        }
        hitem
    }

    /// 导出: 展平树 → TSV/CSV (UTF-8 BOM)
    pub fn export(&self) {
        let Some(a) = self.analysis.as_ref() else {
            ctl::info(self.main, "还没有分析结果");
            return;
        };
        let Some(path) = ctl::file_dialog(
            self.main,
            "导出占用分析",
            &[("CSV 文件", "*.csv"), ("TSV 文本", "*.tsv")],
            Some("du-export.csv"),
            true,
        ) else {
            return;
        };
        let mut flat = Vec::new();
        du::flatten(&a.root, 0, &mut flat);
        let root_total = a.root_total().max(1);
        let headers: Vec<String> = ["深度", "路径", "自有(逻辑)", "累计", "占比%", "文件数", "云端数", "云端字节", "不可读"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let rows: Vec<Vec<String>> = flat
            .iter()
            .map(|(d, g)| {
                vec![
                    d.to_string(),
                    g.path.clone(),
                    human_size(g.own),
                    human_size(g.total),
                    format!("{:.2}", g.total as f64 * 100.0 / root_total as f64),
                    g.files.to_string(),
                    g.cloud.to_string(),
                    g.cloud_bytes.to_string(),
                    if g.unreadable { "是" } else { "" }.to_string(),
                ]
            })
            .collect();
        let is_csv = path.to_lowercase().ends_with(".csv");
        let body = if is_csv {
            ctl::csv(&headers, &rows)
        } else {
            ctl::tsv(&headers, &rows)
        };
        let mut bytes = if is_csv {
            vec![0xEF, 0xBB, 0xBF]
        } else {
            Vec::new()
        };
        bytes.extend_from_slice(body.as_bytes());
        match std::fs::write(&path, &bytes) {
            Ok(()) => {
                crate::tools::log::info("导出占用分析完成");
                ctl::info(self.main, &format!("已导出 {} 行", rows.len()));
            }
            Err(e) => ctl::error(self.main, &format!("写入失败: {e}")),
        }
    }

    /// TVN_CUSTOMDRAW: 占比条 (GDI 自绘) — 返回自绘阶段应答
    pub fn custom_draw(&self, lparam: isize) -> isize {
        let cd = unsafe { &*(lparam as *const ffi::NMTVCUSTOMDRAW) };
        match cd.nmcd.dwDrawStage {
            ffi::CDDS_PREPAINT => ffi::CDRF_NOTIFYITEMDRAW | ffi::CDRF_NOTIFYPOSTPAINT,
            ffi::CDDS_ITEMPREPAINT => ffi::CDRF_NOTIFYPOSTPAINT,
            ffi::CDDS_ITEMPOSTPAINT => {
                self.draw_bar(&cd.nmcd);
                ffi::CDRF_DODEFAULT
            }
            _ => ffi::CDRF_DODEFAULT,
        }
    }

    fn draw_bar(&self, nmcd: &ffi::NMCUSTOMDRAW) {
        let tree = self.tree;
        let hdc = nmcd.hdc;
        if hdc == 0 {
            return;
        }
        // 读取该节点 lParam → 占比
        let mut item: ffi::TVITEMW = unsafe { std::mem::zeroed() };
        item.mask = ffi::TVIF_PARAM;
        item.hItem = nmcd.dwItemSpec as isize;
        unsafe {
            ffi::SendMessageW(tree, ffi::TVM_GETITEMW, 0, &item as *const _ as isize);
        }
        let pct = self
            .rows
            .get(item.lParam as usize)
            .copied()
            .unwrap_or(0.0)
            .clamp(0.0, 100.0);

        let mut client: ffi::RECT = unsafe { std::mem::zeroed() };
        unsafe { ffi::GetClientRect(tree, &mut client) };
        let x0 = nmcd.rc.right + 12;
        let x1 = client.right - 56;
        if x1 <= x0 + 8 {
            return;
        }
        let track = ffi::RECT {
            left: x0,
            top: nmcd.rc.top + 3,
            right: x1,
            bottom: nmcd.rc.bottom - 3,
        };
        // 轨道 (浅灰) — 创建即删, 无句柄增长
        unsafe {
            let bg = ffi::CreateSolidBrush(0x00F0F0F0);
            ffi::FillRect(hdc, &track, bg);
            ffi::DeleteObject(bg as ffi::HANDLE);
            let bar_w = ((x1 - x0) as f64 * pct / 100.0) as i32;
            if bar_w > 0 {
                let fill = ffi::RECT {
                    left: x0,
                    top: track.top,
                    right: x0 + bar_w.max(1),
                    bottom: track.bottom,
                };
                let fg = ffi::CreateSolidBrush(0x00FFA84C); // RGB(76,168,255) BGR=0x00FFA84C
                ffi::FillRect(hdc, &fill, fg);
                ffi::DeleteObject(fg as ffi::HANDLE);
            }
            // 百分比文字
            let t = wide(&format!("{pct:.1}%"));
            ffi::SetBkMode(hdc, 1); // TRANSPARENT
            ffi::TextOutW(
                hdc,
                x1 + 6,
                nmcd.rc.top + 1,
                t.as_ptr(),
                (t.len().saturating_sub(1)) as i32,
            );
        }
    }
}
