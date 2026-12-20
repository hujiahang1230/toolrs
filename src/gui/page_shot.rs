//! 页面5：截图 (shot — 全屏 / 活动窗口 / 框选 + 预览 + 保存/复制)

use super::ctl;
use crate::ffi;
use crate::tools::shot::{self, Shot};
use crate::util::human_size;

const PREVIEW_PAD: i32 = 36; // 预览下方留白 (保存/复制行)

pub struct Page {
    pub ctrls: Vec<isize>,
    combo_mon: isize,
    edit_delay: isize,
    chk_cursor: isize,
    preview: isize,
    lbl_info: isize,
    main: isize,
    shot: Option<Shot>,
    preview_bmp: isize,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let mut ctrls = Vec::new();

        // 顶部操作行
        let b1 = ctl::button(m, "全屏截图", super::ID_SHOT_FULL, x, y, 82, 26);
        let b2 = ctl::button(m, "活动窗口", super::ID_SHOT_ACTIVE, x + 88, y, 88, 26);
        let b3 = ctl::button(m, "框选区域", super::ID_SHOT_REGION, x + 182, y, 82, 26);
        ctrls.push(b1);
        ctrls.push(b2);
        ctrls.push(b3);

        ctrls.push(ctl::label(m, "显示器:", x + 274, y + 5, 54, 18));
        let combo_mon = ctl::combo(m, super::ID_SHOT_MONCOMBO, x + 332, y, 210, 220);
        for (i, mon) in shot::monitors().iter().enumerate() {
            let tag = if mon.primary { "主显示器" } else { "显示器" };
            ctl::combo_add(
                combo_mon,
                &format!(
                    "{tag} {} — {}×{} @ {},{}  {}",
                    i + 1,
                    mon.rect.right - mon.rect.left,
                    mon.rect.bottom - mon.rect.top,
                    mon.rect.left,
                    mon.rect.top,
                    mon.device
                ),
            );
        }
        if shot::monitors().len() == 1 {
            ctl::combo_add(combo_mon, "主显示器 1 (仅一个显示器)");
        }
        ctrls.push(combo_mon);
        let btn_mon = ctl::button(m, "截取选中", super::ID_SHOT_MON, x + 548, y, 84, 26);
        ctrls.push(btn_mon);

        ctrls.push(ctl::label(m, "延迟(秒):", x + 644, y + 5, 66, 18));
        let edit_delay = ctl::edit_line(m, super::ID_SHOT_DELAY, x + 712, y + 2, 44, 22, false);
        ctl::set_text(&edit_delay, "0");
        ctrls.push(edit_delay);
        let chk_cursor = ctl::checkbox(
            m,
            "包含鼠标指针",
            super::ID_SHOT_CURSOR,
            x + 766,
            y + 3,
            138,
            22,
        );
        ctl::set_checked(&chk_cursor, true);
        ctrls.push(chk_cursor);

        // 预览
        let pv_h = h - 32 - PREVIEW_PAD;
        let preview = ctl::create(
            m,
            "STATIC",
            "",
            ffi::SS_BITMAP | ffi::WS_BORDER,
            0,
            super::ID_SHOT_PREVIEW,
            x,
            y + 32,
            w,
            pv_h,
        );
        ctrls.push(preview);

        // 底部行
        let by = y + h - 30;
        let btn_save = ctl::button(m, "保存到文件…", super::ID_SHOT_SAVE, x, by, 110, 28);
        let btn_clip = ctl::button(m, "复制到剪贴板", super::ID_SHOT_CLIP, x + 116, by, 120, 28);
        ctrls.push(btn_save);
        ctrls.push(btn_clip);
        let lbl_info = ctl::label(m, "尚未截图 — 点击上方按钮开始", x + 248, by + 5, w - 248, 20);
        ctrls.push(lbl_info);

