//! 文件页：文件管理器（浏览/复制/移动/重命名/删除，见 docs/file-manager.md）
//! + 文件工具（SHA-256 校验 / hosts 查看 / 环境变量只读列表）。
//! 文件管理器状态在 AppState（fm_*），文件操作逻辑在 tools::filemgr。

use crate::app_state::{AppState, FmProps};
use crate::tools::filemgr::{self, SortKey};
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows, ColSpec},
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::{
    self, Align, Button, Color32, Frame, Key, Label, Layout, Margin, RichText, Sense, TextEdit, Ui,
};
use egui_extras::{Column, TableBuilder};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if !state.files_loaded {
        state.refresh_files_page();
    }
    if !state.fm_initialized {
        let home = state.fm_current.clone();
        state.fm_navigate(home);
    }
    if state.fm_drives.is_empty() {
        state.fm_drives = filemgr::drives();
    }
    page_scaffold(
        ui,
        "文件",
        "文件管理器：浏览、复制、移动、重命名与删除文件（删除默认进回收站）；附带 SHA-256 校验、hosts 查看与环境变量。",
        |ui| {
            file_tab_bar(ui, state, palette);
            ui.add_space(8.0);
            if state.files_tab == 0 {
                file_manager(ui, state, palette);
            } else {
                tools_tab(ui, state, palette);
            }
        },
    );
}

/// 文件页子页签：用紧凑的分段控件替代通用按钮，保持与资源管理器的操作区一致。
fn file_tab_bar(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    Frame::NONE
        .fill(palette.sidebar_bg)
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(Margin::symmetric(4, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for (idx, label) in [
                    (0usize, "文件管理器"),
                    (1usize, "文件工具（哈希 · hosts · 环境变量）"),
                ] {
                    let selected = state.files_tab == idx;
                    let mut btn = Button::new(RichText::new(label).strong().color(if selected {
                        palette.on_accent
                    } else {
                        palette.text_primary
                    }));
                    if selected {
                        btn = btn.fill(palette.accent);
                    }
                    if ui.add(btn).with_mouse().clicked() {
                        state.files_tab = idx;
                    }
                }
            });
        });
}

/// 文件管理器主体：命令栏 + 地址栏 + 导航侧栏 + 详情/图标视图 + 预览窗格。
fn file_manager(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    // 帧首快照：本帧若刚提交重命名，同一帧的 Enter 不应再触发打开快捷键
    let renaming_at_start = state.fm_renaming.is_some();
    explorer_toolbar(ui, state, palette);
    ui.add_space(6.0);
    explorer_address_bar(ui, state);
    ui.add_space(6.0);

    let content_width = ui.available_width();
    ui.horizontal(|ui| {
        explorer_sidebar(ui, state, palette);
        ui.separator();
        ui.vertical(|ui| {
            if state.fm_search_results.is_some() {
                search_banner(ui, state, palette);
                ui.add_space(4.0);
            }
            // 窄窗口自动隐藏预览窗格，优先保证文件列表可读。
            if content_width > 940.0 {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        let main_width = (ui.available_width() - 236.0).max(300.0);
                        ui.set_width(main_width);
                        file_view(ui, state, palette);
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_width(220.0);
                        preview_pane(ui, state, palette);
                    });
                });
            } else {
                file_view(ui, state, palette);
            }
        });
    });

    ui.add_space(6.0);
    file_status_bar(ui, state, palette);

    if let Some(props) = state.fm_props.clone() {
        if show_props(ui, &props) {
            state.fm_props = None;
        }
    }
    if !renaming_at_start {
        keyboard_shortcuts(ui, state);
    }
}

fn explorer_toolbar(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    Frame::NONE
        .fill(palette.card_bg)
        .stroke(egui::Stroke::new(1.0, palette.divider))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(Margin::symmetric(6, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!state.fm_back.is_empty(), Button::new("← 后退"))
                    .with_mouse()
                    .clicked()
                {
                    state.fm_go_back();
                }
                if ui
                    .add_enabled(!state.fm_forward.is_empty(), Button::new("→ 前进"))
                    .with_mouse()
                    .clicked()
                {
                    state.fm_go_forward();
                }
                if ui.button("↑ 上级").with_mouse().clicked() {
                    state.fm_up();
                }
                if ui.button("⟳ 刷新").with_mouse().clicked() {
                    state.fm_search_results = None;
                    state.fm_refresh();
                    state.fm_drives = filemgr::drives();
                }
                ui.separator();
                if ui.button("＋ 新建文件夹").with_mouse().clicked() {
                    state.fm_new_folder();
                }
                if ui
                    .add_enabled(!state.fm_clipboard.is_empty(), Button::new("粘贴"))
                    .with_mouse()
                    .clicked()
                {
                    fm_paste(state);
                }
                let eff_now = effective_selection(state);
                if ui
                    .add_enabled(!eff_now.is_empty(), Button::new("删除…"))
                    .with_mouse()
                    .clicked()
                {
                    state.fm_request_delete_bin(eff_now.clone());
                }
                if ui
                    .add_enabled(!eff_now.is_empty(), Button::new("属性"))
                    .with_mouse()
                    .clicked()
                {
                    if let Some(p) = eff_now.first() {
                        state.fm_props = Some(make_props(p));
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("↗ Explorer").with_mouse().clicked() {
                        crate::platform::windows::dialogs::reveal_in_explorer(
                            &state.fm_current.to_string_lossy(),
                        );
                    }
                    if view_mode_button(ui, "▦ 图标", state.fm_large_icons, palette) {
                        state.fm_large_icons = true;
                    }
                    if view_mode_button(ui, "☰ 详情", !state.fm_large_icons, palette) {
                        state.fm_large_icons = false;
                    }
                });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("筛选：");
                ui.add(
                    TextEdit::singleline(&mut state.fm_query)
                        .desired_width(220.0)
                        .hint_text("在当前目录过滤名称…"),
                );
                if ui
                    .add_enabled(!state.fm_query.trim().is_empty(), Button::new("递归搜索"))
                    .with_mouse()
                    .clicked()
                {
                    state.fm_start_search();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if state.task_ui.file_operation_active() {
                        ui.label(
                            RichText::new("后台文件操作进行中…")
                                .small()
                                .color(palette.text_secondary),
                        );
                    } else {
                        ui.label(
                            RichText::new("双击打开 · Ctrl/Shift 多选")
                                .small()
                                .color(palette.text_secondary),
                        );
                    }
                });
            });
        });
}

