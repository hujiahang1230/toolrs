//! 截图页：捕获、缩放预览、裁剪、基础标注、导出与会话历史。

use crate::app_state::{AppState, ShotKind};
use crate::tools::{filemgr, shot, shot_edit};
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{card::card, empty_state::empty_state, page_scaffold::page_scaffold};
use crate::ui::theme::Palette;
use eframe::egui::{
    self, Align2, Color32, ColorImage, ComboBox, FontId, Pos2, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, TextEdit, Ui, Vec2,
};
use shot_edit::{EditRect, Point, ShotAnnotation, ShotTool, ShotTransform};
use std::path::{Path, PathBuf};

const PREVIEW_MAX_HEIGHT: f32 = 520.0;

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    refresh_texture(ui, state);
    handle_shortcuts(ui, state);
    let monitors = shot::monitors();
    page_scaffold(
        ui,
        "截图",
        "全屏 / 活动窗口 / 框选 / 指定显示器；捕获后可缩放、裁剪、添加标注并快速保存。",
        |ui| {
            show_capture_card(ui, state, &monitors, palette);
            if state.shot.is_some() {
                ui.add_space(8.0);
                show_editor_toolbar(ui, state, palette);
                ui.add_space(8.0);
                show_preview(ui, state, palette);
                ui.add_space(8.0);
                show_export_card(ui, state, palette);
                ui.add_space(8.0);
                show_history(ui, state, palette);
            } else {
                ui.add_space(8.0);
                card(ui, palette, |ui| {
                    empty_state(
                        ui,
                        "▦",
                        "尚未截图 — 选择上方捕获方式。框选时会显示全屏覆盖层，直接拖动鼠标即可，Esc 或右键取消。",
                    );
                });
            }
        },
    );
}

fn handle_shortcuts(ui: &Ui, state: &mut AppState) {
    // 与全局快捷键一致：只有文本输入框聚焦时才屏蔽编辑快捷键。
    if state.shot.is_none() || ui.ctx().text_edit_focused() {
        return;
    }
    let (save, copy, undo, tool, rotate_cw, rotate_ccw, flip_h, flip_v, clear) = ui.input(|i| {
        let plain = !i.modifiers.ctrl && !i.modifiers.alt && !i.modifiers.shift;
        let shifted = !i.modifiers.ctrl && !i.modifiers.alt && i.modifiers.shift;
        let tool = if plain && i.key_pressed(egui::Key::Num1) {
            Some(ShotTool::Select)
        } else if plain && i.key_pressed(egui::Key::Num2) {
            Some(ShotTool::Crop)
        } else if plain && i.key_pressed(egui::Key::Num3) {
            Some(ShotTool::Rectangle)
        } else if plain && i.key_pressed(egui::Key::Num4) {
            Some(ShotTool::Arrow)
        } else if plain && i.key_pressed(egui::Key::Num5) {
            Some(ShotTool::Text)
        } else if plain && i.key_pressed(egui::Key::Num6) {
            Some(ShotTool::Brush)
        } else if plain && i.key_pressed(egui::Key::Num7) {
            Some(ShotTool::Line)
        } else if plain && i.key_pressed(egui::Key::Num8) {
            Some(ShotTool::Ellipse)
        } else {
            None
        };
        (
            i.modifiers.ctrl
                && !i.modifiers.shift
                && !i.modifiers.alt
                && i.key_pressed(egui::Key::S),
            i.modifiers.ctrl
                && !i.modifiers.shift
                && !i.modifiers.alt
                && i.key_pressed(egui::Key::C),
            i.modifiers.ctrl
                && !i.modifiers.shift
                && !i.modifiers.alt
                && i.key_pressed(egui::Key::Z),
            tool,
            plain && i.key_pressed(egui::Key::R),
            shifted && i.key_pressed(egui::Key::R),
            plain && i.key_pressed(egui::Key::H),
            plain && i.key_pressed(egui::Key::V),
            plain && i.key_pressed(egui::Key::Delete),
        )
    });
    if save {
        quick_save_png(state);
    } else if copy {
        copy_shot(state);
    } else if undo {
        undo_shot(state);
    }
    if let Some(tool) = tool {
        state.shot_editor.set_tool(tool);
    }
    if rotate_cw {
        transform_shot(state, ShotTransform::RotateClockwise);
    } else if rotate_ccw {
        transform_shot(state, ShotTransform::RotateCounterclockwise);
    } else if flip_h {
        transform_shot(state, ShotTransform::FlipHorizontal);
    } else if flip_v {
        transform_shot(state, ShotTransform::FlipVertical);
    } else if clear {
        clear_annotations(state);
    }
}

