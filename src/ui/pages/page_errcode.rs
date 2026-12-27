//! 错误代码查询页。

use crate::app_state::AppState;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{card::card, page_scaffold::page_scaffold};
use crate::ui::theme::Palette;
use eframe::egui::{TextEdit, Ui};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    page_scaffold(
        ui,
        "错误代码",
        "支持十进制、0x 十六进制与 NTSTATUS 码；说明文本来自系统 FormatMessage 或内置小表。",
        |ui| {
            card(ui, palette, |ui| {
                ui.horizontal(|ui| {
                    ui.label("错误代码：");
                    let resp =
                        ui.add(TextEdit::singleline(&mut state.errcode_input).desired_width(240.0));
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        state.do_errcode_query();
                    }
                    if ui.button("查询").with_mouse().clicked() {
                        state.do_errcode_query();
                    }
                });
                ui.label(
                    "示例：5 / 0x80070005 / 0xC0000022（NTSTATUS 经 ntdll 转换为 Win32 码）。",
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label("类别：");
                    ui.strong(&state.errcode_cat);
                });
                ui.horizontal(|ui| {
                    ui.label("生效 Win32 码：");
                    ui.strong(&state.errcode_win32);
                });
                ui.label("说明：");
                ui.label(&state.errcode_text);
                ui.add_space(6.0);
                ui.label("提示：FormatMessage 文本为系统语言（中文系统为中文）；小表内代码优先显示中文说明。");
            });
        },
    );
}
