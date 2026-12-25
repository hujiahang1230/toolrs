//! 统一任务管理器（plan.md §9）：
//! - 每个任务分配唯一 ID 与取消令牌（`Arc<AtomicBool>`）；
//! - 工作线程只经 mpsc 通道发送进度/结果，禁止直接访问 GUI；
//! - 结果到达时由 App 按“页面 pending 任务 ID”过滤过期结果（旧任务不覆盖新数据）；
//! - 任务历史保留在内存（最近 30 条已结束记录）；
//! - 高资源任务并发上限 2；关闭窗口时取消并等待线程退出。
//!
//! 旧实现（`gui::task::Runner`）的 PostMessage + 代数 gen 机制在此以通道模型重建。

use crate::core::events::{Outcome, TaskEvent, TaskKind};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub type CancelToken = std::sync::Arc<AtomicBool>;

pub const MAX_HEAVY_CONCURRENT: usize = 2;
const MAX_HISTORY: usize = 30;
const REPORT_THROTTLE_MS: u64 = 100; // 进度节流（沿用旧实现 ≤10 次/秒）

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl TaskState {
    pub fn label(self) -> &'static str {
        match self {
            TaskState::Running => "运行中",
            TaskState::Succeeded => "成功",
            TaskState::Failed => "失败",
            TaskState::Cancelled => "已取消",
        }
    }
}

#[derive(Debug, Clone)]
pub struct TaskRecord {
    pub id: u64,
    pub name: String,
    pub kind: TaskKind,
    pub state: TaskState,
    /// 当前阶段文本（进度事件携带）
    pub stage: String,
    pub percent: Option<f32>,
    pub started_at: Instant,
    pub duration: Option<Duration>,
    /// 结束信息（失败原因或结果摘要）
    pub message: String,
}

impl TaskRecord {
    pub fn is_running(&self) -> bool {
        self.state == TaskState::Running
    }

    /// 已用时长：运行中实时计算，已结束取记录的 duration
    pub fn elapsed(&self) -> Duration {
        self.duration.unwrap_or_else(|| self.started_at.elapsed())
    }

    /// 人类可读的已用时长（任务中心展示）
    pub fn elapsed_text(&self) -> String {
        let secs = self.elapsed().as_secs_f64();
        if secs < 60.0 {
            format!("{secs:.1} 秒")
        } else {
            format!("{} 分 {} 秒", (secs / 60.0) as u64, (secs % 60.0) as u64)
        }
    }
}

/// 进度发送端（工作线程持有）：节流后经通道汇报，结束后调用 `finish`
pub struct ProgressTx {
    tx: Sender<TaskEvent>,
    task_id: u64,
    last_report: Mutex<Instant>,
}

impl Clone for ProgressTx {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
            task_id: self.task_id,
            last_report: Mutex::new(
                self.last_report
                    .lock()
                    .map(|g| *g)
                    .unwrap_or_else(|_| Instant::now() - Duration::from_secs(1)),
            ),
        }
    }
}

impl ProgressTx {
    pub fn task_id(&self) -> u64 {
        self.task_id
    }

    /// 汇报进度阶段（100ms 节流；percent 可为 None 表示不确定进度）
    pub fn report(&self, stage: impl Into<String>, percent: Option<f32>) {
        {
            let mut last = match self.last_report.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if last.elapsed() < Duration::from_millis(REPORT_THROTTLE_MS) && percent.is_none() {
                return;
            }
            *last = Instant::now();
        }
        let _ = self.tx.send(TaskEvent::Progress {
            task_id: self.task_id,
            stage: stage.into(),
            percent,
        });
    }

    /// 发出最终结果（工作线程最后调用一次）
    pub fn finish(self, outcome: Outcome) {
        let _ = self.tx.send(TaskEvent::Finished {
            task_id: self.task_id,
            outcome,
        });
    }
}

