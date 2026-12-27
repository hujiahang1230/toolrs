//! 剪贴板历史页：仅内存（上限 50 条、每条 4 KB）。

use crate::app_state::AppState;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows_with_mouse, ColSpec},
    empty_state::empty_state,
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::Ui;

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if !state.clip_loaded || state.clip_dirty {
        state.refresh_clipboard();
    }
    page_scaffold(
        ui,
        "剪贴板历史",
        "离开本页自动停止监听；仅内存存储（最多 50 条、每条 4 KB 文本），不落盘、不记录密码管理器等排除项；选中条目可复制回系统剪贴板。",
        |ui| {
            ui.horizontal(|ui| {
                if ui.button("清空").with_mouse().clicked() {
                    crate::tools::cliphist::clear();
                    state.clip_items.clear();
                    state.clip_selected = None;
                    state.notify_info("已清空剪贴板历史（仅本次运行内存）");
                }
                if ui.button("立即刷新").with_mouse().clicked() {
                    state.refresh_clipboard();
                }
                ui.label(format!("当前 {} 条（仅文本）", state.clip_items.len()));
            });
            ui.add_space(8.0);

            card(ui, palette, |ui| {
                if state.clip_items.is_empty() {
                    empty_state(ui, "▣", "暂无记录 — 离开本页会停止监听；回到本页后新复制的文本会从这里开始出现。密码管理器等敏感内容按规则排除。");
                } else {
                    let total = state.clip_items.len();
                    let rows: Vec<Vec<String>> = state
                        .clip_items
                        .iter()
                        .enumerate()
                        .map(|(i, text)| {
                            let preview: String = text.chars().take(200).collect();
                            vec![(total - i).to_string(), preview.replace('\n', " ")]
                        })
                        .collect();
                    let mut sel = state.clip_selected;
                    let mut copy_requested = None;
                    let mut double_clicked = None;
                    data_table_rows_with_mouse(
                        ui,
                        "clip_hist",
                        &["#", "内容（前 200 字）"],
                        &[ColSpec::Exact(56.0), ColSpec::Remainder(1.0)],
                        &rows,
                        &mut sel,
                        |row, ui| {
                            if ui
                                .button("复制此条目")
                                .with_mouse()
                                .on_hover_text("复制完整文本到系统剪贴板")
                                .clicked()
                            {
                                copy_requested = Some(row);
                                ui.close();
                            }
                        },
                        |row| double_clicked = Some(row),
                    );
                    state.clip_selected = sel;
                    if let Some(idx) = double_clicked.or(copy_requested) {
                        state.clip_selected = Some(idx);
                        copy_selected(state);
                    }
                    if ui
                        .button("复制选中条目回剪贴板")
                        .with_mouse()
                        .clicked()
                    {
                        copy_selected(state);
                    }
                }
            });
        },
    );
}

fn copy_selected(state: &mut AppState) {
    let Some(idx) = state.clip_selected else {
        state.notify_info("先选中一条历史");
        return;
    };
    let Some(text) = state.clip_items.get(idx).cloned() else {
        return;
    };
    match crate::platform::windows::clipboard::set_text(&text) {
        Ok(()) => state.notify_success("已复制到系统剪贴板"),
        Err(e) => state.notify_error(e),
    }
}
