# ToolRS 2.0 重构阶段 0：源码审查与迁移映射

> 基线：v0.3.0（tag `v0.3.0`，合并提交 `6c847a9`）。本文档是 `plan.md` 阶段 0 的审查输出：
> 先分析、后修改；旧代码在新页面逐页对照验证前不批量删除（`src/gui/` 在新 UI 可编译后才移除）。

## 1. 基线确认

| 项目 | 状态 |
| --- | --- |
| 版本 | `Cargo.toml` v0.1.0（版本号未随 v0.3 发布递增，2.0 统一改为 2.0.0） |
| 依赖 | 零外部依赖；全部 Win32 手工绑定于 `src/ffi.rs`（现 `src/platform/windows/ffi.rs`，布局有编译期断言） |
| 单元测试 | 全仓 `#[test]` 共 109 个，集中在 `src/tools/*.rs` 与少量 `src/gui/mod.rs`（`scale_round`） |
| CI | `.github/workflows/ci.yml`：Windows 真机 `cargo test --release` + Release 构建 + PE Subsystem=2 校验 + tag 发版 |
| 构建 | 沙箱内：`build.sh`（zig cc + `-Zbuild-std` 离线 std）；普通环境：`cargo build --release` |

## 2. 旧架构盘点

```
src/main.rs          入口：PMv2 DPI + 临时清单激活 Common-Controls v6 + comctl32 动态加载 + panic 钩子
src/ffi.rs           全部 Win32 声明与真实值常量（68KB，含布局断言）
src/util.rs          wide/wbuf/last_error/human_size/uptime 等（依赖 ffi::FormatMessageW）
src/png.rs           PNG 编码（截图复用，保留）
src/gui/mod.rs       主窗口/消息循环/导航/页面显隐/WM 命令分发/DPI 重排（37KB）
src/gui/ctl.rs       全部 Win32 控件封装 + 文件对话框 + 剪贴板写入 + TSV/CSV（17KB）
src/gui/dialog.rs    模态多字段输入对话框（自有消息循环）
src/gui/task.rs      后台任务：PostMessageW 回 UI、代数 gen 防过期、ProgressTx 节流
src/gui/page_*.rs    24 个页面（每页一个 HWND 控件树，控件坐标手工布局）
src/tools/*.rs       31 个底层工具模块（纯逻辑 + Win32 调用，无 GUI 依赖）
```

### 2.1 HWND / 消息循环耦合点（迁移重点）

| 耦合点 | 位置 | 2.0 对策 |
| --- | --- | --- |
| 主消息循环、页面显隐（ShowWindow）、`WM_COMMAND` 分发 | `gui/mod.rs` | eframe `App::ui` + `PageId` 路由，页面即时绘制无 HWND |
| ListView/Button/Edit/Combo/Tree 全部控件 | `gui/ctl.rs` | egui 组件与 `egui_extras::TableBuilder` 替代；分页状态保存在 Rust 结构体 |
| 任务进度/结果 `PostMessageW(WM_APP_TASK_DONE/PROGRESS)` + `Box` 裸指针 payload | `gui/task.rs` | `core::task_manager`：mpsc 通道 + 任务 ID + 取消令牌 + 过期结果过滤 |
| 剪贴板 `AddClipboardFormatListener(main)` + `WM_CLIPBOARDUPDATE` | `gui/mod.rs`、`tools/cliphist.rs::on_update` | 独立监听线程（`platform/windows/clipboard.rs`）的隐藏窗口监听，事件经通道回 UI |
| 截图框选覆盖窗口 + 自有消息循环 | `tools/shot.rs::capture_region_interactive` | 保留原生覆盖窗，但在工作线程运行，结果经 TaskManager 回传，egui 不阻塞 |
| 性能页自绘曲线窗口（`WM_PAINT`/双缓冲） | `gui/page_perf.rs` | `egui_plot` 折线替代；采样逻辑 `tools/perf.rs::Collector` 原样复用 |
| 占用分析树形图（TreeView + 自定义绘制） | `gui/page_du.rs` | egui 表格 + 条形占比替代（数据 `tools/du.rs::Analysis` 不变） |
| 文件对话框 `GetOpenFileNameW/GetSaveFileNameW`（`ctl.rs::file_dialog`，含父 HWND 参数） | `gui/ctl.rs` | 移入 `platform/windows/dialogs.rs`（owner 传 0）；UI 只接收路径字符串 |
| 提权置灰（`GetDlgItem` + `EnableWindow`） | `gui/mod.rs::apply_elevation_state` | `core` 的 `OperationRisk` + 服务层权限检查；按钮按 `is_elevated()` 与风险等级启用/置灰 |
| 导出右键菜单（ListView 注册表 + `TrackPopupMenu`） | `gui/ctl.rs::register_lv`、`gui/mod.rs` | egui 表格行右键菜单（复制 TSV / 保存 CSV），`tsv/csv` 纯函数逻辑迁入 `ui/components` |
| DPI 手工重排（设计快照比例缩放、`WM_DPICHANGED`） | `gui/mod.rs`、`main.rs` | winit/egui 原生逐监视器 DPI；截图逻辑在 PMv2 下为物理像素（已审计） |