fn refresh_texture(ui: &mut Ui, state: &mut AppState) {
    if !state.shot_texture_dirty {
        return;
    }
    state.shot_texture_dirty = false;
    let Some(s) = state.shot.clone() else {
        state.shot_texture = None;
        return;
    };
    let (w, h) = (s.w.max(0) as usize, s.h.max(0) as usize);
    let expected = w.checked_mul(h).and_then(|n| n.checked_mul(4));
    if w == 0 || h == 0 || expected != Some(s.bgra.len()) {
        state.shot_texture = None;
        state.notify_error("截图缓冲区无效，请重新捕获");
        return;
    }
    // BGRA → RGBA，egui 纹理使用非预乘 alpha。
    let mut rgba = Vec::with_capacity(w * h * 4);
    for px in s.bgra.chunks_exact(4) {
        rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
    }
    let image = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
    state.shot_texture = Some(ui.ctx().load_texture(
        format!("shot-{}x{}", s.w, s.h),
        image,
        egui::TextureOptions::LINEAR,
    ));
}

fn show_capture_card(
    ui: &mut Ui,
    state: &mut AppState,
    monitors: &[shot::Monitor],
    palette: &Palette,
) {
    card(ui, palette, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut state.shot_cursor, "含鼠标指针");
            ui.label("延迟（秒）：");
            ui.add(
                TextEdit::singleline(&mut state.shot_delay)
                    .desired_width(64.0)
                    .hint_text("0"),
            );
            ui.label(
                RichText::new("捕获后再编辑，原图会保留在历史中")
                    .small()
                    .color(palette.text_secondary),
            );
        });
        ui.add_space(4.0);
        let running = state.task_running(state.task_ui.shot_task);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!running, egui::Button::new("⛶ 全屏"))
                .with_mouse()
                .clicked()
            {
                state.start_shot(ShotKind::Full);
            }
            if ui
                .add_enabled(!running, egui::Button::new("活动窗口"))
                .with_mouse()
                .clicked()
            {
                state.start_shot(ShotKind::Active);
            }
            if ui
                .add_enabled(!running, egui::Button::new("框选区域…"))
                .with_mouse()
                .clicked()
            {
                state.start_shot(ShotKind::Region);
            }
            if running && ui.button("取消捕获").with_mouse().clicked() {
                state.cancel_task(state.task_ui.shot_task);
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("显示器：");
            let label = monitor_label(monitors, state.shot_mon_idx);
            ComboBox::from_id_salt("shot_monitor")
                .selected_text(label)
                .width(300.0)
                .show_ui(ui, |ui| {
                    for (i, m) in monitors.iter().enumerate() {
                        ui.selectable_value(&mut state.shot_mon_idx, i, monitor_label_of(m));
                    }
                });
            if ui
                .add_enabled(
                    !running && !monitors.is_empty(),
                    egui::Button::new("截该显示器"),
                )
                .with_mouse()
                .clicked()
            {
                let target = monitors.get(state.shot_mon_idx).map(|m| {
                    (
                        m.rect.left,
                        m.rect.top,
                        m.rect.right - m.rect.left,
                        m.rect.bottom - m.rect.top,
                    )
                });
                if let Some((x, y, w, h)) = target {
                    state.start_shot(ShotKind::Monitor(x, y, w, h));
                }
            }
        });
        ui.label(
            RichText::new(state.shot_info.clone())
                .small()
                .color(palette.text_secondary),
        );
        ui.label(
            RichText::new(
                "Ctrl+Shift+S / PrintScreen 可直接全屏截图并进入编辑；框选操作：拖动选择区域，Esc / 右键取消。",
            )
            .small()
            .color(palette.text_secondary),
        );
    });
}

