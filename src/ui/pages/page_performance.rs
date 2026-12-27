//! 实时性能页：CPU / 内存 / 网络 / 磁盘四图 + 分核/电池 + 进程 Top10。

use crate::app_state::{AppState, PageId, PendingAction};
use crate::core::events::{OperationRequest, OperationRisk};
use crate::tools::perf;
use crate::ui::components::mouse::MouseResponseExt;
use crate::ui::components::{
    card::card,
    data_table::{data_table_rows_with_context, ColSpec},
    page_scaffold::page_scaffold,
};
use crate::ui::theme::Palette;
use eframe::egui::{Color32, Ui};
use egui_plot::{Line, Plot, PlotPoint, PlotPoints};

#[derive(Clone, Copy)]
enum ProcessMenuAction {
    Kill,
    CopyPid,
    CopyName,
}

fn points<F>(samples: &[perf::Sample], get: F) -> Vec<PlotPoint>
where
    F: Fn(&perf::Sample) -> f64,
{
    samples
        .iter()
        .enumerate()
        .map(|(i, s)| PlotPoint::new(i as f64, get(s)))
        .collect()
}

fn chart(
    ui: &mut Ui,
    id: &str,
    samples: &[perf::Sample],
    series: &[(&str, Vec<PlotPoint>, Color32)],
    y_label: &str,
    percent: bool,
) {
    let mut plot = Plot::new(id)
        .height(150.0)
        .allow_drag(true)
        .auto_bounds_y()
        .y_axis_label(y_label);
    if percent {
        plot = plot.y_axis_formatter(|mark, _| format!("{:.0}%", mark.value));
    }
    plot.show(ui, |plot_ui| {
        for (name, pts, color) in series {
            plot_ui
                .line(Line::new(name.clone(), PlotPoints::Borrowed(pts.as_slice())).color(*color));
        }
    });
    let _ = samples;
}