### 2.2 非 GUI 业务封装（不得随 `gui/` 一并删除）

- `ctl::file_dialog` → `platform/windows/dialogs.rs`
- `ctl::clipboard_set_text` → `platform/windows/clipboard.rs`（保留 `cliphist::mark_own_write` 防循环语义）
- `ctl::tsv` / `ctl::csv` → `ui/components/data_table.rs`（纯函数，原样迁移并继续单测覆盖等价行为）
- `ctl::msgbox/info/error/confirm` → egui 通知中心 + 确认对话框（`core/notification.rs`、`ui/components/confirm_dialog.rs`）
- `gui/dialog::input_dialog` → egui 多字段输入窗口（`ui/components/confirm_dialog.rs` 的 `InputDialog`）
- `tools/log.rs` 的路径脱敏/轮转逻辑保留；`core/logging.rs` 门面转发，避免改动 31 处调用点

## 3. 旧 → 新模块迁移映射

| 旧文件 | 新位置 | 处理方式 |
| --- | --- | --- |
| `main.rs` | `main.rs` | eframe 入口重写；保留 PMv2 设置、panic 钩子（改走日志+MessageBox）、`windows_subsystem` |
| `ffi.rs` | `platform/windows/ffi.rs` | `git mv` 原样保留（含全部布局断言与真实值常量）；`tools`/`util` 的引用路径更新 |
| `util.rs` | `util.rs` | 保留；错误格式化仍经 platform ffi |
| `png.rs` | `png.rs` | 保留并回归（截图 PNG 编码） |
| `gui/mod.rs` | `app.rs` + `ui/shell.rs` + `ui/navigation.rs` + `ui/header.rs` + `ui/footer.rs` | 全面重写：egui 布局与 PageId 路由 |
| `gui/ctl.rs` | `ui/components/` + `platform/windows/dialogs.rs` + `platform/windows/clipboard.rs` | 按 2.2 拆分迁移，禁止整体删除 |
| `gui/dialog.rs` | `ui/components/confirm_dialog.rs` | egui 确认/输入对话框 |
| `gui/task.rs` | `core/task_manager.rs` + `core/events.rs` | 移除 HWND/PostMessage；保留代数防过期思想（任务 ID + 页面 pending 过滤） |
| `gui/page_*.rs` | `ui/pages/*.rs` | 逐页重写界面，复用 `tools/` 业务逻辑（见第 4 节清单） |
| `tools/*.rs`（31 个） | `tools/` | 优先保留原样；仅做 ffi 路径更新与新增 `hardware`/`diagnostics` 数据来源函数 |

## 4. 旧 24 页迁移清单（与 NAV_LABELS 顺序对照）

