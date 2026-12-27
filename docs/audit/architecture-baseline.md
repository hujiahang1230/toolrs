# 架构基线盘点（plan-4 第一阶段 A）

> 盘点日期：2026-12-20（UTC）  
> 分支：`arena/e66df736-toolrs`  
> HEAD：`8a5bffa7b63c794f8973e08b8fa73b54f560edf7`  
> 范围：记录基线、规则及分阶段状态迁移，不声称完成六阶段改造。

## 1. 起点与版本差异

- 当前工作树不是干净的 HEAD：存在既有的 tracked 修改和未跟踪文件。本轮仅针对指定状态域做兼容迁移和文档同步，未覆盖或清理这些修改。
- `Cargo.toml` 版本为 `2.0.3`；依赖声明为 `egui/eframe/egui_extras 0.38.1`、`egui_plot 0.39.0`。
- `PageId::ALL` 实际定义 **28** 个页面；分阶段迁移后，`src/app_state.rs` 为 **3,413 行**，另新增 `src/app_state/navigation.rs`（153 行）、`src/app_state/global_ui.rs`（127 行）、`src/app_state/dialog.rs`（191 行）、`src/app_state/task_ui.rs`（162 行）、`src/app_state/dashboard.rs`（55 行）和 `src/app_state/system.rs`（62 行）。
- 本地 `origin/main` 为 `1642899`（Merge PR #21），与 HEAD 不同；当前工作树又包含未提交内容。因此 HEAD、origin/main 和工作树不能混用为一份基线。
- 本次上传只有 `plan-4.md`，没有 ZIP 源码包。无法完成“ZIP ↔ GitHub main ↔ 工作分支”的逐字节比对，相关项保持待验证，不猜测 ZIP 内容。

## 2. 页面与现有架构门禁

28 个页面按 `PageId::ALL` 顺序包括：总览、系统信息、硬件信息、系统诊断、实时性能、进程、服务、网络、网络工具、文件、文件搜索、占用分析、重复查找、文件解锁、批量改名、截图、注册表、启动项、已安装程序、本地用户、Hosts 规则、隐私清理、剪贴板历史、定时关机、错误代码、文本工具、帮助、设置。

现有 `tests/architecture.rs` 有两项文本门禁：

1. UI 直接 `crate::tools::` 只允许现有 14 文件白名单，白名单只减不增；
2. `tools` 不依赖 `egui`/`eframe`/`ui`。

本次未扩大白名单，也未删除任何历史例外。

## 3. UI 页面直连 tools 盘点

以下是当前工作树的直接引用及主要别名调用位置。行号随后续源码修改可能漂移；迁移时应以当前文件为准。纯类型引用也会保留在迁移清单中，不能只删除运行时调用。

| 文件 | 引用类型与具体位置 |
|---|---|
| `src/ui/pages/page_cliphist.rs` | 第 24 行直接调用 `cliphist::clear()`；这是运行时清空操作，不是仅类型引用 |
| `src/ui/pages/page_du.rs` | 第 4 行引入 `du`；第 45 行使用 `du::DirAgg`，第 46 行调用 `du::flatten` |
| `src/ui/pages/page_files.rs` | 第 6 行引入 `filemgr`/`SortKey`；驱动器、地址、目录、图标、属性及操作入口见第 29、153、259、267、299、486–488、515、599、617、622、692、703、720、737、752、803、829、860、1185 行；第 1388 行读 Hosts，第 1409 行读环境变量 |
| `src/ui/pages/page_finder.rs` | 第 35 行调用 `filemgr::home_dir()`；第 153 行在函数参数中使用 `find::FindOut` |
| `src/ui/pages/page_hosts.rs` | 第 5 行引入 `hosts`/`Entry`；第 98 行 `toggle`、第 142 行 `render`、第 143 行 `save_hosts` |
| `src/ui/pages/page_network_tools.rs` | 第 4 行引入 `dns`；第 48、56 行使用 `dns::TYPES` |
| `src/ui/pages/page_performance.rs` | 第 5 行引入 `perf`；第 22–36 行使用 `perf::Sample`，第 97–101 行格式化速率，第 266 行使用 `BatteryInfo`，第 341/350 行构造 `Sample` |
| `src/ui/pages/page_privacy.rs` | 第 5 行引入 `Pv`；第 52、59 行使用 `Pv::ALL` |
| `src/ui/pages/page_rename.rs` | 第 5 行引入 `batchrename`；第 103 行 `status_text`，第 164/166 行 `base_name` |
| `src/ui/pages/page_screenshot.rs` | 第 4 行引入 `filemgr`、`shot`、`shot_edit`；第 11 行引入编辑类型；第 19/152 行使用监视器数据，第 893–1055 行执行导出、PNG/BMP、裁剪、变换和打开路径等调用 |
| `src/ui/pages/page_startup.rs` | 第 5 行引入 `Cat`/`Item`；第 32、88–92、109、136 行使用分类/条目，第 144 行直接调用 `startup::set_enabled` |
| `src/ui/pages/page_texttool.rs` | 第 4 行引入 `Sha256`、`texttool`；第 28/34/79/89 行调用文本工具，第 67 行使用 `Sha256` |
| `src/ui/pages/page_unlock.rs` | 第 5 行引入 `unlock`/`LockerInfo`；第 61/62/103/143 行使用占用类型、状态文本、关键进程常量和 `is_killable` |
| `src/ui/pages/page_users.rs` | 第 5 行引入 `users`；第 63 行 `user_state`，第 148 行 `UserRow`；另有第 163 行直接引用 `platform::windows::ffi::UF_ACCOUNTDISABLE` |

