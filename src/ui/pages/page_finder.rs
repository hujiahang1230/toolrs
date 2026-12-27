//! 文件搜索页：分步引导、大文件/文件名搜索，以及清晰的结果与空状态。

use crate::app_state::AppState;
use crate::ui::components::mouse::MouseResponseExt;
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
        "分三步查找文件：选择范围 → 填写条件 → 查看结果。扫描在后台进行，可随时取消。",
        |ui| {
            card(ui, palette, |ui| {
                ui.strong("1. 选择搜索范围");
                ui.horizontal_wrapped(|ui| {
                    ui.label("根目录：");
                    ui.add(
                        TextEdit::singleline(&mut state.find_dir)
                            .desired_width(420.0)
                            .hint_text("例如 C:\\ 或 D:\\ Documents"),
                    );
                    if ui.button("浏览目录…").with_mouse().clicked() {
                        if let Some(path) =
                            crate::platform::windows::dialogs::pick_folder("选择搜索根目录")
                        {
                            state.find_dir = path;
                        }
                    }
                    if ui.button("用户目录").with_mouse().clicked() {
                        state.find_dir = crate::tools::filemgr::home_dir()
                            .to_string_lossy()
                            .into_owned();
                    }
                });
                ui.label(
                    RichText::new(
                        "会递归扫描所选目录。云占位文件不会被打开；大型网络共享请先缩小范围。",
                    )
                    .small()
                    .color(palette.text_secondary),
                );
            });

            ui.add_space(8.0);
            ui.columns(2, |cols| {
                card(&mut cols[0], palette, |ui| {
                    ui.strong("2A. 查找大文件");
                    ui.label("适合找出占用磁盘空间的文件。");
                    ui.horizontal_wrapped(|ui| {
                        ui.label("文件至少：");
                        ui.add(
                            TextEdit::singleline(&mut state.find_mb)
                                .desired_width(70.0)
                                .hint_text("100"),
                        );
                        ui.label("MB；最多返回：");
                        ui.add(
                            TextEdit::singleline(&mut state.find_limit)
                                .desired_width(70.0)
                                .hint_text("500"),
                        );
                        ui.label("个（1–5000）");
                    });
                    ui.horizontal_wrapped(|ui| {
                        let running = state.task_running(state.task_ui.find_big_task);
                        if ui
                            .add_enabled(!running, egui::Button::new("开始查找大文件"))
                            .with_mouse()
                            .clicked()
                        {
                            state.start_finder_big();
                        }
                        if running && ui.button("取消扫描").with_mouse().clicked() {
                            state.cancel_task(state.task_ui.find_big_task);
                        }
                    });
                    ui.label(
                        RichText::new("示例：至少 100 MB，最多显示 500 个结果。")
                            .small()
                            .color(palette.text_secondary),
                    );
                });

                card(&mut cols[1], palette, |ui| {
                    ui.strong("2B. 按名称查找");
                    ui.label("可输入扩展名、文件名片段或通配符。");
                    ui.add(
                        TextEdit::singleline(&mut state.find_pattern)
                            .desired_width(280.0)
                            .hint_text(".log、*.pdf、report?.pdf"),
                    );
                    ui.label(
                        RichText::new(
                            "示例：.log 查找扩展名；*.pdf 匹配 PDF；report?.pdf 匹配一个任意字符。",
                        )
                        .small()
                        .color(palette.text_secondary),
                    );
                    ui.horizontal_wrapped(|ui| {
                        let running = state.task_running(state.task_ui.find_name_task);
                        if ui
                            .add_enabled(!running, egui::Button::new("开始按名称查找"))
                            .with_mouse()
                            .clicked()
                        {
                            state.start_finder_name();
                        }
                        if running && ui.button("取消扫描").with_mouse().clicked() {
                            state.cancel_task(state.task_ui.find_name_task);
                        }
                    });
                });
            });

            ui.add_space(8.0);
            card(ui, palette, |ui| {
                ui.strong("3. 搜索结果");
                ui.label(state.find_status.as_str());
                ui.add_space(4.0);
                ui.strong("大文件结果");
                find_table(
                    ui,
                    "find_big",
                    state.find_big.as_ref(),
                    state.find_big_selected,
                    |selected| state.find_big_selected = selected,
                );
                ui.add_space(8.0);
                ui.strong("文件名结果");
                find_table(
                    ui,
                    "find_name",
                    state.find_name.as_ref(),
                    state.find_name_selected,
                    |selected| state.find_name_selected = selected,
                );
                ui.label(
                    RichText::new("路径较长时可拖动列宽；右键结果行可复制完整路径。")
                        .small()
                        .color(palette.text_secondary),
                );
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
        ui.label(
            RichText::new("尚未搜索。填写上方条件并点击对应的查找按钮。")
                .italics()
                .color(ui.visuals().weak_text_color.unwrap_or(egui::Color32::GRAY)),
        );
        set(None);
        return;
    };
    ui.label(format!(
        "匹配 {} 个文件 · 已扫描 {} 个 · 云端跳过 {} · 无权限 {} · 取消：{}",
        out.files.len(),
        out.visited,
        out.cloud,
        out.denied,
        if out.cancelled { "是" } else { "否" }
    ));
    if out.files.is_empty() {
        ui.label("本次搜索没有匹配文件，可尝试缩小范围或更换条件。");
        set(None);
        return;
    }
    let rows: Vec<Vec<String>> = out
        .files
        .iter()
        .map(|(path, size)| vec![path.clone(), crate::util::human_size(*size)])
        .collect();
    let mut selected = selected;
    egui::ScrollArea::vertical()
        .max_height(240.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            data_table_rows(
                ui,
                id,
                &["路径", "大小"],
                &[ColSpec::Remainder(1.0), ColSpec::Exact(110.0)],
                &rows,
                &mut selected,
            );
        });
    set(selected);
}