fn show_editor_toolbar(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    card(ui, palette, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("编辑").strong());
            let tools = [
                (ShotTool::Select, "选择 (1)"),
                (ShotTool::Crop, "裁剪 (2)"),
                (ShotTool::Rectangle, "矩形 (3)"),
                (ShotTool::Arrow, "箭头 (4)"),
                (ShotTool::Text, "文字 (5)"),
                (ShotTool::Brush, "画笔 (6)"),
                (ShotTool::Line, "直线 (7)"),
                (ShotTool::Ellipse, "椭圆 (8)"),
            ];
            for (tool, label) in tools {
                if ui
                    .selectable_label(state.shot_editor.tool == tool, label)
                    .with_mouse()
                    .clicked()
                {
                    state.shot_editor.set_tool(tool);
                }
            }
            ui.separator();
            if ui
                .add_enabled(state.shot_editor.can_undo(), egui::Button::new("↶ 撤销"))
                .with_mouse()
                .clicked()
            {
                undo_shot(state);
            }
            if ui.button("清空标注").with_mouse().clicked() {
                clear_annotations(state);
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("变换：");
            if ui.button("↻ 顺时针 90°").with_mouse().clicked() {
                transform_shot(state, ShotTransform::RotateClockwise);
            }
            if ui.button("↺ 逆时针 90°").with_mouse().clicked() {
                transform_shot(state, ShotTransform::RotateCounterclockwise);
            }
            if ui.button("↔ 水平翻转").with_mouse().clicked() {
                transform_shot(state, ShotTransform::FlipHorizontal);
            }
            if ui.button("↕ 垂直翻转").with_mouse().clicked() {
                transform_shot(state, ShotTransform::FlipVertical);
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("标注颜色：");
            let colors = [
                ("红", [255, 59, 48]),
                ("黄", [255, 204, 0]),
                ("绿", [52, 199, 89]),
                ("蓝", [0, 122, 255]),
                ("白", [255, 255, 255]),
            ];
            for (name, rgb) in colors {
                let selected = state.shot_editor.color == rgb;
                let color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                let mut button =
                    egui::Button::new(RichText::new(format!("■ {name}")).color(if selected {
                        palette.on_accent
                    } else {
                        color
                    }));
                if selected {
                    button = button.fill(palette.accent);
                }
                if ui.add(button).with_mouse().clicked() {
                    state.shot_editor.color = rgb;
                }
            }
            ui.label("线宽：");
            ui.add(egui::Slider::new(&mut state.shot_editor.thickness, 1..=12).show_value(true));
        });

        if state.shot_editor.tool == ShotTool::Crop {
            ui.add_space(4.0);
            if let Some(rect) = state.shot_editor.crop {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("选区：{} × {}", rect.width(), rect.height()));
                    if ui.button("应用裁剪").with_mouse().clicked() {
                        apply_crop(state, rect);
                    }
                    if ui.button("取消选区").with_mouse().clicked() {
                        state.shot_editor.crop = None;
                    }
                });
            } else {
                ui.label(
                    RichText::new("在图片上按住并拖动，选好区域后点击“应用裁剪”。")
                        .small()
                        .color(palette.text_secondary),
                );
            }
        }

        if state.shot_editor.tool == ShotTool::Text {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("文字：");
                ui.add(
                    TextEdit::singleline(&mut state.shot_editor.text_input)
                        .desired_width(240.0)
                        .hint_text("输入要添加到截图的文字"),
                );
                let can_add = state.shot_editor.text_position.is_some()
                    && !state.shot_editor.text_input.trim().is_empty();
                if ui
                    .add_enabled(can_add, egui::Button::new("添加文字"))
                    .with_mouse()
                    .clicked()
                {
                    add_text_annotation(state);
                }
                if state.shot_editor.text_position.is_none() {
                    ui.label(
                        RichText::new("先点击图片定位，再输入文字。")
                            .small()
                            .color(palette.text_secondary),
                    );
                } else {
                    ui.label(
                        RichText::new("已选择文字位置，可继续输入或点击添加。")
                            .small()
                            .color(palette.text_secondary),
                    );
                }
            });
        }
    });
}