fn view_mode_button(ui: &mut Ui, label: &str, selected: bool, palette: &Palette) -> bool {
    let mut btn = Button::new(RichText::new(label).strong().color(if selected {
        palette.on_accent
    } else {
        palette.text_primary
    }));
    if selected {
        btn = btn.fill(palette.accent);
    }
    ui.add(btn).with_mouse().clicked()
}

fn explorer_address_bar(ui: &mut Ui, state: &mut AppState) {
    Frame::NONE
        .fill(ui.visuals().extreme_bg_color)
        .stroke(egui::Stroke::new(
            1.0,
            ui.visuals().widgets.inactive.bg_stroke.color,
        ))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if state.fm_address_edit {
                    ui.label("路径：");
                    ui.add(
                        TextEdit::singleline(&mut state.fm_address_text)
                            .desired_width(ui.available_width())
                            .lock_focus(true),
                    );
                    if ui.input(|i| i.key_pressed(Key::Enter)) {
                        let target =
                            filemgr::normalize_input(&state.fm_address_text, &state.fm_current);
                        state.fm_address_edit = false;
                        state.fm_navigate(target);
                    } else if ui.input(|i| i.key_pressed(Key::Escape)) {
                        state.fm_address_edit = false;
                    }
                } else {
                    ui.label("📂");
                    let crumbs = filemgr::breadcrumbs(&state.fm_current);
                    let last = crumbs.len().saturating_sub(1);
                    for (i, (label, p)) in crumbs.iter().enumerate() {
                        if i > 0 {
                            ui.label("›");
                        }
                        if i == last {
                            ui.add(Label::new(RichText::new(label).strong()));
                        } else if ui.button(label).with_mouse().clicked() {
                            state.fm_navigate(p.clone());
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("编辑路径").with_mouse().clicked() {
                            state.fm_address_text = state.fm_current.display().to_string();
                            state.fm_address_edit = true;
                        }
                    });
                }
            });
        });
}

fn explorer_sidebar(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    Frame::NONE
        .fill(palette.sidebar_bg)
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(Margin::symmetric(6, 6))
        .show(ui, |ui| {
            ui.set_width(184.0);
            ui.vertical(|ui| {
                sidebar_title(ui, "📌  快速访问", palette);
                for (label, p) in filemgr::quick_folders() {
                    let icon = quick_folder_icon(&label);
                    if nav_side_button(
                        ui,
                        format!("{icon}  {label}"),
                        state.fm_current == p,
                        palette,
                    ) {
                        state.fm_navigate(p);
                    }
                }
                ui.add_space(8.0);
                sidebar_title(ui, "💽  驱动器", palette);
                for d in state.fm_drives.clone() {
                    let selected = state.fm_current == d.root;
                    let title = if d.label.is_empty() {
                        format!("{}  {}", d.root.display(), d.kind.label())
                    } else {
                        format!("{}  {}", d.label, d.root.display())
                    };
                    let mut btn =
                        Button::new(RichText::new(format!("💽  {title}")).strong().color(
                            if selected {
                                palette.on_accent
                            } else {
                                palette.text_primary
                            },
                        ));
                    if selected {
                        btn = btn.fill(palette.accent);
                    }
                    if ui.add_sized([176.0, 30.0], btn).with_mouse().clicked() {
                        state.fm_navigate(d.root.clone());
                    }
                    if let Some(fraction) = d.used_fraction() {
                        ui.add(egui::ProgressBar::new(fraction).desired_width(176.0));
                        let free = d
                            .free_bytes
                            .map(crate::util::human_size)
                            .unwrap_or_else(|| "容量未知".to_string());
                        ui.label(
                            RichText::new(format!("{free} 可用"))
                                .small()
                                .color(palette.text_secondary),
                        );
                    }
                    ui.add_space(4.0);
                }
            });
        });
}

fn sidebar_title(ui: &mut Ui, title: &str, palette: &Palette) {
    ui.label(
        RichText::new(title)
            .small()
            .strong()
            .color(palette.text_secondary),
    );
    ui.add_space(3.0);
}

fn quick_folder_icon(label: &str) -> &'static str {
    match label {
        "主文件夹" => "🏠",
        "桌面" => "🖥",
        "文档" => "📄",
        "下载" => "⬇",
        "图片" => "🖼",
        "音乐" => "🎵",
        "视频" => "🎬",
        _ => "📁",
    }
}