pub fn show(ui: &mut Ui, state: &mut AppState, palette: &Palette) {
    state.perf_enter();
    state.perf_tick();
    let samples = state.perf_history_points();
    let last = state.perf_last_sample;

    page_scaffold(
        ui,
        "实时性能",
        "每秒采样（间隔可在设置中调整）；离开本页自动停表并关闭 PDH 查询。进程榜每 3 秒在后台刷新。",
        |ui| {
            ui.horizontal(|ui| {
                if ui.button(if state.perf_paused { "继续" } else { "暂停" }).with_mouse().clicked() {
                    state.perf_paused = !state.perf_paused;
                }
                if ui.button("结束选中进程").with_mouse().clicked() {
                    kill_selected(state);
                }
                if ui.button("清空图表").with_mouse().clicked() {
                    state.perf_clear_history();
                }
                ui.label(format!(
                    "采样间隔 {} 毫秒（设置中可调）· 进程榜每 3 秒刷新 · 离开本页自动停表",
                    state.prefs.refresh_interval_ms
                ));
            });
            ui.add_space(8.0);

            if let Some(s) = last {
                ui.horizontal(|ui| {
                    ui.label(format!("CPU {:.1}%", s.cpu));
                    ui.label(format!(
                        "内存 {:.1}%（{} / {}）",
                        s.mem,
                        crate::util::human_size(state.perf_collector.mem_used),
                        crate::util::human_size(state.perf_collector.mem_total)
                    ));
                    ui.label(format!(
                        "下行 {} · 上行 {}",
                        perf::fmt_rate(s.down_bps),
                        perf::fmt_rate(s.up_bps)
                    ));
                    ui.label(if s.disk_ok {
                        format!("读 {} · 写 {}", perf::fmt_rate(s.disk_read_bps), perf::fmt_rate(s.disk_write_bps))
                    } else if state.perf_collector.disk_ever_ok {
                        "磁盘读取中…".into()
                    } else {
                        "磁盘计数器不可用".into()
                    });
                });
            } else {
                ui.label("采样中…");
            }
            ui.add_space(8.0);

            let cpu_pts = points(&samples, |s| s.cpu);
            let mem_pts = points(&samples, |s| s.mem);
            let down_pts = points(&samples, |s| s.down_bps);
            let up_pts = points(&samples, |s| s.up_bps);
            let rd_pts = points(&samples, |s| s.disk_read_bps);
            let wr_pts = points(&samples, |s| s.disk_write_bps);

            ui.columns(2, |cols| {
                card(&mut cols[0], palette, |ui| {
                    ui.strong("CPU 使用率");
                    chart(ui, "perf_cpu", &samples, &[("CPU", cpu_pts.clone(), palette.accent)], "%", true);
                });
                card(&mut cols[1], palette, |ui| {
                    ui.strong("内存");
                    chart(ui, "perf_mem", &samples, &[("内存", mem_pts.clone(), palette.success)], "%", true);
                });
            });
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                card(&mut cols[0], palette, |ui| {
                    ui.strong("网络");
                    chart(
                        ui,
                        "perf_net",
                        &samples,
                        &[("下行", down_pts.clone(), palette.accent), ("上行", up_pts.clone(), palette.warning)],
                        "B/s",
                        false,
                    );
                });
                card(&mut cols[1], palette, |ui| {
                    ui.strong("磁盘");
                    chart(
                        ui,
                        "perf_disk",
                        &samples,
                        &[("读", rd_pts.clone(), palette.accent), ("写", wr_pts.clone(), palette.danger)],
                        "B/s",
                        false,
                    );
                });
            });

            ui.add_space(8.0);
            card(ui, palette, |ui| {
                let cores = &state.perf_collector.last_cores;
                if state.perf_collector.cores_ok && !cores.is_empty() {
                    let vals: Vec<String> = cores.iter().map(|v| format!("{v:.0}%")).collect();
                    ui.label(format!(
                        "分核（{} 核）：{} · 句柄 {} · 进程 {} · 线程 {}",
                        state.perf_collector.cores_n,
                        vals.join(" "),
                        state.perf_collector.handles,
                        state.perf_collector.processes,
                        state.perf_collector.threads
                    ));
                } else {
                    ui.label(format!(
                        "分核：不可用 · 句柄 {} · 进程 {} · 线程 {}",
                        state.perf_collector.handles,
                        state.perf_collector.processes,
                        state.perf_collector.threads
                    ));
                }
                ui.label(battery_text(state.perf_battery.as_ref()));
            });

            ui.add_space(8.0);
            card(ui, palette, |ui| {
                ui.strong("进程 CPU Top 10（每 3 秒刷新）");
                ui.label("右键进程可结束进程，或复制 PID / 进程名。");
                let rows: Vec<Vec<String>> = state
                    .perf_top_rows
                    .iter()
                    .map(|r| {
                        vec![
                            r.name.clone(),
                            r.pid.to_string(),
                            match r.cpu_pct {
                                Some(v) => format!("{v:.1}%"),
                                None => "—".into(),
                            },
                            crate::util::human_size(r.ws),
                            if r.denied { "无权限".into() } else { String::new() },
                        ]
                    })
                    .collect();
                let menu_rows = state.perf_top_rows.clone();
                let mut sel = state.perf_selected;
                let mut menu_action = None;
                data_table_rows_with_context(
                    ui,
                    "perf_top",
                    &["进程", "PID", "CPU", "内存", "状态"],
                    &[
                        ColSpec::Remainder(1.6),
                        ColSpec::Exact(80.0),
                        ColSpec::Exact(90.0),
                        ColSpec::Exact(130.0),
                        ColSpec::Exact(130.0),
                    ],
                    &rows,
                    &mut sel,
                    |row, ui| {
                        if ui.button("结束进程").with_mouse().clicked() {
                            menu_action = Some((row, ProcessMenuAction::Kill));
                            ui.close();
                        } else if ui.button("复制 PID").with_mouse().clicked() {
                            menu_action = Some((row, ProcessMenuAction::CopyPid));
                            ui.close();
                        } else if ui.button("复制进程名").with_mouse().clicked() {
                            menu_action = Some((row, ProcessMenuAction::CopyName));
                            ui.close();
                        }
                    },
                );
                state.perf_selected = sel;
                if let Some((row, action)) = menu_action {
                    state.perf_selected = Some(row);
                    match action {
                        ProcessMenuAction::Kill => kill_selected(state),
                        ProcessMenuAction::CopyPid => {
                            if let Some(process) = menu_rows.get(row) {
                                match crate::platform::windows::clipboard::set_text(
                                    &process.pid.to_string(),
                                ) {
                                    Ok(()) => {
                                        state.notify_success(format!("已复制 PID {}", process.pid))
                                    }
                                    Err(e) => {
                                        state.notify_error(format!("复制 PID 失败：{e}"))
                                    }
                                }
                            }
                        }
                        ProcessMenuAction::CopyName => {
                            if let Some(process) = menu_rows.get(row) {
                                match crate::platform::windows::clipboard::set_text(&process.name) {
                                    Ok(()) => state.notify_success("已复制进程名"),
                                    Err(e) => {
                                        state.notify_error(format!("复制进程名失败：{e}"))
                                    }
                                }
                            }
                        }
                    }
                }
            });
        },
    );
    let _ = Color32::WHITE;
}