fn show_preview(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    let Some(texture) = state.shot_texture.clone() else {
        return;
    };
    let Some((w, h)) = state.shot.as_ref().map(|s| (s.w, s.h)) else {
        return;
    };
    if w <= 0 || h <= 0 {
        return;
    }
    card(ui, palette, |ui| {
        let viewport_w = ui.available_width().max(240.0);
        let fit = fit_scale(w, h, viewport_w);
        let zoom = if state.shot_editor.zoom > 0.0 {
            state.shot_editor.zoom
        } else {
            fit
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("图片：{w} × {h}"));
            if ui.button("−").with_mouse().clicked() {
                change_zoom(state, zoom, 0.8);
            }
            ui.label(format!("{}%", (zoom * 100.0).round()));
            if ui.button("＋").with_mouse().clicked() {
                change_zoom(state, zoom, 1.25);
            }
            if ui.button("适应").with_mouse().clicked() {
                state.shot_editor.zoom = 0.0;
            }
            if ui.button("100%").with_mouse().clicked() {
                state.shot_editor.zoom = 1.0;
            }
            ui.label(
                RichText::new("大图可滚动查看；标注会跟随图片一起导出")
                    .small()
                    .color(palette.text_secondary),
            );
        });
        ui.add_space(4.0);
        let display_size = Vec2::new((w as f32 * zoom).max(1.0), (h as f32 * zoom).max(1.0));
        let mut preview_menu_action = None;
        egui::ScrollArea::both()
            .max_height(PREVIEW_MAX_HEIGHT + 20.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let (response, painter) =
                    ui.allocate_painter(display_size, Sense::click_and_drag());
                let tool = state.shot_editor.tool;
                let response = response
                    .on_hover_cursor(match tool {
                        ShotTool::Rectangle
                        | ShotTool::Crop
                        | ShotTool::Arrow
                        | ShotTool::Brush
                        | ShotTool::Line
                        | ShotTool::Ellipse => eframe::egui::CursorIcon::Crosshair,
                        ShotTool::Select | ShotTool::Text => eframe::egui::CursorIcon::PointingHand,
                    })
                    .on_hover_text(match tool {
                        ShotTool::Select => "双击在适应窗口和 100% 间切换；右键查看图片操作",
                        ShotTool::Text => "点击图片定位文字；右键查看图片操作",
                        _ => "按住并拖动绘制；右键查看图片操作",
                    });
                response.context_menu(|ui| {
                    if ui.button("复制图片").with_mouse().clicked() {
                        preview_menu_action = Some("copy");
                        ui.close();
                    }
                    if ui.button("撤销标注").with_mouse().clicked() {
                        preview_menu_action = Some("undo");
                        ui.close();
                    }
                    if ui.button("清空标注").with_mouse().clicked() {
                        preview_menu_action = Some("clear");
                        ui.close();
                    }
                });
                if tool == ShotTool::Select && response.double_clicked() {
                    state.shot_editor.zoom = if (state.shot_editor.zoom - 1.0).abs() < 0.01 {
                        0.0
                    } else {
                        1.0
                    };
                }
                let mut finished_annotation = None;

                if tool == ShotTool::Text {
                    if response.clicked() {
                        if let Some(pos) = response.interact_pointer_pos() {
                            state.shot_editor.text_position =
                                Some(image_point(&response, pos, zoom, w, h));
                        }
                    }
                } else if tool != ShotTool::Select {
                    if response.drag_started_by(egui::PointerButton::Primary) {
                        if let Some(pos) = response.interact_pointer_pos() {
                            let point = image_point(&response, pos, zoom, w, h);
                            state.shot_editor.drag_start = Some(point);
                            state.shot_editor.drag_current = Some(point);
                            state.shot_editor.crop = None;
                            state.shot_editor.brush_points.clear();
                            if tool == ShotTool::Brush {
                                state.shot_editor.brush_points.push(point);
                            }
                        }
                    }
                    if response.dragged_by(egui::PointerButton::Primary) {
                        if let Some(pos) = response.interact_pointer_pos() {
                            if state.shot_editor.drag_start.is_some() {
                                let point = image_point(&response, pos, zoom, w, h);
                                state.shot_editor.drag_current = Some(point);
                                if tool == ShotTool::Brush
                                    && state.shot_editor.brush_points.len() < 4096
                                    && state.shot_editor.brush_points.last() != Some(&point)
                                {
                                    state.shot_editor.brush_points.push(point);
                                }
                            }
                        }
                    }
                    if response.drag_stopped_by(egui::PointerButton::Primary) {
                        let start = state.shot_editor.drag_start;
                        let end = response
                            .interact_pointer_pos()
                            .map(|pos| image_point(&response, pos, zoom, w, h))
                            .or(state.shot_editor.drag_current)
                            .or(start);
                        if let (Some(start), Some(end)) = (start, end) {
                            match tool {
                                ShotTool::Crop => {
                                    let rect = EditRect::new(start.x, start.y, end.x, end.y);
                                    if rect.width() >= 2 && rect.height() >= 2 {
                                        state.shot_editor.crop = Some(rect);
                                    }
                                }
                                ShotTool::Rectangle => {
                                    let rect = EditRect::new(start.x, start.y, end.x, end.y);
                                    if rect.width() >= 2 && rect.height() >= 2 {
                                        finished_annotation = Some(ShotAnnotation::Rectangle {
                                            rect,
                                            color: state.shot_editor.color,
                                            thickness: state.shot_editor.thickness,
                                        });
                                    }
                                }
                                ShotTool::Arrow => {
                                    if start != end {
                                        finished_annotation = Some(ShotAnnotation::Arrow {
                                            from: start,
                                            to: end,
                                            color: state.shot_editor.color,
                                            thickness: state.shot_editor.thickness,
                                        });
                                    }
                                }
                                ShotTool::Brush => {
                                    let mut points = state.shot_editor.brush_points.clone();
                                    if points.last() != Some(&end) {
                                        points.push(end);
                                    }
                                    if !points.is_empty() {
                                        finished_annotation = Some(ShotAnnotation::Brush {
                                            points,
                                            color: state.shot_editor.color,
                                            thickness: state.shot_editor.thickness,
                                        });
                                    }
                                }
                                ShotTool::Line => {
                                    if start != end {
                                        finished_annotation = Some(ShotAnnotation::Line {
                                            from: start,
                                            to: end,
                                            color: state.shot_editor.color,
                                            thickness: state.shot_editor.thickness,
                                        });
                                    }
                                }
                                ShotTool::Ellipse => {
                                    let rect = EditRect::new(start.x, start.y, end.x, end.y);
                                    if rect.width() >= 2 && rect.height() >= 2 {
                                        finished_annotation = Some(ShotAnnotation::Ellipse {
                                            rect,
                                            color: state.shot_editor.color,
                                            thickness: state.shot_editor.thickness,
                                        });
                                    }
                                }
                                ShotTool::Select | ShotTool::Text => {}
                            }
                        }
                        state.shot_editor.drag_start = None;
                        state.shot_editor.drag_current = None;
                        state.shot_editor.brush_points.clear();
                    }
                }

                egui::Image::from_texture(egui::load::SizedTexture::new(
                    texture.id(),
                    texture.resolution_vec2(),
                ))
                .fit_to_exact_size(display_size)
                .paint_at(ui, response.rect);

                let annotations = state.shot_editor.annotations.clone();
                paint_annotations(&painter, response.rect.min, zoom, &annotations);

                let draft_start = state.shot_editor.drag_start;
                let draft_end = state.shot_editor.drag_current;
                if let (Some(start), Some(end)) = (draft_start, draft_end) {
                    let draft = match tool {
                        ShotTool::Crop | ShotTool::Rectangle => Some(ShotAnnotation::Rectangle {
                            rect: EditRect::new(start.x, start.y, end.x, end.y),
                            color: [255, 255, 255],
                            thickness: 2,
                        }),
                        ShotTool::Arrow => Some(ShotAnnotation::Arrow {
                            from: start,
                            to: end,
                            color: state.shot_editor.color,
                            thickness: state.shot_editor.thickness,
                        }),
                        ShotTool::Brush => {
                            let points = state.shot_editor.brush_points.clone();
                            if points.is_empty() {
                                None
                            } else {
                                Some(ShotAnnotation::Brush {
                                    points,
                                    color: state.shot_editor.color,
                                    thickness: state.shot_editor.thickness,
                                })
                            }
                        }
                        ShotTool::Line => Some(ShotAnnotation::Line {
                            from: start,
                            to: end,
                            color: state.shot_editor.color,
                            thickness: state.shot_editor.thickness,
                        }),
                        ShotTool::Ellipse => Some(ShotAnnotation::Ellipse {
                            rect: EditRect::new(start.x, start.y, end.x, end.y),
                            color: state.shot_editor.color,
                            thickness: state.shot_editor.thickness,
                        }),
                        ShotTool::Select | ShotTool::Text => None,
                    };
                    if let Some(draft) = draft {
                        paint_annotations(&painter, response.rect.min, zoom, &[draft]);
                    }
                }
                if let Some(rect) = state.shot_editor.crop {
                    paint_annotations(
                        &painter,
                        response.rect.min,
                        zoom,
                        &[ShotAnnotation::Rectangle {
                            rect,
                            color: [255, 255, 255],
                            thickness: 2,
                        }],
                    );
                }
                if tool == ShotTool::Text {
                    if let Some(at) = state.shot_editor.text_position {
                        let p = screen_point(response.rect.min, at, zoom);
                        painter.line_segment(
                            [p - Vec2::splat(7.0), p + Vec2::splat(7.0)],
                            Stroke::new(1.5, palette.accent),
                        );
                        painter.line_segment(
                            [p - Vec2::new(7.0, 0.0), p + Vec2::new(7.0, 0.0)],
                            Stroke::new(1.5, palette.accent),
                        );
                    }
                }

                if let Some(annotation) = finished_annotation {
                    add_shape_annotation(state, annotation);
                }
            });
        match preview_menu_action {
            Some("copy") => copy_shot(state),
            Some("undo") => undo_shot(state),
            Some("clear") => clear_annotations(state),
            _ => {}
        }
        ui.label(
            RichText::new(tool_hint(state.shot_editor.tool))
                .small()
                .color(palette.text_secondary),
        );
    });
}