| # | 旧页面 | 新 PageId | 业务模块（复用） | 迁移要点 |
| --- | --- | --- | --- | --- |
| 0 | 系统 | System | `sysinfo`, `disk`, `whoami` | 三组键值表 → 分组卡片 |
| 1 | 进程 | Process | `ps` | 过滤、按内存排序、结束确认（PID 0 拒绝沿用） |
| 2 | 服务 | Services | `svc` | 过滤、详情、启停（启停需管理员+确认） |
| 3 | 网络 | Network | `net`, `netstat`, `port` | 网卡表+TCP 表+端口探测（任务化） |
| 4 | 注册表 | Registry | `reg` | 路径浏览、双击进入子键、新建 SZ/DWORD、删值确认 |
| 5 | 截图 | Screenshot | `shot`, `png` | 四模式+延迟+光标；预览纹理；保存/复制 |
| 6 | 文件 | Files | `hash`, `hosts`, `env` | SHA-256、hosts 只读查看、环境变量只读 |
| 7 | 启动项 | Startup | `startup`, `tasks`（内部） | 类别筛选、启用/禁用、删除确认；扩展项只读 |
| 8 | 已安装 | InstalledApps | `apps` | 卸载命令确认后启动 |
| 9 | 网络工具 | NetworkTools | `ping`, `dns` | Ping/DNS 任务化、进度与取消 |
| 10 | 文件搜索 | FileSearch | `find`, `scan` | 大文件/按名搜索，取消+进度+汇总计数 |
| 11 | 用户账户 | Users | `users` | 用户/组/成员管理，密码输入不落盘 |
| 12 | 隐私清理 | Privacy | `privacy`, `cliphist` | 先扫描后确认清理，逐项报告 |
| 13 | 帮助 | Help | — | 新帮助中心（分类文档+版本信息） |
| 14 | 错误代码 | ErrorCode | `errcode` | 输入解析、类别、生效 Win32 码 |
| 15 | 文本工具 | TextTools | `texttool`, `hash` | SHA-256/Base64/UUID/密码 |
| 16 | 剪贴板 | Clipboard | `cliphist` | 独立监听线程事件刷新；暂停/清空；双击复制回 |
| 17 | Hosts规则 | Hosts | `hosts` | 启停/增删/分组；保存需管理员+确认 |
| 18 | 定时关机 | Shutdown | `shutdown`, `admin` | 倒计时状态机；触发前启用关机特权；强制模式明示 |
| 19 | 占用分析 | DiskUsage | `du`, `scan` | 任务化扫描；分组表格+占用条；导出 |
| 20 | 重复查找 | Duplicate | `dup`, `scan` | 三级漏斗任务；分组勾选；删除二次确认 |
| 21 | 性能 | Performance | `perf` | 1s 采样（UI 线程定时）、egui_plot 曲线、Top10 任务、电池 |
| 22 | 解锁器 | Unlocker | `unlock`, `ps` | 路径查询占用进程；结束进程确认；系统进程保护沿用 |
| 23 | 批量改名 | BatchRename | `batchrename` | 规则实时预览、冲突分类、两阶段执行、撤销日志（仅内存） |

新增页面（plan.md §12）：`Dashboard` 系统总览、`Hardware` 硬件信息中心、`Diagnostics` 系统诊断中心、`Settings` 设置（外观/常规/权限/日志/关于）。

## 5. 依赖与版本核实结论

- `eframe 0.38.1`（tag `0.38.1`，emilk/egui）、`egui_extras 0.38.1`（同仓库 `crates/egui_extras`）：
  实测存在且同版兼容。
- `egui_plot 0.39.0`（emilk/egui_plot）：其工作区依赖 `egui = 0.38.0`（`>=0.38.0, <0.39`），
  与 eframe 0.38.1 兼容；`egui_plot 0.39.0` 的 crate 本身只依赖 egui/emath/ahash/nohash-hasher。
- `eframe` 新 API（0.38）：`App::ui(&mut self, ui: &mut egui::Ui, frame: &mut Frame)`，
  渲染器经 `NativeOptions.renderer = Renderer::Glow` 选择 Glow；窗口尺寸经
  `ViewportBuilder::with_inner_size/with_min_inner_size`。
- 中文字体：默认字体不含 CJK。启用 eframe `system_fonts` 特性，
  由 `egui_system_font_provider` 在缺字时加载系统字体（Windows 现代系统必备微软雅黑），
  避免在仓库内提交 16MB 级全量 CJK 字体；已知悉与 plan.md 基线特性的差异，
  仅作字体后备扩展，不改变主题与布局设计。
- `serde 1 + derive` 仅用于配置 DTO 与 eframe persistence（RON 已由 eframe 的
  `persistence` 特性带入）；不引入 serde_json。

## 6. 验收与回退

- 每阶段：`cargo fmt --check`、`cargo check`、`cargo test`（Windows 真机在 CI；
  沙箱内以离线交叉 `--no-run` + 纯逻辑测试台回归旧模块）。
- 旧测试不删除：`tools/` 109 个单测随模块原样保留；`scale_round`/`tsv`/`csv` 等
  GUI 侧纯函数行为由新组件测试或既有 tools 测试覆盖。
- 回退基线：tag `v0.3.0` 与分支 `main` 保持不动；2.0 在 `arena/e66df736-toolrs`
  分支上经 PR 合入。
- 真机未验证项（README「未验证标注」将逐项明示）：PDH 计数器、NtQuery 分核、
  电池 IOCTL、Restart Manager、Glow 在不同显卡上的表现、高 DPI 多显示器截图、
  诊断中心 DNS 探测的离线行为。