fn search_banner(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    Frame::NONE
        .fill(palette.info.gamma_multiply(0.12))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "递归搜索结果：根目录 {}，共 {} 项；双击文件夹进入",
                    state.fm_search_root.display(),
                    state
                        .fm_search_results
                        .as_ref()
                        .map(|v| v.len())
                        .unwrap_or(0)
                ));
                if ui.button("清除搜索").with_mouse().clicked() {
                    state.fm_search_results = None;
                    state.fm_selected = None;
                    state.fm_checked.clear();
                }
            });
        });
}

fn file_status_bar(ui: &mut Ui, state: &AppState, palette: &Palette) {
    let q = state.fm_query.trim().to_lowercase();
    let (total, shown) = match &state.fm_search_results {
        Some(res) => (res.len(), res.len()),
        None => {
            let shown = state
                .fm_entries
                .iter()
                .filter(|e| q.is_empty() || e.name.to_lowercase().contains(&q))
                .count();
            (state.fm_entries.len(), shown)
        }
    };
    let eff = effective_selection(state);
    let sel_text = if eff.is_empty() {
        "未选中任何项".to_string()
    } else if eff.len() == 1 {
        format!(
            "已选：{}",
            eff[0]
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        )
    } else {
        format!("已选 {} 项", eff.len())
    };
    Frame::NONE
        .fill(palette.sidebar_bg)
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("共 {total} 项 · 显示 {shown} 项 · {sel_text}"))
                        .small()
                        .color(palette.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(if state.fm_large_icons {
                            "大图标"
                        } else {
                            "详情"
                        })
                        .small()
                        .color(palette.text_secondary),
                    );
                });
            });
        });
}

/// 侧栏导航项：选中时使用强调色填充，未选中时保持普通文字。
fn nav_side_button(ui: &mut Ui, label: String, selected: bool, palette: &Palette) -> bool {
    let mut btn = Button::new(RichText::new(label).strong().color(if selected {
        palette.on_accent
    } else {
        palette.text_primary
    }));
    if selected {
        btn = btn.fill(palette.accent);
    }
    ui.add_sized([176.0, 30.0], btn).with_mouse().clicked()
}

/// 当前生效选区：多选集合（Ctrl/Shift）优先，否则单选锚点。
fn effective_selection(state: &AppState) -> Vec<PathBuf> {
    if !state.fm_checked.is_empty() {
        return state.fm_checked.clone();
    }
    match &state.fm_selected {
        Some(p) => vec![p.clone()],
        None => Vec::new(),
    }
}

fn fm_paste(state: &mut AppState) {
    let srcs = state.fm_clipboard.clone();
    let dest = state.fm_current.clone();
    let cut = state.fm_cut;
    if state.fm_start_transfer(srcs, dest, cut) {
        // 只有真正启动后台任务后才清空剪切板；任务繁忙时保留，便于重试。
        state.fm_clipboard.clear();
        state.fm_cut = false;
    }
}

fn open_entry(state: &mut AppState, p: &Path) {
    if filemgr::path_is_dir(p) {
        state.fm_navigate(p.to_path_buf());
    } else if let Err(e) = filemgr::open_path(p) {
        state.notify_error(e);
    }
}

/// 表格交互动作：表格闭包内只收集意图，闭包结束后统一应用到 state
/// （避免同时持有 fm_entries 不可变借用与 state 可变借用的冲突）。
enum FmAct {
    None,
    Select(PathBuf),
    Open(PathBuf),
    Reveal(PathBuf),
    CopyText(String),
    ToggleCheck(PathBuf),
    RangeSelect(PathBuf),
    CopySet(Vec<PathBuf>),
    CutSet(Vec<PathBuf>),
    StartRename(PathBuf, String),
    CommitRename,
    CancelRename,
    Props(PathBuf),
    DeleteBin(Vec<PathBuf>),
    DeletePermanent(Vec<PathBuf>),
    HashOne(PathBuf),
    SetSort(SortKey),
}

fn apply_act(state: &mut AppState, act: FmAct, rows: &[filemgr::Entry]) {
    match act {
        FmAct::None => {}
        FmAct::Select(p) => {
            state.fm_selected = Some(p);
            state.fm_checked.clear();
        }
        FmAct::ToggleCheck(p) => {
            if let Some(pos) = state.fm_checked.iter().position(|x| x == &p) {
                state.fm_checked.remove(pos);
            } else {
                state.fm_checked.push(p.clone());
            }
            state.fm_selected = Some(p);
        }
        FmAct::RangeSelect(p) => {
            let anchor = state
                .fm_selected
                .clone()
                .or_else(|| rows.first().map(|e| e.path.clone()));
            if let (Some(a), Some(b)) = (
                anchor.and_then(|a| rows.iter().position(|e| e.path == a)),
                rows.iter().position(|e| e.path == p),
            ) {
                let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                for e in &rows[lo..=hi] {
                    if !state.fm_checked.iter().any(|x| x == &e.path) {
                        state.fm_checked.push(e.path.clone());
                    }
                }
            }
            state.fm_selected = Some(p);
        }
        FmAct::Open(p) => open_entry(state, &p),
        FmAct::Reveal(p) => {
            crate::platform::windows::dialogs::reveal_in_explorer(&p.to_string_lossy())
        }
        FmAct::CopyText(t) => match crate::platform::windows::clipboard::set_text(&t) {
            Ok(()) => state.notify_success("路径已复制到剪贴板"),
            Err(e) => state.notify_error(format!("复制路径失败：{e}")),
        },
        FmAct::CopySet(ps) => {
            state.fm_clipboard = ps;
            state.fm_cut = false;
        }
        FmAct::CutSet(ps) => {
            state.fm_clipboard = ps;
            state.fm_cut = true;
        }
        FmAct::StartRename(p, name) => {
            state.fm_selected = Some(p.clone());
            state.fm_checked.clear();
            state.fm_renaming = Some(p);
            state.fm_edit_name = name;
        }
        FmAct::CommitRename => commit_rename(state),
        FmAct::CancelRename => {
            state.fm_renaming = None;
            state.fm_edit_name.clear();
        }
        FmAct::Props(p) => state.fm_props = Some(make_props(&p)),
        FmAct::DeleteBin(ps) => state.fm_request_delete_bin(ps),
        FmAct::DeletePermanent(ps) => state.fm_request_delete_permanent(ps),
        FmAct::HashOne(p) => state.fm_start_hash(p),
        FmAct::SetSort(k) => state.fm_set_sort(k),
    }
}

