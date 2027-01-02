# ToolRS 架构边界与迁移规则

> 本文档对应 plan-4 第一阶段 A：先建立可执行的边界规则和基线，再逐域迁移。
> 文档中的“目标规则”不代表当前代码已经全部满足；当前例外见
> [架构基线盘点](audit/architecture-baseline.md)。

## 1. 依赖方向

目标依赖方向只能单向：

```text
UI (shell / pages / components / theme)
        │
        ▼
Application / AppState（兼容外壳，按状态域渐进迁移）
        │
        ▼
Services（参数校验、业务规则、流程编排、结果聚合）
        │
        ▼
Tools（文件、进程、注册表、网络、服务、磁盘等数据操作）
        │
        ▼
Platform / Windows（FFI 声明、unsafe 封装、资源生命周期）
```

`Core`（错误、事件、设置、通知、日志、任务管理）是横切能力，不反向依赖 UI、Services 或具体 Win32 调用。

约束：

1. UI 不直接引用 `platform::windows::ffi` 或原始 Win32 类型；通过 Service/AppState 入口访问业务能力。
2. `tools` 不依赖 `egui`、`eframe`、`ui` 或 `platform` 的业务封装；只返回纯数据、标准 Rust 结果和领域错误。
3. Services 不直接绘制 UI、打开对话框，也不在纯转发层中制造无业务价值的 API。
4. Platform 不反向依赖 Services、Tools 或 UI；安全封装只暴露明确所有权的 Rust API。
5. 新增模块必须有真实调用者、职责和测试；不得仅添加 `pub use` 作为“服务化”手段。

## 2. 当前兼容外壳与迁移顺序

`AppState` 目前同时保存导航、全局 UI、确认/输入请求、任务句柄和 29 个页面的状态，并直接引入部分 tools/UI 类型。这是历史现状，不是 target architecture 的既成事实。

迁移采用“兼容外壳 + 按职责迁移”：

1. 先定义状态结构、默认值和所有权边界。
2. 再迁移初始化、读取和写入位置。
3. 保留旧入口/字段兼容层，待所有调用点迁移后再删除。
4. 每个状态域独立运行可用的格式、单测和页面回归；不一次性搬迁整个 `AppState`。
5. `PageId` 的稳定 key、设置文件格式和用户偏好必须保持兼容读取。

当前迁移进度：第一批 `NavigationState`、`GlobalUiState`、`DialogState`、`TaskUiState` 及第二批页面状态 `DashboardState`、`SystemState` 已完成拆分。导航、通知、Toast、状态栏消息、全局命令面板、确认/输入对话框、任务中心、页面 pending task ID、总览采集结果和系统页采集结果已迁入各自状态域，原有 `AppState` 刷新方法保留为兼容入口。下一步处理其余第二批页面状态。

建议顺序：

| 顺序 | 状态域/业务域 | 兼容要求 |
|---|---|---|
| 1 | `NavigationState` | 已完成；当前页面、收藏、最近使用、侧栏状态；持久化 key 不变 |
| 2 | `GlobalUiState` | 已完成；通知、Toast、状态栏和命令面板行为不变 |
| 3 | `DialogState` | 已完成；确认/输入请求状态和行为不变 |
| 4 | `TaskUiState` | 已完成；任务中心开关、任务 ID、取消和终态事件语义不变 |
| 5 | `DashboardState` | 已完成；总览采集结果与加载标记迁移，不保存跨页选择副本 |
| 6 | `SystemState` | 已完成；系统/磁盘/账户数据和三表选择迁移，系统页与总览页共用 `state.system` 的选择 |
| 7 | 其余第二批页面状态 | 按页面逐域迁移，结果数据与 pending ID 保持对应 |
| 8 | 网络/进程等完整业务域及文件管理器、截图等复杂页面域 | UI → Service → Tools 调用链一起迁移，先补回归手段 |

每次迁移都应更新本文件以及 [架构基线盘点](audit/architecture-baseline.md)，记录旧入口、新入口和兼容层状态。

## 3. 状态所有权规则