**额外边界例外：** `page_users.rs:163` 直接引用 UI→Platform FFI。该项不属于现有 tools 白名单，必须在后续 UI→Service/Tools 迁移中处理，不能通过文档或扩大豁免视为符合目标边界。

## 4. AppState 及状态域所有权盘

原 `AppState` 有 **218** 个字段。目前共迁出 48 个导航/全局 UI/对话框/任务 UI/总览页/系统页字段，并新增 `navigation`、`global_ui`、`dialog`、`task_ui`、`dashboard`、`system` 聚合字段；当前 `AppState` 为 **176** 个字段，`NavigationState`、`GlobalUiState` 各为 **6** 个字段，`DialogState` 为 **4** 个字段，`TaskUiState` 为 **20** 个字段，`DashboardState` 为 **5** 个字段，`SystemState` 为 **7** 个字段。详细清单见 [app-state-inventory.md](app-state-inventory.md)。

以下按源码注释分组；“生命周期”是迁移时的边界说明，不是已经完成的全部拆分。

| 状态域 | 声明位置 | 字段数 | 当前共享/生命周期备注 |
|---|---:|---:|---|
| 全局/偏好 | 503–525 | 15 | 偏好、任务、navigation/global_ui/dialog/task_ui/dashboard/system 聚合字段、剪贴板等仍在兼容外壳中 |
| 进程 | 528–531 | 4 | processes 页面；任务结果由 app_state 回填 |
| 服务 | 534–538 | 5 | services 页面；任务结果由 app_state 回填 |
| 网络 | 541–549 | 9 | network 页面结果数据；probe_task 已迁入 task_ui |
| 网络工具 | 552–557 | 6 | network tools 页面结果数据；ping_task/dns_task 已迁入 task_ui |
| 注册表 | 560–566 | 7 | registry 页面及输入/确认流程 |
| 文件（哈希/hosts 查看/环境变量） | 569–574 | 6 | files 页面的哈希、Hosts、环境变量标签页 |
| 文件管理器（文件页） | 576–602 | 25 | files 页面结果数据、图标纹理缓存；fm_* task ID 已迁入 task_ui |
| 启动项 / 已安装 | 605–612 | 8 | startup/apps 页面；危险操作经 PendingAction |
| 用户与组 | 615–623 | 9 | users 页面结果数据及输入确认；task ID 和刷新标志已迁入 task_ui |
| 隐私 | 626–627 | 2 | privacy 页面及清理确认 |
| 错误代码 / 文本工具 | 630–636 | 7 | 两个小型页面状态，当前混合在 AppState |
| 剪贴板 | 639–641 | 3 | cliphist 页面及应用监听状态 |
| Hosts 规则 | 644–648 | 5 | hosts 页面及保存脏标记 |
| 定时开关机 | 651–655 | 5 | shutdown 页面及倒计时状态 |
| 文件搜索 | 658–666 | 9 | finder 页面结果数据；find_*_task 已迁入 task_ui |
| 占用分析 | 669–672 | 4 | du 页面结果数据；du_task 已迁入 task_ui |
| 重复查找 | 675–680 | 6 | duplicates 页面结果数据；dup_task 已迁入 task_ui |
| 性能 | 683–691 | 9 | performance 页面采集器和结果；perf_top_task/busy 已迁入 task_ui |
| 截图 | 694–701 | 8 | screenshot 页面结果、纹理和编辑器状态；shot_task 已迁入 task_ui |
| 解锁 | 704–707 | 4 | unlock 页面及占用进程查询 |
| 批量改名 | 710–723 | 14 | rename 页面、计划/撤销栈和执行结果 |
| 硬件 / 诊断 | 726–731 | 6 | hardware/diagnostics 页面结果数据；hardware_task/diag_task 已迁入 task_ui |

