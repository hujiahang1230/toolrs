//! task — 长操作三件套 (2.1): 工作线程 + 可取消 + 进度
//!
//! 约定:
//! - 工作线程禁止碰任何 HWND; 结果经 `PostMessageW(WM_APP_TASK_DONE)` 回 UI 线程,
//!   payload 用 `Box` 经 LPARAM 传递 (接收方负责 `Box::from_raw`)。
//! - 代数 ID (`gen`): 每次 `start` 自增; 页面切换/新任务时旧代结果直接丢弃。
//! - 取消: `Arc<AtomicBool>`, 工作线程按固定条数/间隔检查。
//! - 进度: `ProgressTx::report` 节流 ≤10 次/秒, 避免消息风暴。
//! - 防重入: `start` 自动取消上一任务并禁用触发按钮; 关窗 `shutdown` 先停线程。

use super::ctl;
use crate::ffi;
use crate::tools::find;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub type Cancel = Arc<AtomicBool>;

/// 任务结果 (经 WM_APP_TASK_DONE 传回)
pub struct Done {
    pub gen: u64,
    pub outcome: Outcome,
}

/// 任务进度 (经 WM_APP_TASK_PROGRESS 传回)
pub struct Progress {
    pub gen: u64,
    pub text: String,
}

/// 首批迁移的长操作 (2.1): Ping / 端口探测 / 文件搜索
pub enum Outcome {
    Ping(Result<Vec<String>, String>, bool /*cancelled*/),
    Port(Result<Vec<String>, String>, bool),
    FindBig(Result<find::FindOut, String>),
    FindName(Result<find::FindOut, String>),
    Du(Result<crate::tools::du::Analysis, String>),
    Dup(Result<crate::tools::dup::DupOut, String>),
    Perf(Vec<crate::tools::perf::TopRow>),
}

/// 进度发送端 (工作线程持有): 100ms 节流
pub struct ProgressTx {
    main: isize,
    gen: u64,
    last: Mutex<Instant>,
}

impl ProgressTx {
    /// 任务完成: 把结果发回 UI 线程 (工作线程最后调用)
    pub fn finish(self, outcome: Outcome) {
        Runner::post_done(self.main, self.gen, outcome);
    }

    pub fn report(&self, text: impl Into<String>) {
        let text = text.into();
        {
            let mut last = match self.last.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if last.elapsed() < Duration::from_millis(100) {
                return;
            }
            *last = Instant::now();
        }
        let payload = Box::new(Progress { gen: self.gen, text });
        let raw = Box::into_raw(payload) as isize;
        unsafe {
            if ffi::PostMessageW(self.main, ffi::WM_APP_TASK_PROGRESS, self.gen as usize, raw) == 0 {
                let _ = Box::from_raw(raw as *mut Progress); // 窗口已销毁: 回收
            }
        }
    }
}

pub struct Runner {
    main: isize,
    gen: AtomicU64,
    cancel: Mutex<Option<Cancel>>,
    workers: Mutex<Vec<JoinHandle<()>>>,
    btn: Mutex<Option<isize>>,
    status: Mutex<Option<isize>>,
    running: AtomicBool,
}

impl Runner {
    pub fn new(main: isize) -> Self {
        Self {
            main,
            gen: AtomicU64::new(0),
            cancel: Mutex::new(None),
            workers: Mutex::new(Vec::new()),
            btn: Mutex::new(None),
            status: Mutex::new(None),
            running: AtomicBool::new(false),
        }
    }

    /// 绑定侧边栏状态标签 (App 创建后调用)
    pub fn bind_status(&self, hwnd: isize) {
        if let Ok(mut g) = self.status.lock() {
            *g = Some(hwnd);
        }
    }

    pub fn set_status(&self, text: &str) {
        let h = self.status.lock().ok().and_then(|g| *g);
        if let Some(h) = h {
            ctl::set_text(&h, text);
        }
    }

    fn restore_btn(&self) {
        let b = self.btn.lock().ok().and_then(|mut g| g.take());
        if let Some(b) = b {
            ctl::enable(b, true);
        }
    }