- **持久化偏好**：`UserPreferences` 及其稳定 key 由 `core::settings` 管理；UI 状态不直接写磁盘。
- **导航状态**：当前页、展开分组、快捷入口开关、最近/收藏列表；只有明确声明的字段进入 `UserPreferences`。
- **总览页状态（`DashboardState`）**：系统摘要、磁盘摘要、内存、运行时间和加载标记；采集仍由 `AppState::refresh_dashboard` 完成，不保存 `sys_selected`/`disk_selected` 的副本。
- **系统页状态（`SystemState`）**：系统、磁盘和账户三表、三表选择及加载标记；采集仍由 `AppState::refresh_system` 完成。`sys_selected`/`disk_selected` 由 `state.system` 统一拥有，总览页与系统页读写同一份选择，刷新数据也保留选择。
- **全局 UI 状态**：状态栏消息、Toast、通知和命令面板；生命周期随应用/UI 窗口。任务中心开关和页面 pending task ID 由 `TaskUiState` 管理。
- **对话框状态（`DialogState`）**：确认请求、待执行动作、输入框及输入上下文；纯状态类型由该模块定义，UI 组件通过 `pub use` 保留原路径；确认后必须清理或按现有流程完成。
- **任务状态**：`TaskManager` 拥有任务记录、取消令牌和工作线程；`TaskUiState` 保存页面待消费的任务 ID 和结果回调标志，不复制任务执行状态。
- **页面状态**：每个页面域独立结构，默认只在对应页面及 `AppState` 的任务结果消费路径中访问。
- **平台资源**：剪贴板 watcher、Receiver、纹理、截图编辑状态等必须明确生命周期，不能靠全局字段隐式共享。

## 4. Services 与错误模型

Service 输入/输出应使用结构体，不让 UI 解析字符串拼接结果。底层错误在 Service 边界转换为 `ToolError`/`ToolResult<T>` 或明确的领域错误；保留可诊断上下文，但 UI 只展示用户可理解的文本。

当前 `core::error.rs` 已提供 `ToolError`、`ToolResult<T>` 和 `From<String>` compat 入口，但底层 tools 仍大量使用 `Result<_, String>`。迁移时应：

- 先在 Service 边界转换，不强制一次性改写所有 tools；
- 保留 `Message`、`Win32`、`PermissionDenied`、`NotFound`、`InvalidInput`、`Unsupported`、`Cancelled` 的分类；
- 不把原始调试堆栈或敏感数据直接送到普通日志/UI；
- 只在有真实业务规则时增加 Service 方法，保留现有 re-export 作为过渡兼容层。

## 5. Win32 与 unsafe 边界

`platform/windows/ffi.rs` 是当前统一 FFI 声明入口。目标按 API 领域拆分为 process、registry、filesystem、network、service、system 等模块，并保留统一导出兼容层。

资源封装要求：

- HANDLE、HKEY、服务句柄、剪贴板等资源有明确所有者，异常路径也能释放；
- 原始指针、缓冲区长度、结构体布局和调用约定检查放在底层封装；
- 上层 API 不向 tools 暴露原始指针和裸句柄；
- 每个 unsafe 块必须有 `// SAFETY:` 说明：调用前提、指针有效性、资源所有权、线程约束；
- 新 unsafe 不得绕过现有安全封装；不确定 API 时先核对 Windows SDK/依赖源码，不得编造。

当前基线仍有大量 unsafe 分布在 `tools` 中，见 [基线盘点](audit/architecture-baseline.md#6-win32-与-unsafe-盘点)。这是后续 PR-06 的迁移对象，不是本次状态拆分所声称的已修复项。

## 6. 安全与数据约束

- 不伪造 CPU、GPU、SMART、事件日志等系统数据；不可获取时明确显示“不可用/未获取”。
- 删除、注册表修改、服务操作、账户权限修改等危险操作保留风险说明、具体对象确认、结果记录及适当恢复机制。
- 审计/日志字段采用白名单，不记录密码、完整剪贴板内容、认证令牌等敏感数据。
- 不在用户真实系统上首次验证 destructive 操作；优先使用虚拟机快照、测试账户和临时目录。

## 7. 验收与复查

每个子任务完成后执行可用命令：

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets
cargo build --release
```

架构门禁目前由 `tests/architecture.rs` 检查：

- UI 直接 `crate::tools::` 引用只能在既有白名单内，白名单只减不增；
- `tools` 不依赖 egui/eframe/ui。

当前另有 UI→FFI 的例外（`page_users.rs`），应在对应迁移 PR 中修复，不能通过扩大白名单掩盖。完整构建、Windows GUI、DPI/多显示器、UAC 和危险操作仍需 Windows CI/真机验证；文档盘点不能替代这些验收。

详细事实和未完成项见 [架构基线盘点](audit/architecture-baseline.md) 与 [AppState 字段清单](audit/app-state-inventory.md)。