### NavigationState（已迁出）

| 字段 | 职责 | 持久化方式 |
|---|---|---|
| `current_page` | 当前页面 | 内存；页面切换由兼容方法记录最近使用 |
| `sidebar_collapsed` | 侧栏收起状态 | 同步 `UserPreferences.sidebar_collapsed` |
| `expanded_nav_group` | 当前展开的导航模块 | 内存 |
| `nav_shortcuts_open` | 快捷入口展开状态 | 内存 |
| `recent_pages` | 最近使用，去重且上限 6 | 同步 `UserPreferences.recent_pages` 的稳定 key |
| `favorite_pages` | 收藏页面 | 同步 `UserPreferences.favorite_pages` 的稳定 key |

### GlobalUiState（已迁出）

| 字段 | 职责 | 兼容入口/生命周期 |
|---|---|---|
| `notifications` | 内存通知历史 | `AppState::notify_*` 委托；任务中心读取 |
| `toast` | 轻提示队列 | 随全局 UI 状态生命周期 |
| `status_message` | 底部状态栏文本 | `AppState::set_status` 委托 |
| `show_command_palette` | 全局搜索窗口开关 | Ctrl+K/header/组件共同使用 |
| `command_query` | 全局搜索输入 | 选择或 Esc 关闭时清空 |
| `command_focus_pending` | 打开后请求输入焦点 | 组件消费后清空 |

### DialogState（已迁出）

| 字段 | 职责 | 兼容入口/生命周期 |
|---|---|---|
| `confirm` | 当前确认请求 | `AppState::request_confirm` 委托；app 负责渲染和关闭 |
| `pending_action` | 待执行操作 | `execute_pending`/`cancel_pending` 保留原执行与清理语义 |
| `input_dialog` | 输入窗口及字段值 | app 渲染；提交、Esc 和取消流程不变 |
| `input_context` | 输入提交上下文 | `handle_input_submit` 消费，取消时清空 |

`ConfirmRequest` 和 `InputDialogState` 的纯状态定义已移入 `DialogState`；UI 组件通过 `pub use` 保留原路径，只负责 egui 绘制，不再让新状态模块依赖 `crate::ui`。

### TaskUiState（已迁出）

| 字段/字段组 | 职责 | 兼容入口/生命周期 |
|---|---|---|
| `show_task_center` | 任务中心窗口开关 | header/footer/task_center 使用 `toggle_task_center`/`close_task_center` |
| 16 个 `*_task` 字段 | 页面 pending task ID | 任务启动、`apply_outcome` 和 panic 清理；`TaskManager` 不移动 |
| `users_refresh_requested`、`group_members_refresh_requested` | 用户/组结果后的刷新请求 | 原 Outcome 分发和 Failed 兜底语义不变 |
| `perf_top_busy` | Top 进程采样结果回调标志 | 原性能采样启动/终态语义不变 |

16 个 pending ID 为：`probe_task`、`ping_task`、`dns_task`、`fm_task`、`fm_search_task`、`fm_hash_task`、`users_task`、`group_members_task`、`find_big_task`、`find_name_task`、`du_task`、`dup_task`、`perf_top_task`、`shot_task`、`hardware_task`、`diag_task`。页面结果数据、loaded/status 字段及 `tasks: Arc<TaskManager>` 不纳入本次迁移。

### DashboardState（已迁出）

| 字段 | 职责 | 兼容入口/生命周期 |
|---|---|---|
| `dash_sys` | 总览系统摘要 | `AppState::refresh_dashboard` 写入，页面读取 |
| `dash_disks` | 总览磁盘摘要 | 同上；磁盘选择由 SystemState 统一管理 |
| `dash_memory` | 内存采集结果 | 失败时保持 `None`，显示“不可用” |
| `dash_uptime` | 系统运行时间 | 同上 |
| `dash_loaded` | 总览数据加载标记 | 首次进入页面时触发原刷新方法 |

磁盘选择不纳入 `DashboardState`，由 `SystemState` 统一管理。

