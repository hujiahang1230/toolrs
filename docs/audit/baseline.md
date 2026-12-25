# 基线审计（plan-2 阶段 0）

> 建立时间：ToolRS 2.0 发布后（`v2.0.0` tag）。目的：固定代码与验证基线，避免把
> “编译成功”误当“功能验收”。未验证事项见 [known-issues.md](known-issues.md)，
> 逐页能力与状态见 [feature-matrix.md](feature-matrix.md)。

## 1. 代码基线

| 项 | 值 |
|---|---|
| 发布基线 | `main` @ `6c06685`（Merge PR #9） |
| 发布 tag | `v2.0.0`（annotated，指向 `6c06685`） |
| 工作分支基线 | `8fc47d3`（PR #9 head；代码树与 `6c06685` 逐字节一致，已核对） |
| 版本 | Cargo `2.0.0`（eframe/egui 0.38.1、egui_plot 0.39.0，Cargo.lock 锁定） |
| 页面数 | 28（`PageId::ALL`，见下表） |

## 2. 验证状态（截至基线建立时）

| 验证层 | 方式 | 结果 |
|---|---|---|
| 格式门禁 | CI `cargo fmt --check`（windows-latest） | 通过 |
| 静态报告 | CI `cargo clippy --all-targets` | 报告制（存量警告不门禁，见 known-issues） |
| 单元测试 | CI `cargo test`（Windows 真机原生运行） | 127 个全绿（基线）；plan-2 增量后 137 个 |
| Release 构建 | CI `cargo build --release` + PE Subsystem=2 校验 | 通过；tag 触发的 Release job 已生成 `toolrs.exe` + `SHA256SUMS` |
| 沙箱交叉编译 | 历史离线 vendor 链（上一轮重构） | 曾验证 check/debug/release；当前沙箱无本地 Rust 工具链（网络仅 github/PyPI），新一轮验证以 CI 为准 |
| **GUI 交互** | **未验证** | 窗口渲染、DPI 缩放、主题切换、剪贴板监听、UAC、关机倒计时等只能在 Windows 桌面真机人工/自动化验收（见 known-issues.md 的验收矩阵待办） |

结论：基线代码处于“编译 + 单元测试 + 发布链路已验证、桌面交互未验证”状态。
plan-2 各阶段新增的纯逻辑（搜索匹配、偏好归一化、风险映射、格式化）均有单测；
新增交互面（Ctrl+K 面板、任务中心、收藏星标）与既有 GUI 行为同样标注为未真机验证。

## 3. 页面清单（28 页，按导航分组）

| 分组 | 页面（PageId key） |
|---|---|
| 总览 | 总览 dashboard |
| 系统 | 系统信息 system、硬件信息 hardware、系统诊断 diagnostics |
| 性能与进程 | 实时性能 performance、进程 processes、服务 services |
| 网络 | 网络 network、网络工具 network_tools |
| 文件 | 文件 files、文件搜索 file_search、磁盘空间分析 disk_usage、重复文件 duplicates、文件解锁 file_unlock、批量改名 batch_rename、截图 screenshot |
| 系统配置 | 注册表 registry、启动项 startup、已安装程序 installed_apps、本地用户 users、Hosts 规则 hosts_rules、隐私清理 privacy、剪贴板历史 clipboard、定时关机 shutdown |
| 工具 | 错误代码 error_code、文本工具 text_tool |
| 帮助与设置 | 帮助 help、设置 settings |

## 4. 架构基线（保持不推倒）

```text
ui (pages/components/theme/shell) → app_state（路由与页面状态）→ services/core
core: settings / task_manager / notification / events / error / logging
platform/windows: ffi（手写 Win32）/ dialogs / clipboard / elevation
tools/*: 纯数据 API（Vec/Result），不依赖 egui
```

已知结构性待办（plan-2 §5.3，本轮未做，避免无验证大搬迁）：
`app_state.rs` 仍为约 2500 行的汇聚状态机；按职责拆分（navigation/task/dialog/page_state）
留待有真机回归手段后渐进进行。