fn commit_rename(state: &mut AppState) {
    let Some(old) = state.fm_renaming.take() else {
        return;
    };
    let new_name = state.fm_edit_name.trim().to_string();
    state.fm_edit_name.clear();
    if new_name.is_empty() {
        return;
    }
    let cur_name = old
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if new_name == cur_name {
        return;
    }
    match filemgr::rename_entry(&old, &new_name) {
        Ok(new_path) => {
            if let Some(res) = &mut state.fm_search_results {
                for e in res.iter_mut() {
                    if e.path == old {
                        e.name = new_name.clone();
                        e.path = new_path.clone();
                    }
                }
            }
            state.fm_selected = Some(new_path);
            state.fm_refresh();
        }
        Err(e) => state.notify_error(e),
    }
}

fn make_props(p: &Path) -> FmProps {
    let meta = filemgr::path_metadata(p);
    let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
    let (kind_label, size_label) = if is_dir {
        (
            "文件夹".to_string(),
            crate::util::human_size(filemgr::dir_size(p)),
        )
    } else {
        let ext = p
            .extension()
            .map(|x| x.to_string_lossy().to_uppercase())
            .unwrap_or_default();
        (
            if ext.is_empty() {
                "文件".to_string()
            } else {
                format!("{ext} 文件")
            },
            meta.as_ref()
                .map(|m| crate::util::human_size(m.len()))
                .unwrap_or_else(|| "—".to_string()),
        )
    };
    let modified_label = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| crate::util::local_time_string(d.as_secs() as i64))
        .unwrap_or_else(|| "—".to_string());
    FmProps {
        name: p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| p.display().to_string()),
        path: p.to_path_buf(),
        kind_label,
        size_label,
        modified_label,
    }
}

/// 属性窗口；返回 true 表示已请求关闭（按钮或 Esc）。
fn show_props(ui: &mut Ui, props: &FmProps) -> bool {
    let mut close = false;
    egui::Window::new("属性")
        .collapsible(false)
        .resizable(false)
        .show(ui.ctx(), |ui| {
            ui.set_min_width(380.0);
            ui.label(RichText::new(&props.name).strong());
            ui.add_space(4.0);
            let loc = props.path.display().to_string();
            for (k, v) in [
                ("类型", props.kind_label.as_str()),
                ("位置", loc.as_str()),
                ("大小", props.size_label.as_str()),
                ("修改时间", props.modified_label.as_str()),
            ] {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{k}：")).strong());
                    ui.label(v);
                });
            }
            ui.add_space(8.0);
            if ui.button("关闭").with_mouse().clicked() {
                close = true;
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                close = true;
            }
        });
    close
}

/// 图标缓存键：目录统一一把，文件按扩展名（小写），无扩展名归 "file"。
fn icon_key(e: &filemgr::Entry) -> String {
    if e.is_dir {
        return "dir".to_string();
    }
    e.path
        .extension()
        .map(|x| x.to_string_lossy().to_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "file".to_string())
}

fn visible_entries(state: &AppState) -> Vec<filemgr::Entry> {
    let q = state.fm_query.trim().to_lowercase();
    if let Some(res) = &state.fm_search_results {
        return res.clone();
    }
    state
        .fm_entries
        .iter()
        .filter(|e| q.is_empty() || e.name.to_lowercase().contains(&q))
        .cloned()
        .collect()
}

/// 提取并缓存当前可见条目的小图标；失败进入负缓存，避免每帧重复调用 Shell。
fn prepare_icons(
    ui: &Ui,
    state: &mut AppState,
    rows: &[filemgr::Entry],
) -> HashMap<String, egui::TextureHandle> {
    let ctx = ui.ctx().clone();
    prepare_icon_set(
        &ctx,
        rows,
        false,
        &mut state.fm_icons,
        &mut state.fm_icon_fail,
    );
    state.fm_icons.clone()
}

/// 大图标独立缓存，只在大图标模式下提取，避免详情列表产生多余开销。
fn prepare_large_icons(
    ui: &Ui,
    state: &mut AppState,
    rows: &[filemgr::Entry],
) -> HashMap<String, egui::TextureHandle> {
    let ctx = ui.ctx().clone();
    prepare_icon_set(
        &ctx,
        rows,
        true,
        &mut state.fm_large_icon_cache,
        &mut state.fm_large_icon_fail,
    );
    state.fm_large_icon_cache.clone()
}