fn fit_scale(w: i32, h: i32, viewport_w: f32) -> f32 {
    let scale = (viewport_w / w.max(1) as f32).min(PREVIEW_MAX_HEIGHT / h.max(1) as f32);
    scale.clamp(0.05, 2.0)
}

fn change_zoom(state: &mut AppState, current: f32, factor: f32) {
    state.shot_editor.zoom = (current * factor).clamp(0.05, 8.0);
}

fn image_point(response: &Response, pos: Pos2, zoom: f32, w: i32, h: i32) -> Point {
    let local = pos - response.rect.min;
    let x = (local.x / zoom.max(0.01)).floor() as i32;
    let y = (local.y / zoom.max(0.01)).floor() as i32;
    Point::new(x.clamp(0, w - 1), y.clamp(0, h - 1))
}

fn screen_point(origin: Pos2, point: Point, zoom: f32) -> Pos2 {
    origin + Vec2::new(point.x as f32 * zoom, point.y as f32 * zoom)
}

fn annotation_color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

fn paint_ellipse(painter: &egui::Painter, origin: Pos2, rect: EditRect, zoom: f32, stroke: Stroke) {
    let a = screen_point(origin, Point::new(rect.left, rect.top), zoom);
    let b = screen_point(
        origin,
        Point::new(rect.right.saturating_sub(1), rect.bottom.saturating_sub(1)),
        zoom,
    );
    let center = a + (b - a) * 0.5;
    let radius = Vec2::new((b.x - a.x).abs() * 0.5, (b.y - a.y).abs() * 0.5);
    let mut previous: Option<Pos2> = None;
    for i in 0..=64 {
        let angle = i as f32 / 64.0 * std::f32::consts::TAU;
        let point = center + Vec2::new(radius.x * angle.cos(), radius.y * angle.sin());
        if let Some(previous) = previous {
            painter.line_segment([previous, point], stroke.clone());
        }
        previous = Some(point);
    }
}