### SystemState（已迁出）

| 字段 | 职责 | 兼容入口/生命周期 |
|---|---|---|
| `sys_rows` | 系统信息表 | `AppState::refresh_system` 写入，系统页读取 |
| `disk_rows` | 磁盘空间表 | 同上；总览页与系统页共用磁盘选择 |
| `who_rows` | 当前账户表 | 同上 |
| `sys_selected` | 系统信息表选择 | 系统页与总览页共同读写 `state.system` |
| `disk_selected` | 磁盘空间表选择 | 系统页与总览页共同读写 `state.system` |
| `who_selected` | 当前账户表选择 | 仅系统页读写 |
| `sys_loaded` | 系统数据加载标记 | 首次进入系统页时触发原刷新方法 |

`AppState::refresh_system` 及既有采集器保留；刷新只更新三表和加载标记，不重置选择。`sys_selected`/`disk_selected` 不再是 `AppState` 或 `DashboardState` 的独立字段，总览页与系统页通过同一份 `state.system` 读写，避免选择状态分裂。

**跨页共享需要优先处理的字段：** 导航字段、`global_ui.*`、`dialog.*`、`task_ui.*`、`dashboard.*`、`system.*` 及 `tasks`；其余第二批页面状态后续拆分。

字段清单采用文本位置扫描，`R/W` 标记是辅助定位，不代替 Rust 所有权/借用分析；迁移前必须用编译器和对应页面回归复核。

## 5. Services 与错误模型现状

| Service | 当前实现 | 与目标差距 |
|---|---|---|
| `network_service` | `pub use` dns/net/netstat/ping/port | 尚无统一输入校验、结构化结果和业务流程 |
| `process_service` | `pub use` perf/ps | 尚无进程身份校验、结束流程和统一错误转换 |
| `storage_service` | 大量 `pub use` batchrename/disk/du/dup/find/hash/unlock | 尚无统一扫描/重复/改名业务模型和执行编排 |
| `system_service` | 大量 `pub use` admin/apps/env/hosts/startup/svc/sysinfo/users/whoami | 尚无业务校验、依赖提示、备份/审计和统一结果模型 |
| `diagnostics_service` | 有真实硬件/诊断聚合逻辑 | 仍直接调用 tools，并引用 FFI 常量；需要继续收敛边界，不能视为纯转发但也未完成统一错误模型 |

`core::error.rs` 已有 `ToolError`/`ToolResult<T>` 和从 String/io::Error 的 compat 转换；底层 tools 仍大量使用 `Result<_, String>`。后续 Service 迁移应保留兼容入口，逐域转换，不一次性机械替换。

## 6. Win32 与 unsafe 盘点

当前 `platform/windows/ffi.rs` 是单文件 FFI 声明入口。文本扫描发现 **36 个文件、308 个匹配 `unsafe {}` 的文本位置**（用于定位，不替代编译器/Clippy 语义审计）：

| 区域 | 文件数 | unsafe 块数 | 主要领域 |
|---|---:|---:|---|
| `src/tools` | 29 | 273 | 进程、注册表、文件、网络、服务、截图、剪贴板、系统信息等 |
| `src/platform/windows` | 3 | 24 | clipboard、dialogs、icons 的 Win32 封装 |
| `src/app_state.rs`、`src/main.rs`、`src/util.rs` | 3 | 10 | 进程 ID/时间、主入口 Mutex/DPI/MessageBox、宽字符/错误工具 |
| `src/core/atomic_write.rs` | 1 | 1 | 原子替换的 Win32 调用 |
| `src/ui`、`src/services` | 0 | 0 | 没有直接 unsafe 块；但存在上述 UI→FFI 常量引用 |

重点迁移文件（不是完整调用链列表）：

- **进程**：`tools/ps.rs`、`tools/perf.rs`、`tools/admin.rs`；需要句柄所有权、PID 复用/进程身份校验。
- **注册表**：`tools/reg.rs`、`apps.rs`、`privacy.rs`、`startup.rs`、`svc.rs`、`sysinfo.rs`、`whoami.rs`；需要 HKEY RAII、备份和权限边界。
- **文件/扫描**：`filemgr.rs`、`scan.rs`、`find.rs`、`dup.rs`、`batchrename.rs`、`disk.rs`；需要句柄/缓冲区/长路径和部分结果语义。
- **网络**：`dns.rs`、`net.rs`、`netstat.rs`、`ping.rs`、`hosts.rs`；需要记录链/缓冲区释放和网络输入校验。
- **服务/账户/启动**：`svc.rs`、`users.rs`、`startup.rs`、`admin.rs`、`apps.rs`、`shutdown.rs`；需要 SC_HANDLE/Token 所有权和危险操作确认。
- **截图/剪贴板/UI 平台**：`shot.rs`、`cliphist.rs`、`platform/windows/clipboard.rs`、`dialogs.rs`、`icons.rs`；需要回调线程、GDI/剪贴板资源和坐标/DPI 真机验收。