fn prepare_icon_set(
    ctx: &egui::Context,
    rows: &[filemgr::Entry],
    large: bool,
    cache: &mut HashMap<String, egui::TextureHandle>,
    fail: &mut std::collections::HashSet<String>,
) {
    for e in rows {
        let key = icon_key(e);
        if cache.contains_key(&key) || fail.contains(&key) {
            continue;
        }
        let made = (|| {
            let (w, h, rgba) = if large {
                crate::platform::windows::icons::large_icon_rgba(&e.path, e.is_dir)?
            } else {
                crate::platform::windows::icons::small_icon_rgba(&e.path, e.is_dir)?
            };
            if w == 0 || h == 0 || rgba.len() != (w as usize) * (h as usize) * 4 {
                return None;
            }
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            let texture = if large {
                ctx.load_texture(
                    format!("fm-large-icon-{key}"),
                    img,
                    egui::TextureOptions::LINEAR,
                )
            } else {
                ctx.load_texture(format!("fm-icon-{key}"), img, egui::TextureOptions::NEAREST)
            };
            Some(texture)
        })();
        match made {
            Some(tex) => {
                cache.insert(key, tex);
            }
            None => {
                fail.insert(key);
            }
        }
    }
}

fn file_view(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    if state.fm_large_icons {
        file_grid(ui, state, palette);
    } else {
        file_table(ui, state, palette);
    }
}

/// 资源管理器风格的文件类型名称与语义色，纯显示函数，不改变排序依据。
fn file_type_label(e: &filemgr::Entry) -> String {
    if e.is_dir {
        return "文件夹".to_string();
    }
    let ext = e
        .path
        .extension()
        .map(|x| x.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "txt" | "md" | "log" | "csv" => "文本文档".to_string(),
        "doc" | "docx" => "Word 文档".to_string(),
        "xls" | "xlsx" => "Excel 工作簿".to_string(),
        "ppt" | "pptx" => "PowerPoint 演示文稿".to_string(),
        "pdf" => "PDF 文档".to_string(),
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" => "图片".to_string(),
        "mp3" | "wav" | "flac" | "ogg" => "音频".to_string(),
        "mp4" | "mkv" | "avi" | "mov" => "视频".to_string(),
        "zip" | "rar" | "7z" | "tar" | "gz" => "压缩包".to_string(),
        "rs" | "py" | "js" | "ts" | "html" | "css" | "json" | "toml" => "源文件".to_string(),
        "exe" | "msi" | "bat" | "cmd" => "应用程序".to_string(),
        "" => "文件".to_string(),
        _ => format!("{} 文件", ext.to_uppercase()),
    }
}

fn file_type_color(e: &filemgr::Entry, palette: &Palette) -> Color32 {
    if e.is_dir {
        return palette.accent;
    }
    let ext = e
        .path
        .extension()
        .map(|x| x.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" => palette.success,
        "mp3" | "wav" | "flac" | "ogg" | "mp4" | "mkv" | "avi" | "mov" => palette.info,
        "zip" | "rar" | "7z" | "tar" | "gz" => palette.warning,
        "txt" | "md" | "log" | "csv" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "pdf" => {
            palette.info
        }
        _ => palette.text_secondary,
    }
}

fn selection_action(path: &Path, ctrl_down: bool, shift_down: bool) -> FmAct {
    if ctrl_down {
        FmAct::ToggleCheck(path.to_path_buf())
    } else if shift_down {
        FmAct::RangeSelect(path.to_path_buf())
    } else {
        FmAct::Select(path.to_path_buf())
    }
}

/// 列表和大图标模式共用同一右键菜单动作。
fn entry_context_menu(ui: &mut Ui, act: &mut FmAct, e: &filemgr::Entry, multi: Vec<PathBuf>) {
    let path = e.path.clone();
    let name = e.name.clone();
    if ui.button("打开").with_mouse().clicked() {
        *act = FmAct::Open(path.clone());
        ui.close();
    }
    if ui.button("在资源管理器中定位").with_mouse().clicked() {
        *act = FmAct::Reveal(path.clone());
        ui.close();
    }
    if ui.button("复制路径").with_mouse().clicked() {
        *act = FmAct::CopyText(path.display().to_string());
        ui.close();
    }
    ui.separator();
    if ui
        .button(if multi.len() > 1 {
            format!("复制（{} 项）", multi.len())
        } else {
            "复制".to_string()
        })
        .with_mouse()
        .clicked()
    {
        *act = FmAct::CopySet(multi.clone());
        ui.close();
    }
    if ui
        .button(if multi.len() > 1 {
            format!("剪切（{} 项）", multi.len())
        } else {
            "剪切".to_string()
        })
        .with_mouse()
        .clicked()
    {
        *act = FmAct::CutSet(multi.clone());
        ui.close();
    }
    if !e.is_dir && ui.button("计算 SHA-256 并复制").with_mouse().clicked() {
        *act = FmAct::HashOne(path.clone());
        ui.close();
    }
    if ui.button("重命名").with_mouse().clicked() {
        *act = FmAct::StartRename(path.clone(), name.clone());
        ui.close();
    }
    ui.separator();
    if ui.button("属性").with_mouse().clicked() {
        *act = FmAct::Props(path.clone());
        ui.close();
    }
    if ui
        .button(if multi.len() > 1 {
            format!("删除（{} 项，移入回收站）", multi.len())
        } else {
            "删除（移入回收站）".to_string()
        })
        .with_mouse()
        .clicked()
    {
        *act = FmAct::DeleteBin(multi.clone());
        ui.close();
    }
    if ui.button("彻底删除…").with_mouse().clicked() {
        *act = FmAct::DeletePermanent(multi.clone());
        ui.close();
    }
}

