//! 文本工具页：SHA-256 / Base64 / UUID v4 / 密码生成。

use crate::app_state::AppState;
use crate::tools::{hash::Sha256, texttool};
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{card::card, page_scaffold::page_scaffold};
use crate::ui::theme::Palette;
use eframe::egui::{TextEdit, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    page_scaffold(
        ui,
        "文本工具",
        "文本哈希、Base64、UUID 与密码生成；随机源为 BCryptGenRandom（拒绝采样，无偏）。",
        |ui| {
            card(ui, palette, |ui| {
                ui.strong("输入文本（UTF-8）");
                ui.add(
                    TextEdit::multiline(&mut state.text_input)
                        .desired_rows(6)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("文本 SHA-256").with_mouse().clicked() {
                        sha256(state);
                    }
                    if ui.button("Base64 编码").with_mouse().clicked() {
                        clear_generated_password(state);
                        state.text_output = texttool::b64_encode(state.text_input.as_bytes());
                    }
                    if ui.button("Base64 解码").with_mouse().clicked() {
                        b64_decode(state);
                    }
                    if ui.button("UUID v4").with_mouse().clicked() {
                        clear_generated_password(state);
                        match texttool::uuid_v4() {
                            Ok(u) => state.text_output = u,
                            Err(e) => state.notify_error(e),
                        }
                    }
                    if ui.button("生成密码").with_mouse().clicked() {
                        gen_password(state);
                    }
                    ui.checkbox(&mut state.text_full_password, "密码含特殊符号");
                });
                ui.add_space(6.0);
                ui.strong("结果");
                ui.add(
                    TextEdit::multiline(&mut state.text_output)
                        .desired_rows(7)
                        .desired_width(f32::INFINITY)
                        .interactive(false)
                        .font(egui::TextStyle::Monospace),
                );
                if ui.button("复制结果到剪贴板").with_mouse().clicked()
                    && !state.text_output.is_empty()
                {
                    match crate::platform::windows::clipboard::set_text(&state.text_output) {
                        Ok(()) => state.notify_success("已复制结果到剪贴板"),
                        Err(e) => state.notify_error(e),
                    }
                }
                if !state.password_output.is_empty() {
                    ui.add_space(6.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.strong("最近生成的密码");
                        ui.checkbox(&mut state.password_reveal, "显示");
                        if ui.button("清除").with_mouse().clicked() {
                            state.password_output.clear();
                            state.password_reveal = false;
                        }
                    });
                    if !state.password_output.is_empty() {
                        let mut shown = if state.password_reveal {
                            state.password_output.clone()
                        } else {
                            "•".repeat(state.password_output.chars().count())
                        };
                        ui.add(
                            TextEdit::singleline(&mut shown)
                                .desired_width(f32::INFINITY)
                                .interactive(false)
                                .font(egui::TextStyle::Monospace),
                        );
                        ui.label(
                            "密码默认遮蔽，不写入日志；只有明确显示并点击复制时才写入系统剪贴板。",
                        );
                        if ui.button("复制密码").with_mouse().clicked() {
                            if !state.password_reveal {
                                state
                                    .notify_warning("密码仍被遮蔽", "请先勾选“显示”，再选择复制。");
                            } else {
                                match crate::platform::windows::clipboard::set_text(
                                    &state.password_output,
                                ) {
                                    Ok(()) => state.notify_success("密码已复制到系统剪贴板"),
                                    Err(e) => state.notify_error(e),
                                }
                            }
                        }
                    }
                }
            });
        },
    );
}

fn clear_generated_password(state: &mut AppState) {
    state.password_output.clear();
    state.password_reveal = false;
}

fn sha256(state: &mut AppState) {
    clear_generated_password(state);
    let text = state.text_input.clone();
    let mut h = Sha256::new();
    h.update(text.as_bytes());
    let d = h.finalize();
    let hex: String = d.iter().map(|b| format!("{b:02x}")).collect();
    state.text_output = format!(
        "{hex}\n\n字节数：{}（UTF-8）\n字符数：{}",
        text.len(),
        text.chars().count()
    );
}

fn b64_decode(state: &mut AppState) {
    clear_generated_password(state);
    match texttool::b64_decode(&state.text_input) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(s) => state.text_output = s,
            Err(e) => state.text_output = format!("解码成功，但不是合法 UTF-8 文本：\n{e}"),
        },
        Err(e) => state.notify_error(format!("Base64 解码失败：{e}")),
    }
}

fn gen_password(state: &mut AppState) {
    match texttool::password(20, state.text_full_password) {
        Ok(pw) => {
            state.password_output = pw;
            state.password_reveal = false;
            state.text_output =
                "已生成密码，见下方独立密码卡片；默认遮蔽，不写入日志或剪贴板。".into();
        }
        Err(e) => state.notify_error(e),
    }
}
