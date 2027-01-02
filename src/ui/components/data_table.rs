//! 通用数据表格：表头 + 斑马纹 + 行选择 + 右键复制行；TSV/CSV 导出文本构建。

use eframe::egui;
use egui::{Align, Layout, Sense, Ui};
use egui_extras::{Column, TableBuilder};

pub fn export_tsv(headers: &[&str], rows: &[Vec<String>]) -> String {
    let mut out = String::new();
    out.push_str(&headers.join("\t"));
    out.push('\n');
    for r in rows {
        out.push_str(&r.join("\t"));
        out.push('\n');
    }
    out
}

pub fn export_csv(headers: &[&str], rows: &[Vec<String>]) -> String {
    let esc = |f: &str| -> String {
        if f.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", f.replace('"', "\"\""))
        } else {
            f.to_string()
        }
    };
    let mut out = String::new();
    out.push_str(&headers.iter().map(|h| esc(h)).collect::<Vec<_>>().join(","));
    out.push('\n');
    for r in rows {
        out.push_str(&r.iter().map(|f| esc(f)).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    out
}

pub enum ColSpec {
    Exact(f32),
    Auto,
    Remainder(f32),
}

impl ColSpec {
    fn to_column(&self) -> Column {
        // 全部列裁剪：单元格文本不得溢出到邻列（真机截图证实未裁剪列会互相重叠）；
        // 完整文本仍可通过右键复制整行 / 导出获得，不受裁剪影响。
        match self {
            ColSpec::Exact(w) => Column::exact(*w).clip(true).resizable(true),
            ColSpec::Auto => Column::auto().clip(true),
            ColSpec::Remainder(_w) => Column::remainder().clip(true),
        }
    }
}

/// 渲染通用数据表。cell 按 (行, 列) 返回显示文本；selected 为当前选中行序号。
/// 点击行更新 selected 并返回 true；右键菜单可复制整行 TSV。
pub fn data_table<F>(
    ui: &mut Ui,
    id_salt: impl egui::AsIdSalt,
    headers: &[&str],
    columns: &[ColSpec],
    row_count: usize,
    selected: &mut Option<usize>,
    cell: F,
) -> bool
where
    F: Fn(usize, usize) -> String,
{
    data_table_with_context(
        ui,
        id_salt,
        headers,
        columns,
        row_count,
        selected,
        cell,
        |_, _| {},
    )
}

/// 与 data_table 相同，但额外提供行级右键菜单；默认复制整行仍保留。
pub fn data_table_with_context<F, M>(
    ui: &mut Ui,
    id_salt: impl egui::AsIdSalt,
    headers: &[&str],
    columns: &[ColSpec],
    row_count: usize,
    selected: &mut Option<usize>,
    cell: F,
    context_menu: M,
) -> bool
where
    F: Fn(usize, usize) -> String,
    M: FnMut(usize, &mut Ui),
{
    data_table_with_mouse(
        ui,
        id_salt,
        headers,
        columns,
        row_count,
        selected,
        cell,
        context_menu,
        |_| {},
    )
}

/// 通用表格鼠标交互：单击/右键选中、右键菜单，以及页面特定的双击动作。
pub fn data_table_with_mouse<F, M, D>(
    ui: &mut Ui,
    id_salt: impl egui::AsIdSalt,
    headers: &[&str],
    columns: &[ColSpec],
    row_count: usize,
    selected: &mut Option<usize>,
    cell: F,
    mut context_menu: M,
    mut double_click: D,
) -> bool
where
    F: Fn(usize, usize) -> String,
    M: FnMut(usize, &mut Ui),
    D: FnMut(usize),
{
    if columns.is_empty() || headers.is_empty() {
        return false;
    }
    let mut clicked = false;
    let mut builder = TableBuilder::new(ui)
        .id_salt(id_salt)
        .striped(true)
        .resizable(true)
        .sense(Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center));
    for spec in columns.iter() {
        builder = builder.column(spec.to_column());
    }

    let headers_vec: Vec<String> = headers.iter().map(|h| h.to_string()).collect();
    let selected_ref = selected;
    // 刷新/过滤后行数可能变小；不能保留越界下标并把它作用到新行。
    if row_count == 0 || matches!(*selected_ref, Some(i) if i >= row_count) {
        *selected_ref = None;
    }
    let cell_ref = &cell;
    builder
        .header(24.0, |mut row| {
            for h in &headers_vec {
                row.col(|ui| {
                    ui.strong(h);
                });
            }
        })
        .body(|mut body| {
            for r in 0..row_count {
                let is_sel = *selected_ref == Some(r);
                body.row(20.0, |mut row| {
                    row.set_selected(is_sel);
                    for c in 0..columns.len() {
                        let text = cell_ref(r, c);
                        let (_rect, resp) = row.col(|ui| {
                            // 单行截断：固定行高下禁止换行（换行会与相邻行重叠，真机截图证实）
                            ui.add(egui::Label::new(text).truncate());
                        });
                        if resp.clicked() {
                            *selected_ref = Some(r);
                            clicked = true;
                        }
                    }
                    let row_resp = row
                        .response()
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("单击选中；右键复制整行或查看操作");
                    if row_resp.secondary_clicked() {
                        *selected_ref = Some(r);
                        clicked = true;
                    }
                    if row_resp.double_clicked() {
                        *selected_ref = Some(r);
                        clicked = true;
                        double_click(r);
                    }
                    if row_resp.clicked() {
                        *selected_ref = Some(r);
                        clicked = true;
                    }
                    row_resp.context_menu(|ui| {
                        context_menu(r, ui);
                        if ui
                            .button("复制整行 (TSV)")
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            let line = (0..columns.len())
                                .map(|c| cell_ref(r, c))
                                .collect::<Vec<_>>()
                                .join("\t");
                            match crate::platform::windows::clipboard::set_text(&line) {
                                Ok(()) => super::mouse::queue_status(ui.ctx(), "已复制整行 (TSV)"),
                                Err(error) => super::mouse::queue_status(
                                    ui.ctx(),
                                    format!("复制整行失败：{error}"),
                                ),
                            }
                            ui.close();
                        }
                    });
                });
            }
        });
    clicked
}