fn file_table(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    let rows = visible_entries(state);
    let searching = state.fm_search_results.is_some();
    let icons = prepare_icons(ui, state, &rows);
    let checked = state.fm_checked.clone();
    let (ctrl_down, shift_down) = ui.input(|i| (i.modifiers.ctrl, i.modifiers.shift));
    let (sk, asc) = (state.fm_sort_key, state.fm_sort_asc);
    let selected = state.fm_selected.clone();
    let renaming = state.fm_renaming.clone();
    let mut edit_name = std::mem::take(&mut state.fm_edit_name);
    let mut act = FmAct::None;

    let mut builder = TableBuilder::new(ui)
        .id_salt("filemgr_table")
        .striped(true)
        .resizable(true)
        .sense(Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::remainder().clip(true))
        .column(Column::exact(100.0).clip(true).resizable(true))
        .column(Column::exact(150.0).clip(true).resizable(true))
        .column(Column::exact(165.0).clip(true).resizable(true));

    builder
        .header(28.0, |mut row| {
            for (key, label) in [
                (SortKey::Name, "名称"),
                (SortKey::Size, "大小"),
                (SortKey::Type, "类型"),
                (SortKey::Modified, "修改时间"),
            ] {
                let arrow = if sk == key {
                    if asc {
                        " ▲"
                    } else {
                        " ▼"
                    }
                } else {
                    ""
                };
                row.col(|ui| {
                    if ui
                        .small_button(format!("{label}{arrow}"))
                        .with_mouse()
                        .clicked()
                    {
                        act = FmAct::SetSort(key);
                    }
                });
            }
        })
        .body(|mut body| {
            for e in &rows {
                let is_sel = selected.as_ref() == Some(&e.path) || checked.contains(&e.path);
                let multi: Vec<PathBuf> = if checked.contains(&e.path) && checked.len() > 1 {
                    checked.clone()
                } else {
                    vec![e.path.clone()]
                };
                let is_renaming = renaming.as_ref() == Some(&e.path);
                let path = e.path.clone();
                body.row(24.0, |mut row| {
                    row.set_selected(is_sel);
                    row.col(|ui| {
                        if is_renaming {
                            let r = ui.add(TextEdit::singleline(&mut edit_name));
                            r.request_focus();
                            if ui.input(|i| i.key_pressed(Key::Enter)) {
                                act = FmAct::CommitRename;
                            }
                            if ui.input(|i| i.key_pressed(Key::Escape)) {
                                act = FmAct::CancelRename;
                            }
                        } else {
                            ui.horizontal(|ui| {
                                match icons.get(&icon_key(e)) {
                                    Some(tex) => {
                                        ui.add(egui::Image::from_texture(
                                            egui::load::SizedTexture::new(
                                                tex.id(),
                                                egui::vec2(18.0, 18.0),
                                            ),
                                        ));
                                    }
                                    None => {
                                        ui.label(if e.is_dir { "📁" } else { "📄" });
                                    }
                                }
                                let name_text = if searching {
                                    format!(
                                        "{}  ({})",
                                        e.name,
                                        e.path
                                            .parent()
                                            .map(|p| p.display().to_string())
                                            .unwrap_or_default()
                                    )
                                } else {
                                    e.name.clone()
                                };
                                ui.add(Label::new(name_text).truncate());
                            });
                        }
                    });
                    row.col(|ui| {
                        let t = if e.is_dir {
                            "—".to_string()
                        } else {
                            crate::util::human_size(e.size)
                        };
                        ui.add(Label::new(t).truncate());
                    });
                    row.col(|ui| {
                        ui.add(
                            Label::new(
                                RichText::new(file_type_label(e))
                                    .color(file_type_color(e, palette)),
                            )
                            .truncate(),
                        );
                    });
                    row.col(|ui| {
                        let t = e
                            .modified
                            .map(crate::util::local_time_string)
                            .unwrap_or_else(|| "—".to_string());
                        ui.add(Label::new(t).truncate());
                    });
                    let resp = row.response().with_mouse().on_hover_text(if e.is_dir {
                        "双击进入文件夹；右键查看文件操作"
                    } else {
                        "双击打开文件；右键查看文件操作"
                    });
                    if resp.clicked() {
                        act = selection_action(&path, ctrl_down, shift_down);
                    }
                    if resp.double_clicked() {
                        act = FmAct::Open(path.clone());
                    }
                    resp.context_menu(|ui| {
                        entry_context_menu(ui, &mut act, e, multi.clone());
                    });
                });
            }
        });

    if rows.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            ui.label(RichText::new("📭").size(30.0));
            ui.label("没有匹配的文件或文件夹");
        });
    }
    state.fm_edit_name = edit_name;
    apply_act(state, act, &rows);
}