fn paint_annotations(
    painter: &egui::Painter,
    origin: Pos2,
    zoom: f32,
    annotations: &[ShotAnnotation],
) {
    for annotation in annotations {
        let color = annotation_color(annotation.color());
        match annotation {
            ShotAnnotation::Rectangle {
                rect, thickness, ..
            } => {
                let a = screen_point(origin, Point::new(rect.left, rect.top), zoom);
                let b = screen_point(origin, Point::new(rect.right, rect.bottom), zoom);
                painter.rect_stroke(
                    Rect::from_min_max(a, b),
                    0.0,
                    Stroke::new((*thickness).max(1) as f32 * zoom.max(0.25), color),
                    StrokeKind::Inside,
                );
            }
            ShotAnnotation::Arrow {
                from,
                to,
                thickness,
                ..
            } => {
                let a = screen_point(origin, *from, zoom);
                let b = screen_point(origin, *to, zoom);
                painter.arrow(
                    a,
                    b - a,
                    Stroke::new((*thickness).max(1) as f32 * zoom.max(0.25), color),
                );
            }
            ShotAnnotation::Text { at, text, .. } => {
                let p = screen_point(origin, *at, zoom);
                let font = FontId::proportional((16.0 * zoom).clamp(10.0, 48.0));
                painter.text(
                    p + Vec2::splat(1.0),
                    Align2::LEFT_TOP,
                    text.clone(),
                    font.clone(),
                    Color32::BLACK,
                );
                painter.text(p, Align2::LEFT_TOP, text.clone(), font, color);
            }
            ShotAnnotation::Brush {
                points, thickness, ..
            } => {
                let stroke = Stroke::new((*thickness).max(1) as f32 * zoom.max(0.25), color);
                if points.len() == 1 {
                    let p = screen_point(origin, points[0], zoom);
                    let radius = stroke.width * 0.5;
                    painter
                        .line_segment([p - Vec2::splat(radius), p + Vec2::splat(radius)], stroke);
                } else {
                    for segment in points.windows(2) {
                        painter.line_segment(
                            [
                                screen_point(origin, segment[0], zoom),
                                screen_point(origin, segment[1], zoom),
                            ],
                            stroke.clone(),
                        );
                    }
                }
            }
            ShotAnnotation::Line {
                from,
                to,
                thickness,
                ..
            } => {
                painter.line_segment(
                    [
                        screen_point(origin, *from, zoom),
                        screen_point(origin, *to, zoom),
                    ],
                    Stroke::new((*thickness).max(1) as f32 * zoom.max(0.25), color),
                );
            }
            ShotAnnotation::Ellipse {
                rect, thickness, ..
            } => paint_ellipse(
                painter,
                origin,
                *rect,
                zoom,
                Stroke::new((*thickness).max(1) as f32 * zoom.max(0.25), color),
            ),
        }
    }
}

fn tool_hint(tool: ShotTool) -> &'static str {
    match tool {
        ShotTool::Select => "选择工具用于查看图片；使用上方缩放按钮检查细节。",
        ShotTool::Crop => "在图片上拖动选区，再点击“应用裁剪”；取消选区不会修改图片。",
        ShotTool::Rectangle => "按住并拖动绘制矩形；松开鼠标后自动添加，可随时撤销。",
        ShotTool::Arrow => "按住并拖动绘制箭头；松开鼠标后自动添加。",
        ShotTool::Text => "先点击图片选择位置，输入文字后点击“添加文字”。",
        ShotTool::Brush => "按住并拖动自由绘制；松开鼠标后自动添加笔迹，可随时撤销。",
        ShotTool::Line => "按住并拖动绘制直线；松开鼠标后自动添加。",
        ShotTool::Ellipse => "按住并拖动绘制椭圆；松开鼠标后自动添加。",
    }
}

fn show_export_card(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    card(ui, palette, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.button("快速保存 PNG").with_mouse().clicked() {
                quick_save_png(state);
            }
            if ui.button("另存 PNG…").with_mouse().clicked() {
                save_shot(state, true);
            }
            if ui.button("另存 BMP…").with_mouse().clicked() {
                save_shot(state, false);
            }
            if ui.button("复制到剪贴板").with_mouse().clicked() {
                copy_shot(state);
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let last = state.shot_editor.last_saved_path.clone();
            if ui
                .add_enabled(last.is_some(), egui::Button::new("打开上次文件"))
                .with_mouse()
                .clicked()
            {
                open_last_file(state);
            }
            if ui
                .add_enabled(last.is_some(), egui::Button::new("定位到文件夹"))
                .with_mouse()
                .clicked()
            {
                reveal_last_file(state);
            }
            if let Some(path) = last {
                ui.label(
                    RichText::new(format!("上次保存：{path}"))
                        .small()
                        .color(palette.text_secondary),
                );
            }
        });
        ui.label(
            RichText::new("快速保存到 Pictures\\ToolRS\\Screenshots；快捷键：1–8 切换工具，R / Shift+R 旋转，H / V 翻转，Delete 清空标注；Ctrl+S 保存、Ctrl+C 复制、Ctrl+Z 撤销（输入框内不触发）。标注会随图片一起导出。")
                .small()
                .color(palette.text_secondary),
        );
    });
}

