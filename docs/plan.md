# plan.md 引用索引

代码注释中多处 `plan.md §x` 指向 ToolRS 2.0 重构方案原文（仓库外文档，未入库）。
为方便溯源，此处汇总各方案的对应文档与落地状态；新引用请直接指向以下文件，不再新增 `plan.md` 引用。

| 方案 | 对应文档 | 状态 |
|---|---|---|
| 2.0 重构（原生 Win32 GUI → eframe/egui 0.38） | [`refactor-2.0-audit.md`](refactor-2.0-audit.md) | 已完成（PR #9，v2.0.0） |
| plan-2：项目分析与优化（设计系统/导航搜索/任务中心/风险模型） | [`audit/baseline.md`](audit/baseline.md)、[`audit/feature-matrix.md`](audit/feature-matrix.md)、[`audit/known-issues.md`](audit/known-issues.md)、[`ui/design-system.md`](ui/design-system.md) | 阶段 0–4 已完成（PR #10）；阶段 5+ 待定 |
| plan-3：优化与新功能（批次 A/B/C） | 本文件下方「plan-3 批次 A 落地记录」 | 批次 A 已实施；B/C 待定 |

## plan-3 批次 A 落地记录

| 项 | 内容 | 落点 |
|---|---|---|
| A1 | README 顶部增加验证状态摘要；新增英文 README；GitHub description/topics | `README.md`、`README.en.md` |
| A2 | 文档同步测试（功能表行数 vs `PageId::ALL`） | `tests/readme_sync.rs` |
| A3 | 任务 panic 兜底（catch_unwind + 终态幂等 + 落日志） | `core/task_manager.rs`、`Outcome::Failed` |
| A4 | 主 panic 钩子同步落日志 | `src/main.rs` |
| A5 | 分层门禁（ui 不直连 tools〔基线白名单〕、tools 不依赖 egui） | `tests/architecture.rs` |
| A6 | 单实例守卫（命名互斥量，`--allow-multi` 跳过） | `src/main.rs`、`platform/windows/ffi.rs` |
| A7 | 偏好原子写（临时文件 + rename，失败回退覆写） | `core/settings.rs` |
| A8 | 仓库清理核查：`.cargo/config.toml` 仅注释、沙箱配置仅经 `build.sh` 显式引用，均不影响普通构建；本文件即 `plan.md` 索引 | 本文件 |
| A9 | GitHub 仓库元数据（description/topics） | GitHub 设置 |

批次 B/C 仍待实施：`app_state` 按所有权拆分、页面状态下沉、`egui_kittest` 快照、
clippy 门禁化、`cargo-deny`、偏好改 RON、`Queued` 任务队列、workspace 拆 crate、无头 CLI、审计落盘与撤销等。