/// 大图标模式：按可用宽度分行排列，保留相同的选中、重命名和右键操作。
fn file_grid(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    let rows = visible_entries(state);
    let icons = prepare_large_icons(ui, state, &rows);
    let checked = state.fm_checked.clone();
    let (ctrl_down, shift_down) = ui.input(|i| (i.modifiers.ctrl, i.modifiers.shift));
    let selected = state.fm_selected.clone();
    let renaming = state.fm_renaming.clone();
    let mut edit_name = std::mem::take(&mut state.fm_edit_name);
    let mut act = FmAct::None;

    if rows.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            ui.label(RichText::new("📭").size(30.0));
            ui.label("没有匹配的文件或文件夹");
        });
    } else {
        let columns = ((ui.available_width() / 124.0).floor() as usize).clamp(1, 8);
        for chunk in rows.chunks(columns) {
            ui.horizontal(|ui| {
                for e in chunk {
                    let is_sel = selected.as_ref() == Some(&e.path) || checked.contains(&e.path);
                    let is_renaming = renaming.as_ref() == Some(&e.path);
                    let multi: Vec<PathBuf> = if checked.contains(&e.path) && checked.len() > 1 {
                        checked.clone()
                    } else {
                        vec![e.path.clone()]
                    };
                    let path = e.path.clone();
                    let item_response = Frame::NONE
                        .fill(if is_sel {
                            palette.accent.gamma_multiply(0.18)
                        } else {
                            palette.card_bg
                        })
                        .stroke(egui::Stroke::new(
                            1.0,
                            if is_sel {
                                palette.accent
                            } else {
                                palette.divider
                            },
                        ))
                        .corner_radius(egui::CornerRadius::same(6))
                        .inner_margin(Margin::same(6))
                        .show(ui, |ui| {
                            ui.set_width(112.0);
                            ui.set_min_height(112.0);
                            ui.vertical_centered(|ui| {
                                if is_renaming {
                                    let r = ui.add(TextEdit::singleline(&mut edit_name));
                                    r.request_focus();
                                    if ui.input(|i| i.key_pressed(Key::Enter)) {
                                        act = FmAct::CommitRename;
                                    }
                                    if ui.input(|i| i.key_pressed(Key::Escape)) {
                                        act = FmAct::CancelRename;
                                    }
                                } else {
                                    match icons.get(&icon_key(e)) {
                                        Some(tex) => {
                                            ui.add(egui::Image::from_texture(
                                                egui::load::SizedTexture::new(
                                                    tex.id(),
                                                    egui::vec2(48.0, 48.0),
                                                ),
                                            ));
                                        }
                                        None => {
                                            ui.label(
                                                RichText::new(if e.is_dir {
                                                    "📁"
                                                } else {
                                                    "📄"
                                                })
                                                .size(28.0),
                                            );
                                        }
                                    }
                                    ui.add(Label::new(e.name.clone()).truncate());
                                    ui.label(
                                        RichText::new(file_type_label(e))
                                            .small()
                                            .color(file_type_color(e, palette)),
                                    );
                                }
                            });
                        })
                        .response
                        .interact(Sense::click())
                        .with_mouse()
                        .on_hover_text(if e.is_dir {
                            "双击进入文件夹；右键查看文件操作"
                        } else {
                            "双击打开文件；右键查看文件操作"
                        });
                    if item_response.clicked() {
                        act = selection_action(&path, ctrl_down, shift_down);
                    }
                    if item_response.double_clicked() {
                        act = FmAct::Open(path.clone());
                    }
                    item_response.context_menu(|ui| {
                        entry_context_menu(ui, &mut act, e, multi.clone());
                    });
                }
            });
            ui.add_space(4.0);
        }
    }
    state.fm_edit_name = edit_name;
    apply_act(state, act, &rows);
}

fn find_entry(state: &AppState, path: &Path) -> Option<filemgr::Entry> {
    let entries = state
        .fm_search_results
        .as_ref()
        .unwrap_or(&state.fm_entries);
    entries.iter().find(|e| e.path == path).cloned()
}

/// 选中项预览：大图标、类型、大小、修改时间和位置，不递归扫描目录大小。
fn preview_pane(ui: &mut Ui, state: &AppState, palette: &Palette) {
    Frame::NONE
        .fill(palette.card_bg)
        .stroke(egui::Stroke::new(1.0, palette.divider))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(220.0);
            ui.label(RichText::new("预览").strong().size(15.0));
            ui.add_space(8.0);
            let selection = effective_selection(state);
            if selection.len() != 1 {
                ui.vertical_centered(|ui| {
                    ui.add_space(18.0);
                    ui.label(RichText::new("🗂").size(32.0));
                    ui.label(if selection.is_empty() {
                        "选择一个文件或文件夹"
                    } else {
                        "查看多项选区"
                    });
                    ui.label(
                        RichText::new(if selection.is_empty() {
                            "这里会显示类型、大小和位置"
                        } else {
                            "当前已选多项，工具栏可批量操作"
                        })
                        .small()
                        .color(palette.text_secondary),
                    );
                });
                return;
            }
            let path = &selection[0];
            let Some(entry) = find_entry(state, path) else {
                ui.label("无法读取所选项的详情");
                return;
            };
            let key = icon_key(&entry);
            let icon_cache = if state.fm_large_icons {
                &state.fm_large_icon_cache
            } else {
                &state.fm_icons
            };
            ui.vertical_centered(|ui| {
                match icon_cache.get(&key) {
                    Some(tex) => {
                        ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(
                            tex.id(),
                            egui::vec2(48.0, 48.0),
                        )));
                    }
                    None => {
                        ui.label(RichText::new(if entry.is_dir { "📁" } else { "📄" }).size(40.0));
                    }
                }
                ui.add_space(4.0);
                ui.add(Label::new(RichText::new(&entry.name).strong()));
                ui.label(
                    RichText::new(file_type_label(&entry))
                        .small()
                        .color(file_type_color(&entry, palette)),
                );
            });
            ui.add_space(8.0);
            let size = if entry.is_dir {
                "—".to_string()
            } else {
                crate::util::human_size(entry.size)
            };
            let modified = entry
                .modified
                .map(crate::util::local_time_string)
                .unwrap_or_else(|| "—".to_string());
            for (key, value) in [
                ("大小", size),
                ("修改时间", modified),
                (
                    "位置",
                    entry
                        .path
                        .parent()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default(),
                ),
            ] {
                ui.label(
                    RichText::new(key)
                        .small()
                        .strong()
                        .color(palette.text_secondary),
                );
                ui.label(RichText::new(value).small());
                ui.add_space(3.0);
            }
            ui.label(
                RichText::new("完整路径")
                    .small()
                    .strong()
                    .color(palette.text_secondary),
            );
            ui.label(RichText::new(entry.path.display().to_string()).small());
        });
}