完整逐文件 unsafe 块数量可通过以下只读命令复现：

```bash
python3 - <<'PY'
from pathlib import Path
import re
for p in sorted(Path('src').rglob('*.rs')):
    n = len(re.findall(r'\bunsafe\s*\{', p.read_text()))
    if n:
        print(f'{n:3} {p}')
PY
```

## 7. 基线验证结果

| 检查 | 实际结果 |
|---|---|
| `cargo fmt --all -- --check` | **通过**（临时 Rust 1.88.0/rustfmt 工具链） |
| `tests/architecture.rs`（直接 rustc 编译运行） | **2/2 通过** |
| `tests/readme_sync.rs`（直接 rustc 编译运行） | **1/1 通过** |
| `NavigationState` 独立 stub harness | **3/3 通过** |
| `AppState` 导航兼容方法集成 harness | **4/4 通过**（含导航模块测试及偏好同步） |
| `GlobalUiState` + 实际 `NotificationCenter` stub harness | **5/5 通过** |
| `AppState` 全局 UI 兼容方法集成 harness | **1/1 通过**（通知、Toast、状态栏委托） |
| `DialogState` 独立 stub harness | **3/3 通过** |
| `AppState` 对话框兼容方法集成 harness | **1/1 通过**（确认、输入和取消委托） |
| `TaskUiState` 独立 harness | **3/3 通过**（任务中心、16 个 pending ID、结果回调标志） |
| `DashboardState` 独立 harness | **2/2 通过**（默认值及不可用数据语义） |
| `AppState::refresh_dashboard` 集成 harness | **1/1 通过**（采集结果写入 `dashboard` 聚合） |
| `SystemState` 独立 harness | **2/2 通过**（空默认值、行数据与三表选择独立语义） |
| `AppState::refresh_system` mock 集成 harness | **1/1 通过**（采集结果写入 `system` 聚合且刷新保留选择；不是实机系统数据） |
| 系统页/总览页共享选择源码检查 | **通过**：两页均读写 `state.system.sys_selected` 和 `state.system.disk_selected`，无重复选择字段 |
| 状态域字段路径/字段数一致性检查 | **通过**：AppState 176、NavigationState 6、GlobalUiState 6、DialogState 4、TaskUiState 20、DashboardState 5、SystemState 7，初始化 176/176，旧直接访问为 0 |
| `cargo test --locked --offline` | **未运行到项目测试**：本地无 `egui` 索引/缓存，exit 101 |
| `cargo clippy --all-targets --offline` | **未运行到项目检查**：同样因 `egui` 依赖不可用，exit 101 |
| `cargo build --release --locked --offline` | **未完成构建**：同样因 `egui` 依赖不可用，exit 101 |
| 完整 Cargo 构建/检查 | **未完成**：`cargo check --locked` 因 crates.io SSL/TLS 连接失败 exit 101；离线构建缺少 `egui` 索引/缓存 |
| 在线依赖获取 | 前两次 `cargo fetch --locked` 均因 crates.io TLS 连接失败而未获取 `eframe` |
| Windows GUI/DPI/多显示器/UAC/危险操作 | **未验证**；不能由上述源码测试推导通过 |

## 8. 后续交付与回滚

本阶段 A 的交付物是本文件、`docs/architecture.md` 和字段清单。阶段 B 的第一批状态域及第二批首个页面状态 `DashboardState`、`SystemState` 已完成兼容拆分；下一步仅处理其余第二批页面状态，不要同时展开六阶段大改。

回滚方式：`NavigationState`/`GlobalUiState`/`DialogState`/`TaskUiState`/`DashboardState`/`SystemState` 迁移应按状态域回滚，先恢复 UI 的旧字段访问，再删除新模块；保留原 `AppState` 兼容刷新方法，避免一次性影响其他页面。对于本次独立改动，可仅撤销 `system` 聚合接线、两页访问及 `system.rs`，再恢复原系统 7 字段与初始化；文档和既有工作树修改分别回滚，不混用操作。