/// 由 Outcome 推断任务终态与摘要（任务中心展示）
fn outcome_summary(outcome: &Outcome) -> (TaskState, String) {
    match outcome {
        Outcome::Ping(res, cancelled) | Outcome::Port(res, cancelled) => match res {
            Ok(_) if *cancelled => (TaskState::Cancelled, "已取消（保留部分结果）".into()),
            Ok(_) => (TaskState::Succeeded, "完成".into()),
            Err(e) => (TaskState::Failed, e.clone()),
        },
        Outcome::FindBig(res) => match res {
            Ok(out) if out.cancelled => (TaskState::Cancelled, "已取消（部分结果）".into()),
            Ok(_) => (TaskState::Succeeded, "完成".into()),
            Err(e) if e == "已取消" => (TaskState::Cancelled, "已取消".into()),
            Err(e) => (TaskState::Failed, e.clone()),
        },
        Outcome::FindName(res) => match res {
            Ok(out) if out.cancelled => (TaskState::Cancelled, "已取消（部分结果）".into()),
            Ok(_) => (TaskState::Succeeded, "完成".into()),
            Err(e) if e == "已取消" => (TaskState::Cancelled, "已取消".into()),
            Err(e) => (TaskState::Failed, e.clone()),
        },
        Outcome::Du(res) => match res {
            Ok(out) if out.stats.cancelled => (TaskState::Cancelled, "已取消（部分结果）".into()),
            Ok(_) => (TaskState::Succeeded, "完成".into()),
            Err(e) if e == "已取消" => (TaskState::Cancelled, "已取消".into()),
            Err(e) => (TaskState::Failed, e.clone()),
        },
        Outcome::Dup(res) => match res {
            Ok(_) => (TaskState::Succeeded, "完成".into()),
            Err(e) if e == "已取消" => (TaskState::Cancelled, "已取消".into()),
            Err(e) => (TaskState::Failed, e.clone()),
        },
        Outcome::PerfTop(_) => (TaskState::Succeeded, "完成".into()),
        Outcome::Shot(res) => match res {
            Ok(_) => (TaskState::Succeeded, "截图完成".into()),
            Err(e) if e == "已取消" => (TaskState::Cancelled, "已取消".into()),
            Err(e) => (TaskState::Failed, e.clone()),
        },
        Outcome::Diagnostics(_) => (TaskState::Succeeded, "诊断完成".into()),
        Outcome::Hardware(_) => (TaskState::Succeeded, "采集完成".into()),
    }
}

pub struct TaskManager {
    tx: Sender<TaskEvent>,
    rx: Receiver<TaskEvent>,
    next_id: AtomicU64,
    records: Mutex<Vec<TaskRecord>>,
    cancels: Mutex<Vec<(u64, CancelToken)>>,
    workers: Mutex<Vec<JoinHandle<()>>>,
}

