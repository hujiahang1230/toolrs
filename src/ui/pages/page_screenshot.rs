//! 截图页：全屏/活动窗/框选/指定显示器，PNG/BMP 另存与复制。

use crate::app_state::{AppState, ShotKind};
use crate::tools::shot;
use crate::ui::components::{card::card, empty_state::empty_state, page_scaffold::page_scaffold};
use crate::ui::theme::Palette;
use eframe::egui::{self, ColorImage, ComboBox, TextEdit, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    // 上传待显示的捕获（BGRA→RGBA）
    if state.shot_texture_dirty {
        state.shot_texture_dirty = false;
        if let Some(s) = &state.shot {
            let (w, h) = (s.w.max(0) as usize, s.h.max(0) as usize);
            if w > 0 && h > 0 && s.bgra.len() >= w * h * 4 {
                let mut rgba: Vec<u8> = Vec::with_capacity(w * h * 4);
                for px in s.bgra[..w * h * 4].chunks_exact(4) {
                    rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
                }
                let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                state.shot_texture = Some(ui.ctx().load_texture(
                    format!("shot-{}x{}", s.w, s.h),
                    img,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
    }

    let monitors = shot::monitors();
    page_scaffold(
        ui,
        "截图",
        "全屏 / 活动窗口 / 鼠标框选 / 指定显示器；框选为原生覆盖层（ Esc 取消）。",
        |ui| {
            card(ui, palette, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut state.shot_cursor, "含鼠标指针");
                    ui.label("延迟（秒）：");
                    ui.add(TextEdit::singleline(&mut state.shot_delay).desired_width(60.0));
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let running = state.task_running(state.shot_task);
                    if ui
                        .add_enabled(!running, egui::Button::new("截全屏"))
                        .clicked()
                    {
                        state.start_shot(ShotKind::Full);
                    }
                    if ui
                        .add_enabled(!running, egui::Button::new("活动窗口"))
                        .clicked()
                    {
                        state.start_shot(ShotKind::Active);
                    }
                    if ui
                        .add_enabled(!running, egui::Button::new("框选区域…"))
                        .clicked()
                    {
                        state.start_shot(ShotKind::Region);
                    }
                    if running && ui.button("取消").clicked() {
                        state.cancel_task(state.shot_task);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("显示器：");
                    let label = monitor_label(&monitors, state.shot_mon_idx);
                    ComboBox::from_id_salt("shot_monitor")
                        .selected_text(label)
                        .width(260.0)
                        .show_ui(ui, |ui| {
                            for (i, m) in monitors.iter().enumerate() {
                                ui.selectable_value(
                                    &mut state.shot_mon_idx,
                                    i,
                                    monitor_label_of(m),
                                );
                            }
                        });
                    if ui
                        .add_enabled(!monitors.is_empty(), egui::Button::new("截该显示器"))
                        .clicked()
                    {
                        if let Some(m) = monitors.get(state.shot_mon_idx) {
                            state.start_shot(ShotKind::Monitor(
                                m.rect.left,
                                m.rect.top,
                                m.rect.right - m.rect.left,
                                m.rect.bottom - m.rect.top,
                            ));
                        }
                    }
                });
                ui.label(&state.shot_info);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button("另存 PNG…").clicked() {
                        save_shot(state, true);
                    }
                    if ui.button("另存 BMP…").clicked() {
                        save_shot(state, false);
                    }
                    if ui.button("复制到剪贴板").clicked() {
                        copy_shot(state);
                    }
                });
            });
            ui.add_space(8.0);
            card(ui, palette, |ui| {
                if let Some(tex) = state.shot_texture.as_ref() {
                    let avail_w = ui.available_width().max(200.0);
                    let tsize = tex.size();
                    let img = egui::Image::new(egui::load::SizedTexture::new(
                        tex.id(),
                        egui::Vec2::new(tsize[0] as f32, tsize[1] as f32),
                    ));
                    ui.add(img.max_width(avail_w));
                } else {
                    empty_state(ui, "▦", "尚未截图 — 选择上方方式开始捕获（框选时先最小化本窗口遮挡？覆盖层为全屏半透明，请直接拖动鼠标）。");
                }
            });
        },
    );
}

fn monitor_label_of(m: &shot::Monitor) -> String {
    format!(
        "{} {}×{} {}{} ({},{})",
        m.device,
        m.rect.right - m.rect.left,
        m.rect.bottom - m.rect.top,
        if m.primary { "主显示器" } else { "" },
        "",
        m.rect.left,
        m.rect.top
    )
}

fn monitor_label(monitors: &[shot::Monitor], idx: usize) -> String {
    monitors
        .get(idx)
        .map(monitor_label_of)
        .unwrap_or_else(|| "无显示器".into())
}

fn save_shot(state: &mut AppState, png: bool) {
    let Some(s) = state.shot.clone() else {
        state.notify_info("请先截图");
        return;
    };
    let (title, filter, def, bytes): (&str, &[(&str, &str)], &str, Vec<u8>) = if png {
        (
            "保存截图为 PNG",
            &[("PNG 图片", "*.png")],
            "screenshot.png",
            shot::shot_to_png(&s),
        )
    } else {
        (
            "保存截图为 BMP",
            &[("BMP 图片", "*.bmp")],
            "screenshot.bmp",
            shot::shot_to_bmp(&s),
        )
    };
    let Some(path) = crate::platform::windows::dialogs::pick_save_file(title, filter, Some(def))
    else {
        return;
    };
    match std::fs::write(&path, &bytes) {
        Ok(()) => state.notify_success(format!("已保存：{path}")),
        Err(e) => state.notify_error(format!("保存失败：{e}")),
    }
}

fn copy_shot(state: &mut AppState) {
    let Some(s) = state.shot.clone() else {
        state.notify_info("请先截图");
        return;
    };
    match shot::copy_to_clipboard(&s) {
        Ok(()) => state.notify_success("已复制截图到剪贴板（CF_DIB）"),
        Err(e) => state.notify_error(e),
    }
}