/// 快捷键（仅在无文本控件聚焦、非编辑态打开）。Backspace 上级、
/// Enter 打开、Delete 进回收站（带确认）、F2 重命名、Ctrl+C/X/V 内部剪贴板。
fn keyboard_shortcuts(ui: &mut Ui, state: &mut AppState) {
    if state.fm_address_edit || state.fm_renaming.is_some() || state.fm_props.is_some() {
        return;
    }
    if ui.ctx().memory(|m| m.focused()).is_some() {
        return;
    }
    let (back, enter, del, f2, ctrl_c, ctrl_x, ctrl_v) = ui.input(|i| {
        let c = i.modifiers.ctrl;
        (
            i.key_pressed(Key::Backspace),
            i.key_pressed(Key::Enter),
            i.key_pressed(Key::Delete),
            i.key_pressed(Key::F2),
            c && i.key_pressed(Key::C),
            c && i.key_pressed(Key::X),
            c && i.key_pressed(Key::V),
        )
    });
    if back {
        state.fm_up();
        return;
    }
    if ctrl_v {
        fm_paste(state);
        return;
    }
    let Some(sel) = state.fm_selected.clone() else {
        return;
    };
    if enter {
        open_entry(state, &sel);
    } else if del {
        let eff = effective_selection(state);
        if !eff.is_empty() {
            state.fm_request_delete_bin(eff);
        }
    } else if f2 {
        let name = sel
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        state.fm_renaming = Some(sel);
        state.fm_edit_name = name;
    } else if ctrl_c {
        state.fm_clipboard = effective_selection(state);
        state.fm_cut = false;
    } else if ctrl_x {
        state.fm_clipboard = effective_selection(state);
        state.fm_cut = true;
    }
}

/// 原「文件工具」子页：SHA-256 校验 / hosts 预览 / 环境变量（原样保留）。
fn tools_tab(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    card(ui, palette, |ui| {
        ui.strong("SHA-256 文件校验");
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut state.hash_path).desired_width(520.0));
            if ui.button("选择文件…").with_mouse().clicked() {
                if let Some(path) = crate::platform::windows::dialogs::pick_open_file(
                    "选择要计算哈希的文件",
                    &[("所有文件", "*.*")],
                ) {
                    state.hash_path = path;
                    state.hash_selected_file();
                }
            }
            if ui.button("计算哈希").with_mouse().clicked() {
                state.hash_selected_file();
            }
        });
        ui.add_space(4.0);
        ui.add(
            TextEdit::singleline(&mut state.hash_result)
                .desired_width(f32::INFINITY)
                .interactive(false),
        );
    });
    ui.add_space(8.0);

    card(ui, palette, |ui| {
        ui.horizontal(|ui| {
            ui.strong("hosts 文件（只读预览）");
            if ui.button("用记事本编辑").with_mouse().clicked() {
                crate::platform::windows::dialogs::open_hosts_in_notepad();
            }
            if ui.button("重新读取").with_mouse().clicked() {
                match crate::tools::hosts::read_hosts() {
                    Ok(text) => state.hosts_text = text,
                    Err(e) => state.notify_error(e),
                }
            }
        });
        ui.add(
            TextEdit::multiline(&mut state.hosts_text)
                .desired_rows(10)
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace)
                .interactive(false),
        );
        ui.label("规则的可视化管理请使用“Hosts 规则”页；这里的修改请用记事本（需管理员保存）。");
    });
    ui.add_space(8.0);

    card(ui, palette, |ui| {
        ui.horizontal(|ui| {
            ui.strong("环境变量（只读）");
            if ui.button("重新读取").with_mouse().clicked() {
                state.env_rows = crate::tools::env::collect(None);
            }
        });
        let rows: Vec<Vec<String>> = state
            .env_rows
            .iter()
            .map(|(k, v)| vec![k.clone(), v.clone()])
            .collect();
        let mut sel = None;
        data_table_rows(
            ui,
            "env_rows",
            &["名称", "值"],
            &[ColSpec::Exact(260.0), ColSpec::Remainder(1.0)],
            &rows,
            &mut sel,
        );
    });
}