/// 以已有行数据渲染表格（页面层免闭包借用冲突）。
pub fn data_table_rows(
    ui: &mut Ui,
    id_salt: impl egui::AsIdSalt,
    headers: &[&str],
    columns: &[ColSpec],
    rows: &[Vec<String>],
    selected: &mut Option<usize>,
) -> bool {
    data_table(
        ui,
        id_salt,
        headers,
        columns,
        rows.len(),
        selected,
        |r, c| {
            rows.get(r)
                .and_then(|row| row.get(c))
                .cloned()
                .unwrap_or_default()
        },
    )
}

/// 以已有行数据渲染表格，并附加页面特定的右键操作。
pub fn data_table_rows_with_context<M>(
    ui: &mut Ui,
    id_salt: impl egui::AsIdSalt,
    headers: &[&str],
    columns: &[ColSpec],
    rows: &[Vec<String>],
    selected: &mut Option<usize>,
    context_menu: M,
) -> bool
where
    M: FnMut(usize, &mut Ui),
{
    data_table_with_context(
        ui,
        id_salt,
        headers,
        columns,
        rows.len(),
        selected,
        |r, c| {
            rows.get(r)
                .and_then(|row| row.get(c))
                .cloned()
                .unwrap_or_default()
        },
        context_menu,
    )
}

/// 以已有行数据渲染表格，并同时支持页面特定的右键菜单和双击动作。
pub fn data_table_rows_with_mouse<M, D>(
    ui: &mut Ui,
    id_salt: impl egui::AsIdSalt,
    headers: &[&str],
    columns: &[ColSpec],
    rows: &[Vec<String>],
    selected: &mut Option<usize>,
    context_menu: M,
    double_click: D,
) -> bool
where
    M: FnMut(usize, &mut Ui),
    D: FnMut(usize),
{
    data_table_with_mouse(
        ui,
        id_salt,
        headers,
        columns,
        rows.len(),
        selected,
        |r, c| {
            rows.get(r)
                .and_then(|row| row.get(c))
                .cloned()
                .unwrap_or_default()
        },
        context_menu,
        double_click,
    )
}

/// 仅需双击动作时使用；保留默认的复制整行右键菜单。
pub fn data_table_rows_with_double_click<D>(
    ui: &mut Ui,
    id_salt: impl egui::AsIdSalt,
    headers: &[&str],
    columns: &[ColSpec],
    rows: &[Vec<String>],
    selected: &mut Option<usize>,
    double_click: D,
) -> bool
where
    D: FnMut(usize),
{
    data_table_rows_with_mouse(
        ui,
        id_salt,
        headers,
        columns,
        rows,
        selected,
        |_, _| {},
        double_click,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tsv_csv_escape() {
        let rows = vec![vec!["a,b".into(), "x\"y".into()]];
        assert_eq!(export_tsv(&["A", "B"], &rows), "A\tB\na,b\tx\"y\n");
        assert_eq!(export_csv(&["A", "B"], &rows), "A,B\n\"a,b\",\"x\"\"y\"\n");
    }
}