impl Default for TaskManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TaskManager {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            tx,
            rx,
            next_id: AtomicU64::new(0),
            records: Mutex::new(Vec::new()),
            cancels: Mutex::new(Vec::new()),
            workers: Mutex::new(Vec::new()),
        }
    }

    /// 当前运行中的高资源任务数
    fn heavy_running(&self) -> usize {
        match self.records.lock() {
            Ok(g) => g
                .iter()
                .filter(|r| r.is_running() && r.kind.is_heavy())
                .count(),
            Err(_) => 0,
        }
    }

    pub fn running_count(&self) -> usize {
        match self.records.lock() {
            Ok(g) => g.iter().filter(|r| r.is_running()).count(),
            Err(_) => 0,
        }
    }

    pub fn is_running(&self, task_id: u64) -> bool {
        match self.records.lock() {
            Ok(g) => g.iter().any(|r| r.id == task_id && r.is_running()),
            Err(_) => false,
        }
    }

    /// 启动任务。返回任务 ID；高资源并发超限时返回 0（不启动）。
    pub fn start<F>(&self, name: impl Into<String>, kind: TaskKind, work: F) -> u64
    where
        F: FnOnce(CancelToken, ProgressTx) + Send + 'static,
    {
        if kind.is_heavy() && self.heavy_running() >= MAX_HEAVY_CONCURRENT {
            return 0;
        }
        let task_id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        let cancel: CancelToken = std::sync::Arc::new(AtomicBool::new(false));
        if let Ok(mut g) = self.cancels.lock() {
            g.push((task_id, cancel.clone()));
        }
        let record = TaskRecord {
            id: task_id,
            name: name.into(),
            kind,
            state: TaskState::Running,
            stage: "已启动".into(),
            percent: None,
            started_at: Instant::now(),
            duration: None,
            message: String::new(),
        };
        if let Ok(mut g) = self.records.lock() {
            g.push(record);
        }
        let tx = ProgressTx {
            tx: self.tx.clone(),
            task_id,
            last_report: Mutex::new(Instant::now() - Duration::from_secs(1)),
        };
        let handle = std::thread::spawn(move || {
            work(cancel, tx);
        });
        if let Ok(mut ws) = self.workers.lock() {
            ws.retain(|h| !h.is_finished());
            ws.push(handle);
        }
        task_id
    }

    /// 取消指定任务（工作线程按检查点协作退出）
    pub fn cancel(&self, task_id: u64) {
        if let Ok(g) = self.cancels.lock() {
            for (id, token) in g.iter() {
                if *id == task_id {
                    token.store(true, Ordering::SeqCst);
                }
            }
        }
        if let Ok(mut g) = self.records.lock() {
            for r in g.iter_mut() {
                if r.id == task_id && r.is_running() {
                    r.stage = "正在取消…".into();
                }
            }
        }
    }

    pub fn cancel_all(&self) {
        if let Ok(g) = self.cancels.lock() {
            for (_, token) in g.iter() {
                token.store(true, Ordering::SeqCst);
            }
        }
    }

    /// UI 线程每帧调用：排空事件通道，更新任务记录，返回全部已完成事件（含结果）。
    /// App 层据任务 ID 与页面 pending 对照过滤过期结果。
    pub fn poll_events(&self) -> Vec<TaskEvent> {
        let mut events = Vec::new();
        loop {
            match self.rx.try_recv() {
                Ok(ev) => events.push(ev),
                Err(_) => break,
            }
        }
        if !events.is_empty() {
            // 更新记录（进度与终态）
            let mut finished: Vec<u64> = Vec::new();
            for ev in &events {
                match ev {
                    TaskEvent::Progress {
                        task_id,
                        stage,
                        percent,
                    } => {
                        if let Ok(mut g) = self.records.lock() {
                            for r in g.iter_mut().filter(|r| r.id == *task_id) {
                                if r.is_running() {
                                    r.stage = stage.clone();
                                    if percent.is_some() {
                                        r.percent = *percent;
                                    }
                                }
                            }
                        }
                    }
                    TaskEvent::Finished { task_id, outcome } => {
                        finished.push(*task_id);
                        let (state, message) = outcome_summary(outcome);
                        if let Ok(mut g) = self.records.lock() {
                            for r in g.iter_mut().filter(|r| r.id == *task_id) {
                                if r.is_running() {
                                    r.state = state;
                                    r.message = message.clone();
                                    r.stage = message.clone();
                                    r.duration = Some(r.started_at.elapsed());
                                }
                            }
                            // 历史裁剪：保留运行中全部 + 最近已结束 MAX_HISTORY 条
                            let finished_count = g.iter().filter(|r| !r.is_running()).count();
                            if finished_count > MAX_HISTORY {
                                let mut remove_left = finished_count - MAX_HISTORY;
                                g.retain(|r| {
                                    if remove_left > 0 && !r.is_running() {
                                        remove_left -= 1;
                                        false
                                    } else {
                                        true
                                    }
                                });
                            }
                        }
                    }
                }
            }
            if !finished.is_empty() {
                if let Ok(mut g) = self.cancels.lock() {
                    g.retain(|(id, _)| !finished.contains(id));
                }
            }
        }
        events
    }

    /// 任务快照（任务中心 UI）：运行中在前，其余按启动时间倒序
    pub fn snapshot(&self) -> Vec<TaskRecord> {
        let mut g = match self.records.lock() {
            Ok(g) => g.clone(),
            Err(_) => return Vec::new(),
        };
        g.sort_by(|a, b| {
            b.is_running()
                .cmp(&a.is_running())
                .then_with(|| b.started_at.cmp(&a.started_at))
        });
        g
    }

    /// 关闭窗口时：取消全部任务并等待线程退出（无法立即取消的系统调用
    /// 由工作线程的检查点尽快返回；这里阻塞等待以避免句柄泄漏）
    pub fn shutdown(&self) {
        self.cancel_all();
        let handles: Vec<JoinHandle<()>> = match self.workers.lock() {
            Ok(mut ws) => ws.drain(..).collect(),
            Err(_) => Vec::new(),
        };
        for h in handles {
            let _ = h.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_text_formats() {
        let mut r = TaskRecord {
            id: 1,
            name: "t".into(),
            kind: TaskKind::Ping,
            state: TaskState::Succeeded,
            stage: String::new(),
            percent: None,
            started_at: Instant::now(),
            duration: Some(Duration::from_millis(1500)),
            message: String::new(),
        };
        assert_eq!(r.elapsed_text(), "1.5 秒");
        r.duration = Some(Duration::from_secs(125));
        assert_eq!(r.elapsed_text(), "2 分 5 秒");
    }
    use crate::core::events::TaskKind;
    use std::sync::atomic::Ordering;

    fn wait_finished(tm: &TaskManager, timeout_ms: u64) -> Vec<TaskEvent> {
        let start = Instant::now();
        let mut all = Vec::new();
        while start.elapsed() < Duration::from_millis(timeout_ms) {
            let evs = tm.poll_events();
            let done = evs.iter().any(|e| matches!(e, TaskEvent::Finished { .. }));
            all.extend(evs);
            if done {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        all
    }

    #[test]
    fn task_lifecycle_and_record() {
        let tm = TaskManager::new();
        let id = tm.start("测试任务", TaskKind::Ping, |_cancel, tx| {
            tx.report("进行中", Some(0.5));
            tx.finish(Outcome::Ping(Ok(vec!["pong".into()]), false));
        });
        assert!(id > 0);
        let evs = wait_finished(&tm, 2000);
        assert!(evs
            .iter()
            .any(|e| matches!(e, TaskEvent::Finished { task_id, .. } if *task_id == id)));
        let snap = tm.snapshot();
        let rec = snap.iter().find(|r| r.id == id).expect("记录存在");
        assert_eq!(rec.state, TaskState::Succeeded);
        assert!(rec.duration.is_some());
    }

    #[test]
    fn cancel_token_reaches_worker() {
        let tm = TaskManager::new();
        let (done_tx, done_rx) = channel();
        let id = tm.start("长任务", TaskKind::Ping, move |cancel, tx| {
            while !cancel.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            let _ = done_tx.send(());
            tx.finish(Outcome::Ping(Ok(vec![]), true));
        });
        std::thread::sleep(Duration::from_millis(30));
        tm.cancel(id);
        let _ = done_rx.recv_timeout(Duration::from_secs(2));
        let evs = wait_finished(&tm, 500);
        assert!(evs.iter().any(|e| matches!(
            e,
            TaskEvent::Finished {
                outcome: Outcome::Ping(_, true),
                ..
            }
        )));
        tm.shutdown();
    }

    #[test]
    fn heavy_concurrency_limit() {
        let tm = TaskManager::new();
        let mut ids = Vec::new();
        for _ in 0..3 {
            ids.push(tm.start("重任务", TaskKind::DiskUsage, |cancel, tx| {
                while !cancel.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                tx.finish(Outcome::Du(Err("已取消".into())));
            }));
        }
        assert!(ids[0] > 0 && ids[1] > 0, "前两个应启动: {ids:?}");
        assert_eq!(ids[2], 0, "第三个高资源任务应被拒绝");
        tm.shutdown();
    }

    #[test]
    fn outcome_failed_state() {
        let (state, msg) = outcome_summary(&Outcome::Du(Err("目录不存在".into())));
        assert_eq!(state, TaskState::Failed);
        assert_eq!(msg, "目录不存在");
    }
}