        Self {
            ctrls,
            combo_mon,
            edit_delay,
            chk_cursor,
            preview,
            lbl_info,
            main: m,
            shot: None,
            preview_bmp: 0,
        }
    }

    fn opts(&self) -> (u64, bool) {
        let delay: u64 = ctl::get_text(&self.edit_delay)
            .trim()
            .parse()
            .unwrap_or(0);
        let cursor = ctl::checked(&self.chk_cursor);
        (delay, cursor)
    }

    pub fn capture_full(&mut self) {
        let (delay, cursor) = self.opts();
        self.capture(delay, cursor, shot::capture_full);
    }

    pub fn capture_active(&mut self) {
        let (delay, cursor) = self.opts();
        self.capture(delay, cursor, shot::capture_active);
    }

    pub fn capture_region(&mut self) {
        let (delay, cursor) = self.opts();
        self.capture(delay, cursor, shot::capture_region_interactive);
    }

    pub fn capture_mon(&mut self) {
        let (delay, cursor) = self.opts();
        let idx = match ctl::combo_selected(&self.combo_mon) {
            Some(i) => i,
            None => {
                ctl::info(self.main, "请先在下拉框中选择一个显示器");
                return;
            }
        };
        let mons = shot::monitors();
        if idx >= mons.len() {
            ctl::error(self.main, "显示器列表已变化，请刷新后重试");
            return;
        }
        let mon = &mons[idx];
        let (rx, ry, rw, rh) = (
            mon.rect.left,
            mon.rect.top,
            mon.rect.right - mon.rect.left,
            mon.rect.bottom - mon.rect.top,
        );
        self.capture(delay, cursor, move |c| shot::capture_rect(rx, ry, rw, rh, c));
    }

    fn capture(&mut self, delay: u64, cursor: bool, f: impl FnOnce(bool) -> Result<Shot, String>) {
        if delay > 0 {
            ctl::set_text(&self.lbl_info, &format!("{delay} 秒后开始截图…"));
        }
        let result = if delay > 0 {
            std::thread::sleep(std::time::Duration::from_secs(delay));
            f(cursor)
        } else {
            f(cursor)
        };
        match result {
            Ok(s) => {
                let (w, h) = (s.w, s.h);
                let title = s.title.clone();
                self.shot = Some(s);
                self.update_preview();
                let mut info = format!("已捕获 {w}×{h} ({})", human_size((w * h * 4) as u64));
                if let Some(t) = title {
                    if !t.is_empty() {
                        info.push_str(&format!(" — {t}"));
                    }
                }
                ctl::set_text(&self.lbl_info, &info);
            }
            Err(e) => {
                ctl::set_text(&self.lbl_info, "截图失败");
                ctl::error(self.main, &e);
            }
        }
    }

    fn update_preview(&mut self) {
        let Some(shot) = self.shot.as_ref() else {
            return;
        };
        let pw = super::CW;
        let pv_h = super::CH - 32 - PREVIEW_PAD;
        let ph = pv_h;

        let bmp = make_preview_bmp(pw, ph, shot);
        if bmp == 0 {
            return;
        }
        let prev = unsafe {
            ffi::SendMessageW(
                self.preview,
                ffi::STM_SETIMAGE,
                ffi::IMAGE_BITMAP,
                bmp as isize,
            )
        };
        if prev != 0 {
            unsafe { ffi::DeleteObject(prev as ffi::HANDLE) };
        }
        self.preview_bmp = bmp;
    }

    pub fn save(&self) {
        let Some(shot) = self.shot.as_ref() else {
            ctl::info(self.main, "还没有可保存的截图");
            return;
        };
        let default = shot::default_filename(false);
        let Some(path) = ctl::file_dialog(
            self.main,
            "保存截图",
            &[
                ("PNG 图片", "*.png"),
                ("位图 BMP", "*.bmp"),
                ("所有文件", "*.*"),
            ],
            Some(&default),
            true,
        ) else {
            return;
        };
        let lower = path.to_lowercase();
        let (data, path) = if lower.ends_with(".bmp") {
            (shot::shot_to_bmp(shot), path)
        } else if lower.ends_with(".png") {
            (shot::shot_to_png(shot), path)
        } else if lower.ends_with('.') {
            (shot::shot_to_png(shot), format!("{path}png"))
        } else if path.rsplit('\\').next().map_or(false, |n| !n.contains('.')) {
            (shot::shot_to_png(shot), format!("{path}.png"))
        } else {
            (shot::shot_to_png(shot), path)
        };
        match std::fs::write(&path, &data) {
            Ok(()) => ctl::info(
                self.main,
                &format!("已保存:\n{path}\n\n大小: {}", human_size(data.len() as u64)),
            ),
            Err(e) => ctl::error(self.main, &format!("保存失败: {e}")),
        }
    }

    pub fn copy(&self) {
        let Some(shot) = self.shot.as_ref() else {
            ctl::info(self.main, "还没有可复制的截图");
            return;
        };
        match shot::copy_to_clipboard(shot) {
            Ok(()) => ctl::info(self.main, "截图已复制到剪贴板，可在画图/微信等应用中粘贴"),
            Err(e) => ctl::error(self.main, &format!("复制失败: {e}")),
        }
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        if self.preview_bmp != 0 {
            unsafe { ffi::DeleteObject(self.preview_bmp as ffi::HANDLE) };
        }
    }
}

/// 创建等比缩放居中的预览位图 (DIB Section + 最近邻缩放)
fn make_preview_bmp(pw: i32, ph: i32, shot: &Shot) -> isize {
    if shot.w <= 0 || shot.h <= 0 || pw <= 0 || ph <= 0 {
        return 0;
    }
    let info = shot::dib_info(pw, ph);
    let mut bits: *mut std::os::raw::c_void = std::ptr::null_mut();
    let dib = unsafe {
        ffi::CreateDIBSection(
            0,
            &info as *const ffi::BITMAPINFO,
            0, // DIB_RGB_COLORS
            &mut bits,
            0,
            0,
        )
    };
    if dib == 0 || bits.is_null() {
        return 0;
    }
    unsafe {
        let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (pw * ph * 4) as usize);
        // 背景 RGB(32,32,32)
        for px in dst.chunks_exact_mut(4) {
            px[0] = 0x20;
            px[1] = 0x20;
            px[2] = 0x20;
            px[3] = 0;
        }
        // 等比缩放并居中
        let sw = shot.w as f32;
        let sh = shot.h as f32;
        let scale = (pw as f32 / sw).min(ph as f32 / sh);
        if scale > 0.0 {
            let dw = ((sw * scale) as i32).max(1).min(pw);
            let dh = ((sh * scale) as i32).max(1).min(ph);
            let dx0 = (pw - dw) / 2;
            let dy0 = (ph - dh) / 2;
            for yy in 0..dh {
                let sy = (((yy as f32 + 0.5) / scale) as usize).min(shot.h as usize - 1);
                let src_row = &shot.bgra[sy * shot.w as usize * 4..(sy + 1) * shot.w as usize * 4];
                for xx in 0..dw {
                    let sx = (((xx as f32 + 0.5) / scale) as usize).min(shot.w as usize - 1);
                    let di = ((dy0 + yy) * pw + (dx0 + xx)) as usize * 4;
                    let si = sx * 4;
                    dst[di..di + 4].copy_from_slice(&src_row[si..si + 4]);
                }
            }
        }
    }
    dib as isize
}