fn show_history(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    card(ui, palette, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!(
                    "会话历史（{} / 6）",
                    state.shot_editor.history.len()
                ))
                .strong(),
            );
            if ui
                .button(if state.shot_editor.history_open {
                    "收起"
                } else {
                    "展开"
                })
                .with_mouse()
                .clicked()
            {
                state.shot_editor.history_open = !state.shot_editor.history_open;
            }
            if ui
                .add_enabled(
                    !state.shot_editor.history.is_empty(),
                    egui::Button::new("清空历史"),
                )
                .with_mouse()
                .clicked()
            {
                state.shot_editor.clear_history();
            }
            ui.label(
                RichText::new("仅保留本次运行，重启后清空")
                    .small()
                    .color(palette.text_secondary),
            );
        });
        if !state.shot_editor.history_open {
            return;
        }
        let entries: Vec<(usize, String, i32, i32)> = state
            .shot_editor
            .history
            .iter()
            .enumerate()
            .map(|(i, entry)| (i, entry.label.clone(), entry.shot.w, entry.shot.h))
            .collect();
        if entries.is_empty() {
            ui.label("暂无历史图片");
            return;
        }
        egui::ScrollArea::vertical()
            .max_height(180.0)
            .show(ui, |ui| {
                for (index, label, w, h) in entries {
                    ui.horizontal(|ui| {
                        let mut restore_requested = false;
                        let history_response = ui
                            .selectable_label(
                                false,
                                format!("#{}  {}  ·  {}×{}", index + 1, label, w, h),
                            )
                            .with_mouse()
                            .on_hover_text("双击恢复此图；右键查看操作");
                        if history_response.double_clicked() {
                            restore_requested = true;
                        }
                        history_response.context_menu(|ui| {
                            if ui.button("恢复此图").with_mouse().clicked() {
                                restore_requested = true;
                                ui.close();
                            }
                        });
                        if restore_requested {
                            restore_history(state, index);
                        }
                        if ui.button("恢复此图").with_mouse().clicked() {
                            restore_history(state, index);
                        }
                    });
                }
            });
    });
}

fn export_shot(state: &mut AppState) -> Option<shot::Shot> {
    let Some(source) = state.shot.clone() else {
        state.notify_info("请先截图");
        return None;
    };
    let annotations = state.shot_editor.annotations.clone();
    match shot_edit::flatten(&source, &annotations) {
        Ok(shot) => Some(shot),
        Err(e) => {
            state.notify_error(format!("合成标注失败：{e}"));
            None
        }
    }
}

fn save_shot(state: &mut AppState, png: bool) {
    let Some(s) = export_shot(state) else {
        return;
    };
    let (title, filter, default_name, bytes): (&str, &[(&str, &str)], String, Vec<u8>) = if png {
        (
            "保存截图为 PNG",
            &[("PNG 图片", "*.png")],
            shot::default_filename(false),
            shot::shot_to_png(&s),
        )
    } else {
        (
            "保存截图为 BMP",
            &[("BMP 图片", "*.bmp")],
            shot::default_filename(true),
            shot::shot_to_bmp(&s),
        )
    };
    let Some(path) = crate::platform::windows::dialogs::pick_save_file(
        title,
        filter,
        Some(default_name.as_str()),
    ) else {
        return;
    };
    match state.write_export_bytes(&path, &bytes) {
        Ok(()) => {
            state.shot_editor.last_saved_path = Some(path.clone());
            state.notify_success(format!("已保存：{path}"));
        }
        Err(e) => state.notify_error(format!("保存失败：{e}")),
    }
}

fn default_save_dir() -> PathBuf {
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(profile)
            .join("Pictures")
            .join("ToolRS")
            .join("Screenshots");
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("ToolRS").join("Screenshots");
    }
    PathBuf::from(".")
}

fn api_exists(path: &Path) -> bool {
    let api = crate::tools::scan::api_path(&path.to_string_lossy());
    Path::new(api.as_str()).exists()
}