    /// 当前代是否仍有效 (结果到达时由 App 调用; 非当前代 → 丢弃)
    pub fn claim(&self, gen: u64) -> bool {
        gen == self.gen.load(Ordering::SeqCst)
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// 启动任务: 取消旧任务 → 代数+1 → 禁用 btn → 置状态 → spawn
    pub fn start<F>(&self, btn: isize, status_text: &str, f: F) -> u64
    where
        F: FnOnce(Cancel, ProgressTx) + Send + 'static,
    {
        // 防重入: 旧线程 detach (结果靠代数丢弃), 旗标置位让它尽快退出
        if let Ok(mut g) = self.cancel.lock() {
            if let Some(c) = g.take() {
                c.store(true, Ordering::SeqCst);
            }
        }
        let gen = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
        let cancel: Cancel = Arc::new(AtomicBool::new(false));
        if let Ok(mut g) = self.cancel.lock() {
            *g = Some(cancel.clone());
        }
        if btn != 0 {
            if let Ok(mut b) = self.btn.lock() {
                *b = Some(btn);
            }
            ctl::enable(btn, false);
        }
        self.set_status(status_text);
        self.running.store(true, Ordering::SeqCst);

        let tx = ProgressTx {
            main: self.main,
            gen,
            last: Mutex::new(Instant::now() - Duration::from_secs(1)), // 首次进度立即可发
        };
        let main = self.main;
        let handle = std::thread::spawn(move || {
            f(cancel, tx);
            // 结果统一由任务内部经 post_done 发出; 线程收尾:
            let _ = main;
        });
        if let Ok(mut ws) = self.workers.lock() {
            ws.push(handle);
            // 清理已结束句柄 (JoinHandle::is_finished)
            ws.retain(|h| !h.is_finished()); // 已结束的直接回收 (drop = detach)
        }
        gen
    }

    /// 发送任务结果 (工作线程调用; 失败即窗口已销毁)
    pub fn post_done(main: isize, gen: u64, outcome: Outcome) {
        let payload = Box::new(Done { gen, outcome });
        let raw = Box::into_raw(payload) as isize;
        unsafe {
            if ffi::PostMessageW(main, ffi::WM_APP_TASK_DONE, gen as usize, raw) == 0 {
                let _ = Box::from_raw(raw as *mut Done);
            }
        }
    }

    /// 仅取消 (结果仍接收 — 例如 Ping 的部分结果有价值)
    pub fn cancel(&self) {
        if let Ok(g) = self.cancel.lock() {
            if let Some(c) = g.as_ref() {
                c.store(true, Ordering::SeqCst);
            }
        }
        self.set_status("正在取消…");
    }

    /// 页面切换: 取消 + 丢弃旧结果 + 恢复按钮 + 状态复位
    pub fn invalidate(&self) {
        if let Ok(g) = self.cancel.lock() {
            if let Some(c) = g.as_ref() {
                c.store(true, Ordering::SeqCst);
            }
        }
        self.gen.fetch_add(1, Ordering::SeqCst); // 旧 gen 结果全部失效
        self.running.store(false, Ordering::SeqCst);
        self.restore_btn();
        self.set_status("");
    }

    /// 结果到达 (gen 匹配): 恢复按钮 + 清状态 (页面可随后覆盖自己的标签)
    pub fn finish(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.restore_btn();
        self.set_status("");
    }

    /// 窗口关闭: 取消并等待全部线程退出 (WM_DESTROY)
    pub fn shutdown(&self) {
        if let Ok(g) = self.cancel.lock() {
            if let Some(c) = g.as_ref() {
                c.store(true, Ordering::SeqCst);
            }
        }
        let handles: Vec<_> = match self.workers.lock() {
            Ok(mut ws) => ws.drain(..).collect(),
            Err(_) => Vec::new(),
        };
        for h in handles {
            let _ = h.join();
        }
    }

    /// UI 线程收到 WM_APP_TASK_PROGRESS
    pub fn on_progress(&self, p: Box<Progress>) {
        if self.claim(p.gen) {
            self.set_status(&p.text);
        }
    }
}
