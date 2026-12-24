//! 文件搜索页：按大小搜索（大文件）/ 按名称搜索（支持 * 与 ? 通配符）。

use crate::app_state::AppState;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::{RichText, TextEdit, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    page_scaffold(
        ui,
        "文件搜索",
        "递归扫描（后台任务，可取消）；云占位文件不会被打开；默认范围为本机目录，请勿对超大网络共享无节制扫描。",
        |ui| {
            ui.horizontal(|ui| {
                ui.label("目录：");
                ui.add(TextEdit::singleline(&mut state.find_dir).desired_width(420.0));
                if ui.button("选目录…").clicked() {
                    if let Some(p) = crate::platform::windows::dialogs::pick_folder("选择搜索根目录") {
                        state.find_dir = p;
                    }
                }
            });
            ui.label(&state.find_status);
            ui.add_space(8.0);

            ui.columns(2, |cols| {
                card(&mut cols[0], palette, |ui| {
                    ui.strong("按大小搜索（大文件）");
                    ui.horizontal(|ui| {
                        ui.label("≥");
                        ui.add(TextEdit::singleline(&mut state.find_mb).desired_width(70.0));
                        ui.label("MB，上限");
                        ui.add(TextEdit::singleline(&mut state.find_limit).desired_width(70.0));
                        ui.label("个");
                    });
                    ui.horizontal(|ui| {
                        let running = state.task_running(state.find_big_task);
                        if ui.add_enabled(!running, egui::Button::new("开始搜索")).clicked() {
                            state.start_finder_big();
                        }
                        if running && ui.button("取消").clicked() {
                            state.cancel_task(state.find_big_task);
                        }
                    });
                    find_table(ui, "find_big", state.find_big.as_ref(), state.find_big_selected, |s| state.find_big_selected = s);
                });

                card(&mut cols[1], palette, |ui| {
                    ui.strong("按名称搜索");
                    ui.add(TextEdit::singleline(&mut state.find_pattern).desired_width(240.0));
                    ui.label(RichText::new("支持通配符 * 与 ?，如 *.log、report?.pdf；无通配时子串匹配。").italics());
                    ui.horizontal(|ui| {
                        let running = state.task_running(state.find_name_task);
                        if ui.add_enabled(!running, egui::Button::new("开始搜索")).clicked() {
                            state.start_finder_name();
                        }
                        if running && ui.button("取消").clicked() {
                            state.cancel_task(state.find_name_task);
                        }
                    });
                    find_table(ui, "find_name", state.find_name.as_ref(), state.find_name_selected, |s| state.find_name_selected = s);
                });
            });
        },
    );
}

fn find_table(
    ui: &mut Ui,
    id: &str,
    out: Option<&crate::tools::find::FindOut>,
    selected: Option<usize>,
    set: impl FnOnce(Option<usize>),
) {
    let Some(out) = out else {
        ui.label("暂无结果");
        set(selected);
        return;
    };
    ui.label(format!(
        "{} 个文件 · 扫描 {} 个 · 云端跳过 {} · 无权限 {} · 已取消：{}",
        out.files.len(),
        out.visited,
        out.cloud,
        out.denied,
        if out.cancelled { "是" } else { "否" }
    ));
    let rows: Vec<Vec<String>> = out
        .files
        .iter()
        .map(|(p, sz)| vec![p.clone(), crate::util::human_size(*sz)])
        .collect();
    let mut sel = selected;
    data_table_rows(
        ui,
        id,
        &["路径", "大小"],
        &[ColSpec::Remainder(1.0), ColSpec::Exact(110.0)],
        &rows,
        &mut sel,
    );
    set(sel);
}