fn quick_save_path(dir: &Path) -> PathBuf {
    let name = shot::default_filename(false);
    let candidate = dir.join(&name);
    if !api_exists(&candidate) {
        return candidate;
    }
    let stem = name.strip_suffix(".png").unwrap_or(&name);
    let mut index = 2u32;
    loop {
        let candidate = dir.join(format!("{stem}_{index}.png"));
        if !api_exists(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

fn quick_save_png(state: &mut AppState) {
    let Some(s) = export_shot(state) else {
        return;
    };
    let dir = default_save_dir();
    let dir_api = crate::tools::scan::api_path(&dir.to_string_lossy());
    if let Err(e) = std::fs::create_dir_all(dir_api) {
        state.notify_error(format!("无法创建截图目录 {}：{e}", dir.display()));
        return;
    }
    let path = quick_save_path(&dir);
    let path_text = path.to_string_lossy().into_owned();
    match state.write_export_bytes(&path_text, &shot::shot_to_png(&s)) {
        Ok(()) => {
            state.shot_editor.last_saved_path = Some(path_text.clone());
            state.notify_success(format!("已快速保存：{path_text}"));
        }
        Err(e) => state.notify_error(format!("快速保存失败：{e}")),
    }
}

fn copy_shot(state: &mut AppState) {
    let Some(s) = export_shot(state) else {
        return;
    };
    match shot::copy_to_clipboard(&s) {
        Ok(()) => state.notify_success("已复制带标注的截图到剪贴板（CF_DIB）"),
        Err(e) => state.notify_error(e),
    }
}

fn open_last_file(state: &mut AppState) {
    let Some(path) = state.shot_editor.last_saved_path.clone() else {
        return;
    };
    match filemgr::open_path(Path::new(&path)) {
        Ok(()) => state.notify_success("已用系统关联程序打开截图"),
        Err(e) => state.notify_error(e),
    }
}

fn reveal_last_file(state: &mut AppState) {
    if let Some(path) = state.shot_editor.last_saved_path.clone() {
        crate::platform::windows::dialogs::reveal_in_explorer(&path);
    }
}

fn shot_changed(state: &mut AppState, message: &str) {
    state.shot_texture_dirty = true;
    if let Some(s) = state.shot.as_ref() {
        state.shot_info = format!(
            "{message} · 当前 {}×{} · {} 个标注",
            s.w,
            s.h,
            state.shot_editor.annotations.len()
        );
    }
    state.set_status(message);
}

fn apply_crop(state: &mut AppState, rect: EditRect) {
    let Some(source) = state.shot.clone() else {
        return;
    };
    let annotations = state.shot_editor.annotations.clone();
    match shot_edit::crop_with_annotations(&source, &annotations, rect) {
        Ok((cropped, mapped)) => {
            state.shot_editor.push_undo(&source);
            state.shot = Some(cropped);
            state.shot_editor.annotations = mapped;
            let tool = state.shot_editor.tool;
            state.shot_editor.set_tool(tool);
            shot_changed(state, "已应用裁剪");
        }
        Err(e) => state.notify_error(format!("裁剪失败：{e}")),
    }
}

fn transform_shot(state: &mut AppState, transform: ShotTransform) {
    let Some(source) = state.shot.clone() else {
        return;
    };
    let annotations = state.shot_editor.annotations.clone();
    match shot_edit::transform_with_annotations(&source, &annotations, transform) {
        Ok((transformed, mapped)) => {
            state.shot_editor.push_undo(&source);
            state.shot = Some(transformed);
            state.shot_editor.annotations = mapped;
            let tool = state.shot_editor.tool;
            state.shot_editor.set_tool(tool);
            shot_changed(state, "已完成图像变换");
        }
        Err(e) => state.notify_error(format!("图像变换失败：{e}")),
    }
}

fn undo_shot(state: &mut AppState) {
    let Some(mut current) = state.shot.clone() else {
        return;
    };
    if state.shot_editor.undo(&mut current) {
        state.shot = Some(current);
        shot_changed(state, "已撤销上一步");
    } else {
        state.notify_info("没有可撤销的编辑");
    }
}

fn clear_annotations(state: &mut AppState) {
    let Some(source) = state.shot.clone() else {
        return;
    };
    if state.shot_editor.annotations.is_empty() {
        state.notify_info("当前没有标注");
        return;
    }
    state.shot_editor.clear_annotations(&source);
    shot_changed(state, "已清空标注");
}

fn add_shape_annotation(state: &mut AppState, annotation: ShotAnnotation) {
    let Some(source) = state.shot.clone() else {
        return;
    };
    state.shot_editor.add_annotation(&source, annotation);
    shot_changed(state, "已添加标注");
}

fn add_text_annotation(state: &mut AppState) {
    let Some(source) = state.shot.clone() else {
        return;
    };
    let Some(at) = state.shot_editor.text_position else {
        state.notify_info("请先点击图片选择文字位置");
        return;
    };
    let text = state.shot_editor.text_input.trim().to_string();
    if text.is_empty() {
        state.notify_info("请输入文字");
        return;
    }
    let color = state.shot_editor.color;
    state
        .shot_editor
        .add_annotation(&source, ShotAnnotation::Text { at, text, color });
    state.shot_editor.text_input.clear();
    shot_changed(state, "已添加文字标注");
}

fn restore_history(state: &mut AppState, index: usize) {
    if let Some(shot) = state.shot_editor.restore_history(index) {
        state.shot = Some(shot);
        shot_changed(state, &format!("已恢复历史第 {} 张", index + 1));
    }
}

fn monitor_label_of(m: &shot::Monitor) -> String {
    format!(
        "{} · {}×{}{} · ({},{})",
        m.device,
        m.rect.right - m.rect.left,
        m.rect.bottom - m.rect.top,
        if m.primary { " · 主显示器" } else { "" },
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