fn battery_text(b: Option<&perf::BatteryInfo>) -> String {
    let Some(b) = b else {
        return "电池：采样中…".into();
    };
    if !b.present {
        return "电池：无（不适用）".into();
    }
    let mut parts: Vec<String> = vec!["电池".into()];
    parts.push(match b.pct {
        Some(p) => format!("{p}%"),
        None => "电量未知".into(),
    });
    parts.push(match b.ac {
        Some(true) => "交流电源".into(),
        Some(false) => "电池供电".into(),
        None => "电源未知".into(),
    });
    if b.charging {
        parts.push("充电中".into());
    }
    if b.ac == Some(false) {
        if let Some(sec) = b.life_secs {
            parts.push(format!("剩余约 {} 分钟", sec / 60));
        }
    }
    if b.ac == Some(true) && b.charging {
        if let Some(sec) = b.full_life_secs {
            parts.push(format!("充满约 {} 分钟", sec / 60));
        }
    }
    parts.push(b.health_text());
    if let Some(c) = b.cycles {
        parts.push(format!("循环 {c} 次"));
    }
    parts.join(" · ")
}

fn kill_selected(state: &mut AppState) {
    let Some(idx) = state.perf_selected else {
        state.notify_info("先选中一行进程");
        return;
    };
    let Some(r) = state.perf_top_rows.get(idx).cloned() else {
        return;
    };
    if r.pid == std::process::id() {
        state.notify_error("不能结束自身进程");
        return;
    }
    state.request_confirm(
        OperationRequest::new(
            "结束进程",
            format!(
                "结束进程 {}（PID {}）？未保存的工作将丢失，此操作不可恢复。",
                r.name, r.pid
            ),
            OperationRisk::Destructive,
            false,
        ),
        "该进程可能有未保存的数据。",
        PendingAction::KillProcess {
            pid: r.pid,
            name: r.name,
            source: PageId::Performance,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_keep_order() {
        let samples = vec![
            perf::Sample {
                cpu: 1.0,
                mem: 2.0,
                down_bps: 3.0,
                up_bps: 4.0,
                disk_read_bps: 5.0,
                disk_write_bps: 6.0,
                disk_ok: true,
            },
            perf::Sample {
                cpu: 7.0,
                mem: 8.0,
                down_bps: 9.0,
                up_bps: 10.0,
                disk_read_bps: 11.0,
                disk_write_bps: 12.0,
                disk_ok: true,
            },
        ];
        let pts = points(&samples, |s| s.cpu);
        assert_eq!(pts.len(), 2);
        assert_eq!(pts[1].y, 7.0);
    }
}
