# toolrs — Windows 图形界面工具集

使用 **Rust + egui（eframe）** 编写的单文件 GUI 工具软件：绿色免安装、双击即用。
界面由 egui 即时模式直接绘制（左侧分组导航 + 30 个页面），数据操作全部经手写 Win32 绑定
（[`src/platform/windows/ffi.rs`](src/platform/windows/ffi.rs)，结构体布局带编译期断言校验）。

[![CI](https://github.com/hujiahang1230/toolrs/actions/workflows/ci.yml/badge.svg)](https://github.com/hujiahang1230/toolrs/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/hujiahang1230/toolrs?label=release)](https://github.com/hujiahang1230/toolrs/releases)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

```text
版本:   2.0.8（Releases 最新 tag）
依赖:   eframe / egui / egui_extras 0.38.1、egui_plot 0.39.0（Cargo.lock 锁定）
目标:   x86_64 Windows 10/11（UCRT 运行时，PE 子系统 = Windows GUI）
产物:   toolrs.exe（release 约 9.1 MB）
```

**下载最新版**：[GitHub Releases](https://github.com/hujiahang1230/toolrs/releases/latest)（`toolrs.exe` + `SHA256SUMS`，绿色免安装，双击即用）。

> **验证状态摘要**：编译、单元测试与发布链路已在 GitHub Actions（Windows）验证；
> GUI 运行时行为（窗口/DPI/主题/剪贴板监听/UAC 等）尚未在真实 Windows 桌面完整验证，
> 详见「未验证标注」章节与 [`docs/audit/known-issues.md`](docs/audit/known-issues.md)。
> English README: [`README.en.md`](README.en.md)。

## 目录

- [快速开始](#快速开始)
- [界面与功能](#界面与功能)
- [技术亮点](#技术亮点)
- [构建](#构建)
- [项目结构](#项目结构)
- [实现要点](#实现要点)
- [测试](#测试)
- [持续集成（CI）](#持续集成ci)
- [未验证标注（诚实清单）](#未验证标注诚实清单)
- [兼容性与权限](#兼容性与权限)
- [许可证](#许可证)
- [English README](README.en.md)

## 快速开始

1. 在 **Windows 10/11 x64** 上双击 `toolrs.exe` 启动（无控制台窗口，无需安装任何运行库）。
   同一登录会话重复双击只会提示「已在运行」并退出（单实例互斥量）；调试多开可用 `--allow-multi` 启动。
2. 左侧按八个可折叠模块组织导航（总览 / 系统 / 进程和服务 / 网络 / 文件 / 系统配置 / 工具 / 帮助与设置），当前模块自动展开，快捷入口默认收起；
   侧栏收起状态会自动保存；展开时可拖动右侧边框调整宽度（180–420 px）。带「刷新」按钮的页面可随时重新拉取数据。
   导航支持 ☆ 收藏与「最近使用」自动记录，`Ctrl+K` 可全局搜索页面。
3. 标题栏可切换主题（浅色 / 深色 / 跟随系统）、全局搜索（Ctrl+K）与任务中心；
   页脚显示状态消息、后台任务进度与关机倒计时。
4. 涉及写操作（结束进程、停止服务、修改注册表、删除启动项、触发卸载等）会弹出确认框；
   **服务启停、写入 HKLM、结束他人进程** 需以管理员身份运行（标题栏「以管理员运行」经 UAC 重新以管理员身份启动）。

## 界面与功能

主窗口初始尺寸 **1280×820**（可拖动缩放，最小 1000×680）；窗口由 winit 创建，逐监视器 DPI 感知
（跨不同 DPI 显示器拖动自动适配比例，截图四模式为物理像素坐标）；外观由 egui 主题系统
根据「设置」页偏好（浅色 / 深色 / 跟随系统）实时切换。共 **30 个页面**：

| 页面 | 功能 |
|---|---|
| **仪表盘** | 系统摘要（OS 版本、系统运行时长）、内存概览、各磁盘剩余概览、快捷入口；异常时引导到「系统诊断」查看健康评分 |
| **系统** | 系统信息（OS 版本、注册表安装记录）、磁盘空间（文件系统/容量/可用/使用率）、当前账户（用户/SID/权限组）；一键刷新 |
| **硬件中心** | 硬件信息汇总：CPU、内存、主板、显示设备、电池、网络适配器等接口可得项（只读查询）；一键刷新 |
| **系统诊断** | 一键只读诊断：健康评分（0–100，严重项 −15、警告项 −5）+ 逐项检查明细（通过/提示/警告/严重/未知），可导出 HTML 报告；警告阈值（磁盘剩余、内存占用、运行时长）可在设置页调整 |
| **性能** | 实时四图（CPU 总量/分核、内存、网络收发、磁盘读写，60 点曲线）+ 进程 CPU Top10 + 电池健康度；采样随页面开/关，离开即停止；磁盘计数器不可用时优雅降级 |
| **进程** | 全部进程列表（PID/父PID/线程/工作集，按内存排序），支持按名称或 PID 过滤；选中后结束进程（TerminateProcess，带确认框） |
| **服务** | 系统服务列表（服务名/显示名/状态/类型），支持过滤；查询详情、启动、停止（SCM，与 services.msc 行为一致） |
| **网络** | 网卡表（索引/类型/状态/MAC/MTU/IP）、TCP 连接表（协议/地址/状态/PID/进程名）、端口连通性探测（3 秒超时，逐地址显示耗时） |
| **Wi-Fi** | 无线网卡与已保存配置列表、当前连接详情；按点击扫描可用网络，查看 SSID/信号/安全/认证/加密/配置状态，连接已有配置或临时发现开放网络，并可断开当前连接；已保存配置可经管理员二次确认查看文本密码，默认遮罩、仅当前会话、可复制，无明文密码时明确提示；扫描和读取当前连接可能触发精确位置权限提示，ToolRS 不将密码落盘、导出或写日志；复制仅写入系统剪贴板 |
| **网络工具** | Ping（ICMP 回显 ×4，逐次延迟 + 丢包率 + 最短/平均/最长统计，IPv4）；DNS 查询（A / AAAA / CNAME / MX / TXT，`DnsQuery_W` 绕过缓存） |
| **注册表** | 路径输入打开（支持 HKLM / HKCU / HKCR / HKU / HKCC），双击子键进入，支持上级与刷新；值数据按类型完整解析（SZ / DWORD / QWORD / MULTI_SZ / BINARY）；新建字符串值、新建 DWORD 值、删除值（输入对话框） |
| **文件** | 文件管理器（驱动器/快速访问导航、面包屑与地址栏、当前目录过滤与递归搜索（后台任务）、多选与批量操作、四列排序、双击打开、右键复制/移动/重命名/计算 SHA-256/新建文件夹、删除进回收站或强确认彻底删除、属性查看，大目录复制经后台任务不冻结界面，长路径自动 verbatim 直达（std::fs/哈希/属性）、详情/大图标视图（真实大图标）、驱动器容量与选中项预览）；SHA-256 文件校验（选择文件即计算，纯 Rust 实现）；查看 hosts 文件（完整编辑在「Hosts 规则」页）；查看环境变量 |
| **文件搜索** | 大文件扫描（按 MB 阈值，结果按大小降序，双击用资源管理器定位该文件）；按文件名包含关键字搜索（不区分大小写） |
| **磁盘空间分析** | 输入目录逐层展开（逻辑大小 + 云端/无权限标注 + 占比条），可取消 + 进度，结果可导出 |
| **重复文件** | 三级漏斗（大小 → 前 64KB 部分哈希 → 全量 SHA-256）找重复文件；硬链接按 FileId 去重不误报，云端占位不下载；复选框标记 + 每组留一份，删除走回收站（可恢复）并给出残留清单 |
| **文件解锁** | 输入文件/文件夹路径（可多个，`;` 分隔），经 Restart Manager 列出占用进程（名称/PID/类型/服务名/状态/会话），可结束选中或全部（二次确认、自进程与关键进程拒绝）；仅报告 RM 可检测到的占用 |
| **批量改名** | 添加文件/文件夹直属文件，规则（前缀/后缀/查找替换/序号/大小写）实时双列预览；冲突检测（目标已存在、目标重复、非法名、仅大小写、批内互换）；执行经同目录临时名两阶段 `MoveFileExW`，失败逐项回滚报告；撤销日志按逆序反向重命名（仅本次会话） |
| **启动项** | Autoruns 风格统一枚举：注册表 Run/RunOnce（HKCU/HKLM 64 位与 WOW6432Node，含 `RunDisabled`/`RunOnceDisabled` 禁用镜像键共 12 处）、用户/公共启动文件夹（`.disabled` 后缀识别）、计划任务（`System32\Tasks` 中登录/启动触发，UTF-16 XML 解析启用态）、自动启动服务与驱动（`Start ∈ 引导/系统/自动/禁用`）、Chrome/Edge 扩展（只读）；**一键启用/禁用**（注册表值在 Run ↔ RunDisabled 搬移、文件夹改名、任务走 `schtasks`、服务改启动类型）；类别下拉筛选；删除（二次确认） |
| **已安装** | 枚举卸载注册表项（名称/版本/发布者/预估大小/卸载命令，32/64 位视图）；一键启动选中程序的卸载流程 |
| **本地用户** | 本地用户列表（账户/状态/描述）；新建用户、禁用/启用、修改密码、删除账户（`NetUser*`，内置账户保护）；本地组成员管理：查询组成员、加入成员（用户名或 `域\用户名`）、移除成员（`NetLocalGroup*`，需管理员） |
| **Hosts 规则** | 可视化启停（行首 `#`）、新增/删除、分组 `# [group:名称]`；**保留原始行与注释**；保存需管理员（非提权时按钮置灰），成功后 `DnsFlushResolverCache`；失败提示 Defender `HostsFileHijack` 规则拦截排查 |
| **隐私清理** | 10 类痕迹勾选清理：最近文档、运行对话框历史、地址栏、文件打开/保存对话框历史、剪贴板、临时 Internet 文件、系统临时文件、回收站（`SHEmptyRecycleBinW`）、任务栏跳转列表、DNS 缓存（`DnsFlushResolverCache`）；可先「扫描所选」估算条目/体积，清理二次确认后逐项报告结果 |
| **剪贴板历史** | 仅内存历史：50 条 × 4KB 文本，进程退出即消失；自动跳过排除格式（`ExcludeClipboardContentFromMonitorProcessing` → `Clipboard Viewer Ignore` → `CanIncludeInClipboardHistory=0`，固定顺序）；双击复制回剪贴板；「清空剪贴板+历史」离开前彻底清除 |
| **定时关机** | 关机/重启倒计时；**自行每秒计时**，取消 = 停自己的计时器（无系统任务残留）；触发前 `AdjustTokenPrivileges(SeShutdownPrivilege)`；有进行中的扫描任务先询问；默认 `EWX_FORCEIFHUNG`，`EWX_FORCE` 需显式勾选 |
| **截图** | 全屏（多显示器拼接）/ 排除 ToolRS 自身的活动窗口 / 框选区域 / 指定显示器；可设延迟秒数、可选绘制鼠标指针；大图适应/100%缩放与滚动预览；裁剪、90°旋转、水平/垂直翻转、矩形/箭头/文字/画笔/直线/椭圆标注、多步撤销和 6 张会话历史；快速保存到 `Pictures\\ToolRS\\Screenshots`、PNG/BMP 另存、复制带标注图片到剪贴板；`Ctrl+Shift+S`/`PrintScreen` 全屏截图，`1–8` 切换编辑工具，`R`/`Shift+R` 旋转，`H`/`V` 翻转，`Ctrl+S`/`Ctrl+C`/`Ctrl+Z` 保存/复制/撤销（输入框内不触发） |
| **错误代码** | 输入十进制 / `0x` 十六进制错误码；`0x8007xxxx` 自动剥低 16 位按 Win32 查询，NTSTATUS 经 `ntdll!RtlNtStatusToDosError` 转换（**待真机实测**）；常见代码中文小表优先 |
| **文本工具** | 文本 SHA-256（UTF-8）、Base64 编码/解码（手写 RFC 4648，单测覆盖）、UUID v4、密码生成；随机源一律 `BCryptGenRandom` + 拒绝采样（模 256 无偏），密码不落盘、不进日志 |
| **常用指令** | Windows CMD / PowerShell 常用命令速查，支持分类、shell 筛选、搜索与逐条复制；仅参考，不执行命令 |
| **设置** | 主题（浅色/深色/跟随系统）、侧栏收起、状态栏显隐、采样间隔（250–5000ms）、磁盘剩余/内存占用/运行时长警告阈值；偏好可保存到默认 `%LOCALAPPDATA%\ToolRS\prefs.toml` 或自定义完整文件路径（含目录浏览），可恢复默认 |
| **帮助** | 中文功能说明与使用提示 |

### plan-2 增量（阶段 1–4）

- **设计系统**：主题 Token（浅/深语义色 + 间距/圆角梯度，见 `docs/ui/design-system.md`）、
  MetricCard / StatusBadge / Loading·Error 状态视图等统一组件；Toast 与确认框颜色全部取自 Token，不再硬编码。
- **全局搜索**：`Ctrl+K` 命令面板，按名称/分组/关键词搜索 30 页并跳转（Enter 跳首个匹配），可在面板内收藏。
- **收藏与最近使用**：左侧“快捷入口”默认收起，展开后可访问 ☆ 收藏与最近使用（上限 6），均持久化到当前偏好文件；设置页可管理收藏与清空最近使用。
- **任务中心**：页脚任务按钮或标题栏「任务 (n)」打开，统一查看后台任务状态、阶段、进度、已用时间并可取消，下方回看最近通知。
- **风险模型**：操作按 L0 只读 / L1 可恢复 / L2 破坏 / L3 系统关键分级；确认框展示等级徽标，L2/L3 强确认（危险色按钮）。
- **进程详情与 PID 复用防护**：进程页选中行展示名称/PID/父PID/线程/工作集与结束入口；结束进程执行前按当前进程表复核 PID 对应名称，不一致则取消。
- **性能页**：新增「清空图表」，工具栏显示当前采样间隔偏好值。
- 阶段 0 基线文档：`docs/audit/baseline.md`、`feature-matrix.md`、`known-issues.md`。

通用交互约定：

- **长操作在后台线程执行**：由 `core::task_manager` 统一派发（可取消、进度回传、过期任务结果自动丢弃），
  页脚实时显示当前任务阶段（点击打开任务中心查看/取消）；关窗时先收尾后台线程与剪贴板监听。
- **任务中心与全局搜索**：见上「plan-2 增量」；页面切换不取消后台任务，任务中心内的取消为协作式取消（状态显示“正在取消…”直至工作线程退出）。
- **结果导出**：任意列表 **右键** → 复制为 TSV / 另存为 CSV（UTF-8 BOM，Excel 友好）——
  数据表组件一次开发，全部列表页受益。
- **确认与通知**：危险操作弹确认框（L0–L3 四级风险，L2/L3 强确认带等级徽标与危险色按钮，Esc 取消）；普通反馈通过右下角通知（toast）提示，不打断操作。
- **提权按需**：进程保持 `asInvoker`；标题栏「以管理员运行」经 UAC `runas` 重启；
  需要管理员的按钮（服务启停 / 用户增删改 / Hosts 保存）在非提权状态下置灰。
- **运行日志**：`%TEMP%\toolrs\log.txt`，1MB 轮转；报错同步写日志；
  不记录剪贴板内容 / 密码 / hosts 内容，路径中的用户名脱敏为 `C:\Users\*`。
- 所有错误以通知（toast）+ 日志呈现；主线程 panic 弹错误对话框并写日志，后台任务 panic 转为失败通知并写日志。

## 技术亮点

- **egui 分层架构**：`core`（设置/任务/通知/事件）、`platform/windows`（FFI/对话框/剪贴板/提权）、
  `services`（系统/进程/网络/存储门面 + 诊断服务）、`ui`（主题/组件/30 页）、`app_state` 状态机；
  数据层 `tools/*` 保持纯数据 API，与界面解耦。
- **手写 Win32 绑定**：`NMHDR` / `LVITEMW` / `OPENFILENAMEW` 等结构体带 `const` 断言防止布局漂移；
  全部系统调用仍经这层绑定，不依赖 windows crate。
- **真·GUI 子系统**：eframe 在 Windows 目标默认链接为 GUI 子系统，CI 构建后校验
  PE 头 `Subsystem = 2 (WINDOWS)`——双击不弹黑窗，崩溃转 MessageBox。
- **自研 PNG 编码器**（[`src/png.rs`](src/png.rs)）：RFC1950/1951 —— LZ77（3 字节哈希链）
  + 定长 Huffman，CRC-32 / Adler-32 手写；已用 Python `zlib` 独立验证逐字节一致。
- **离线交叉编译**：在无 crates.io / rustup 访问的环境中，用 PyPI 工具链 +
  GitHub vendor 源完成 `-Zbuild-std` 全量构建（细节见 [`docs/sandbox-build.md`](docs/sandbox-build.md)）。
- **任务健壮性**：后台任务以 `catch_unwind` 兜底 + 统一 `Failed` 终态与 `finish` 幂等
  （工作线程 panic 不再让任务永久 Running、UI 空转）；退出时 3 秒超时收尾；
  主线程 panic 钩子弹窗与落日志，工作线程 panic 只落日志并由任务管理器收敛。
- **防双开与偏好安全**：命名互斥量单实例守卫（`--allow-multi` 可跳过）；
  偏好文件原子写（临时文件 + rename，失败回退覆写），强杀不留半截配置。
- **门禁测试**：`tests/readme_sync.rs`（README 功能表与页面数同步）、
  `tests/architecture.rs`（UI 不直连 tools、tools 不依赖 egui）在 CI 中作为普通测试运行，漂移即红。

## 构建

### 在普通环境构建

在具备常规 Rust 工具链（rustc ≥ 1.95，egui 0.38 的 MSRV）的环境中：

```bash
# GNU 目标（需 mingw-w64 链接器在 PATH 中）
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu

# 或 MSVC 目标（Windows 上装 MSVC Build Tools 后）
cargo build --release --target x86_64-pc-windows-msvc
```

依赖版本由 `Cargo.lock` 锁定（eframe/egui 0.38.1、egui_plot 0.39.0）；首次构建需能访问 crates.io，
或先 `cargo vendor` 并配置离线源。

### 一键构建（本仓库沙箱）

```bash
source /home/user/toolchain/env.sh   # 提供 cargo/rustc/zig 与离线依赖环境
./build.sh
# → target/x86_64-pc-windows-gnu/release/toolrs.exe
```

`build.sh` 会在 `/tmp/vendor-egui-config.toml` 存在时自动带上它与 `--offline`。

### 完整构建命令

`build.sh` 实际执行的命令（沙箱要素缺一不可）：

```bash
source /home/user/toolchain/env.sh
cargo build --release \
    --config sandbox.config.toml \
    --config /tmp/vendor-egui-config.toml --offline \
    --target .cargo/x86_64-pc-windows-gnu.json \
    -Zbuild-std=std,panic_abort \
    -Zjson-target-spec
```

### 沙箱构建环境

无 crates.io / rustup 访问的沙箱中，可用 PyPI 工具链 + GitHub vendor 源做 `-Zbuild-std`
离线交叉编译（Zig 链接器、UCRT 定制 target spec、桩导入库等全部细节见
[`docs/sandbox-build.md`](docs/sandbox-build.md)；一键命令见上文 `build.sh` 小节）。
普通环境不受影响：`cargo build --release` 即可，勿使用沙箱脚本。

## 项目结构

```text
toolrs/
├── Cargo.toml               # egui/eframe 0.38.1 + egui_plot 0.39.0 + serde（版本以文件内为准）
├── Cargo.lock               # 依赖版本锁定（CI 与离线构建共用）
├── build.sh                 # 沙箱一键交叉编译（自动检测 egui vendor 配置）
├── sandbox.config.toml      # 沙箱专用链接配置（不影响普通环境）
├── .cargo/
│   ├── config.toml          # 交叉编译配置说明（沙箱部分见 sandbox.config.toml）
│   └── x86_64-pc-windows-gnu.json   # UCRT 定制 target spec
├── docs/
│   ├── refactor-2.0-audit.md       # 2.0 重构审计（耦合点与迁移清单）
│   ├── audit/                      # plan-2 阶段 0：baseline / feature-matrix / known-issues
│   ├── ui/design-system.md         # 设计系统：Token 与组件规范
│   ├── plan.md                     # 历史 plan.md 引用索引（plan-2/plan-3 对照）
│   └── sandbox-build.md            # 沙箱离线交叉构建环境说明（自 README 迁出）
├── tests/
│   ├── readme_sync.rs              # 文档同步门禁：README 功能表行数 vs PageId::ALL
│   └── architecture.rs             # 分层门禁：ui 不直连 tools、tools 不依赖 egui
└── src/
    ├── main.rs              # eframe 入口：panic→MessageBox、DPI 感知、NativeOptions
    ├── app.rs               # ToolApp：主题应用、事件轮询、shell 分发、退出确认
    ├── app_state.rs         # 全局状态机：30 页状态、任务派发、确认/输入流、导出
    ├── png.rs               # 纯 Rust PNG 编码器 (zlib + DEFLATE 定长 Huffman + LZ77)
    ├── util.rs              # 宽字符串/错误/时间/大小/IPv6 工具
    ├── core/                # 基础设施：error / events / settings / task_manager / notification / logging
    ├── platform/windows/    # 平台层：ffi（手写 Win32 绑定+布局断言）/ dialogs / clipboard / elevation
    ├── services/            # 服务门面：system / process / network / storage + diagnostics_service
    ├── ui/
    │   ├── theme/           # 浅/深 Palette 语义 Token + 间距/圆角/尺寸常量
    │   ├── components/      # card / metric_card / status_badge / state_views / data_table / task_center / command_palette / toast 等
    │   ├── pages/           # 30 个页面
    │   └── navigation.rs / header.rs / footer.rs / shell.rs
    └── tools/               # 数据层: collect/query/kill/set_value 等纯数据 API
        ├── sysinfo.rs  disk.rs   env.rs    whoami.rs  hosts.rs
        ├── ps.rs       svc.rs    net.rs    netstat.rs port.rs
        ├── reg.rs      hash.rs   shot.rs   shot_edit.rs   startup.rs apps.rs
        ├── ping.rs     dns.rs    find.rs    tasks.rs  browsext.rs
        ├── users.rs    privacy.rs
        └── mod.rs
```

分层约定：`tools/*` 只产出数据（`Vec` / `Result`），不打印、不弹窗；`services/*` 做门面聚合；
`ui/*` 负责绘制与交互，经 `app_state` 与 `core` 衔接；Win32 调用统一走 `platform/windows/ffi.rs`。

## 实现要点

- **进程 / 服务 / 网络数据**：`CreateToolhelp32Snapshot`（进程快照）、服务控制管理器
  (SCM)、`GetAdaptersAddresses`（网卡与 IP）、`GetTcpTable2` / `GetTcp6Table2`
  （TCP 表，PID 经进程快照交叉查询进程名），全部以数据结构返回、由页面填充数据表。
- **截图**：`CreateDIBSection`（top-down 32bpp）+ `BitBlt`，坐标支持负值（虚拟屏幕）；
  活动窗口优先 `DwmGetWindowAttribute` 可见边界 + `PrintWindow(PW_RENDERFULLCONTENT)`，并排除 ToolRS 自身进程；
  交互框选为顶层 `WS_POPUP` 覆盖窗口（冻结画面 + 拖拽 + `SetCapture` + ESC 取消）；
  编辑器在 `tools/shot_edit.rs` 中完成像素变换、标注合成与撤销，文字通过 Windows GDI 渲染；
  预览经 egui 纹理（`TextureHandle`）等比缩放显示，保存/复制前统一合成标注。
- **PNG 编码**：自研 RFC1950/1951 —— LZ77（3 字节哈希链，32KB 窗口）+ 定长 Huffman；
  典型桌面截图压缩至原始数据的约 1%。
- **注册表**：`RegOpenKeyExW(KEY_WOW64_64KEY)` 统一 64 位视图；
  SZ / DWORD / QWORD / MULTI_SZ / BINARY 数据按类型渲染为可读文本。
- **Ping / DNS / 文件搜索**：`IcmpCreateFile` + `IcmpSendEcho`（超时 1 秒 ×4，
  解析 `ICMP_ECHO_REPLY` 得往返时延并统计丢包）；`DnsQuery_W(DNS_QUERY_BYPASS_CACHE)`
  遍历 `DNS_RECORDW` 链表按类型解码（A/AAAA 点分与压缩 IPv6、TXT 分段、MX 优先级）；
  `FindFirstFileW` / `FindNextFileW` 迭代栈式目录遍历（跳过 reparse point，
  限制扫描条目与深度），大文件结果按大小降序。
- **启动项（Autoruns 风格）**：`RegEnumValueW` 枚举 Run/RunOnce 及其
  `*Disabled` 镜像键（HKCU/HKLM/HKLM-WOW6432Node × Run/RunOnce × 启用/禁用 = 12 键）；
  启用/禁用把值在两键间**原类型搬移**（`RegSetValueExW` + `RegDeleteValueW`）；
  启动文件夹项以 `.disabled` 后缀实现停用（收集时还原显示）；
  计划任务遍历 `System32\Tasks`（深度限制 + 仅登录/启动触发），启用态取
  `<Settings>` 段内 `<Enabled>false</Enabled>`（UTF-16 BOM 解码），开关与删除走
  `schtasks.exe`（`CREATE_NO_WINDOW` + 退出码判成败）；
  服务仅列启动类型为自动/禁用者，经 `ChangeServiceConfigW` 切换
  （`SERVICE_NO_CHANGE` 保持其余配置）；浏览器扩展解析 `manifest.json`
  （手写 JSON 转义与 `_locales` 回退），启/删引导至浏览器内管理。
- **隐私清理**：注册表类（RecentDocs 含子键值、RunMRU、TypedPaths、ComDlg32 双键）
  逐值 `RegDeleteValueW`；文件类（INetCache、%TEMP%、跳转列表目录）递归删内容保留目录
  并统计被占用跳过数；回收站走 `SHEmptyRecycleBinW(SHERB_NOCONFIRMATION|NOPROGRESSUI|NOSOUND)`
  并区分空/需管理员 HRESULT；剪贴板 `Open/Empty/CloseClipboard`；
  DNS 调 `DnsFlushResolverCache`（mingw `dnsapi.def` 未收录旧名 `DnsFlushCache`）。
- **本地用户与组**：`NetUserEnum/NetLocalGroupEnum`（level 1/3，`ERROR_MORE_DATA`
  续传循环 + `NetApiBufferFree`）；创建/改密/启停走 `NetUserSetInfo`
  （1003/1008 级）；成员增删用 level 3 `domainandname`；错误码映射为中文提示
  （5=需管理员、2224=已存在、2245=组已存在…）。
- **已安装程序**：卸载项遍历三个 `Uninstall` 根键（含 WOW6432Node），
  删除/卸载分别走 `RegDeleteValueW`/`DeleteFileW` 与 `ShellExecuteW` 启动卸载命令。
- **确认与输入**：危险操作经 `confirm_dialog` 组件按风险分级确认（Esc 取消）；
  注册表新建值等输入场景用 `input_dialog` 多字段对话框（Enter 提交），均在主窗口内以 egui 窗口呈现。

## 测试

```bash
# 交叉编译测试程序（产物为 .exe，需在 Windows 上运行）：
cargo test --release --target .cargo/x86_64-pc-windows-gnu.json \
    -Zbuild-std=std,panic_abort -Zjson-target-spec
```

单元测试共 **154 个**（151 个 `src/` 内单测 + `tests/` 下 3 个集成门禁测试；CI 在 Windows 真机执行全绿），覆盖：

- **PNG/DEFLATE**（7 个）：CRC-32、Adler-32 已知答案；块结构校验；
  deflate↔自研解码器往返（伪随机 / 重复文本 / 0~65536 字节边界）；
  完整 PNG「编码→解码→filter→像素」往返。
- **SHA-256**（4 个，FIPS 180-4 已知答案）：空串、`"abc"`、一百万个 `a`、
  55/56/63/64/65 字节分块边界。
- **日期换算**（3 个）：Unix 纪元、`2023-11-14 22:13:20`、闰日 `2024-02-29`。
- **网络格式化**（3 个）：MIB DWORD→IPv4、端口字节序、IPv6 `::` 压缩边界。
- **展示格式化**（3 个）：字节大小、运行时长、UTF-16 宽字符串往返。
- **启动项**（2 个）：注册表 `Run ↔ RunDisabled` 后缀往返（含幂等）、
  文件 `.disabled` 后缀往返。
- **计划任务**（3 个）：`<Settings>` 内 `Enabled` 判定（触发器上的同名节点
  不算数）、登录/启动触发器识别、任务文件 UTF-16 LE/BE 与 UTF-8 解码。
- **浏览器扩展**（2 个）：`manifest.json` 名称/版本提取（含转义）、
  语义化版本排序选最高版。
- **本地用户**（2 个）：账户 flags→状态文本、NetAPI 错误码中文映射。
- **工具与页面逻辑**（60+ 个）：Base64 RFC4648 已知答案与往返/拒绝、UUID v4 版本位与变体位、
  拒绝采样无偏性、密码字符集约束；文件通配符匹配、云占位属性判定、`\\?\` 前缀剥离；
  Hosts 解析/渲染往返与启停、分组继承；排除格式固定顺序（含"存在但读不出→排除"）、
  历史 50 条上限与去重；日志路径用户名脱敏与 1MB 轮转阈值、日期换算；
  定时关机标志位（默认 FORCEIFHUNG / FORCE 需明示）、倒计时饱和、`mm:ss`；
  错误码输入解析、HRESULT 低 16 位剥离、类别判定；TSV/CSV 转义。
- **2.0 核心层**：设置阈值钳制与偏好 TOML 子集往返、通知中心保留策略、
  任务管理器过期结果丢弃、诊断健康评分与阈值判定、AppState 路由小测。
- **plan-2 增量**（10 个）：风险等级映射（L0–L3/强确认判定）、ToolError 分类变体展示文本、
  导航键持久化归一化（去重/上限）、页面 key 唯一往返、全局搜索匹配排序、
  最近/收藏与偏好同步、任务已用时长格式化、主题语义 Token、性能历史清空。
- **plan-3 批次 A**（6 个）：任务 panic 兜底收敛（`Failed` 终态）、`finish` 幂等、
  偏好原子写往返与覆盖；集成门禁测试：README 功能表与页面数同步、
  分层约束（UI 不直连 tools〔基线白名单〕、tools 不依赖 egui）。

本沙箱无法直接运行 Windows exe；完整 `cargo check --tests` 交叉编译需先恢复 crates.io 依赖，
当前独立 harness 和文档/架构测试不能替代完整项目检查，运行结果以 CI 真机为准；
PNG 编码器另经 Python `zlib` 交叉验证（6 幅测试图：纯色/渐变/UI/噪声/重复/1920×1080
桌面模拟，解压后像素与源数据逐字节一致）。

## 持续集成（CI）

`.github/workflows/ci.yml`（零第三方 Action 依赖，仅 `actions/checkout` + `actions/upload-artifact`）：

1. **test**（`windows-latest`，GNU 工具链原生）：`cargo fmt --check` 门禁 → `cargo clippy --all-targets`
   报告输出（存量警告不门禁）→ `cargo test` 在真机运行全部单元测试（含 `tests/` 文档同步与分层门禁测试）。
2. **build**（依赖 test）：`cargo build --release` → PowerShell 校验 PE 头
   `e_lfanew → OptionalHeader.Subsystem == 2 (GUI)` → 生成 `SHA256SUMS` → 上传 artifact（exe + SHA256SUMS + Cargo.lock）。
3. **release**：推送 `v*` tag 时创建 GitHub Release 并附 `toolrs.exe` + `SHA256SUMS`。

普通环境（无沙箱）构建即 `cargo build --release` 即可；沙箱构建走
`sandbox.config.toml` + `./build.sh`（见上文[构建](#构建)）。

## 未验证标注（诚实清单）

以下项**未在真机交互执行过**，按"未验证即标注"原则列在此处，由 CI / 首次 Windows 运行补验：

- **egui 界面运行时行为**：窗口渲染、逐监视器 DPI、浅/深/跟随系统主题切换、侧栏收起与偏好恢复、
  退出确认流程 —— CI 只跑单元测试与构建（无 GUI 自动化交互），沙箱交叉构建的 exe 也不能在沙箱运行，
  均待 Windows 桌面实测。
- **Wi-Fi / Native WLAN**：完整项目构建、使用真实 Windows standard library 的完整模块编译及真机扫描/连接/断开仍待执行；C SDK x64/x86 布局探针、Rust 主机断言和临时 shim 的真实 `wlan.rs` x64/x86 类型检查已通过，但不代表完整 ABI 或真机验收。
- **NTSTATUS 错误码路径**：`ntdll!RtlNtStatusToDosError` 经 `GetProcAddress` 动态解析，
  单测只覆盖参数剥离逻辑，文本输出待 Windows 实测。
- **沙箱桩导入库**：`libsynchronization.a` / 空 `libpthread.a` 仅用于沙箱交叉链接通过，
  不进入仓库；CI 原生构建使用系统真库。
- **提权/关机/剪贴板监听的运行时行为**：`runas` 重启、`ExitWindowsExW` 触发、
  `AddClipboardFormatListener` 回调均只能在 Windows 验证。
- **Defender `HostsFileHijack`**：仅按规则名提示排查路径，未复现拦截场景。
- **v0.3 新页运行时行为**：磁盘分析占比条自绘、`SHFileOperationW` 回收站删除、
  性能页的 `NtQuerySystemInformation(8)` 分核读取、PDH `PhysicalDisk` 磁盘计数器、
  电池 `IOCTL_BATTERY_QUERY_INFORMATION` 健康度 —— 均只能在 Windows 真机验证；
  失败时页面降级显示「不可用」，不影响其他指标（纯计算逻辑已单测）。
- **文件解锁页（Restart Manager）**：`RmRegisterResources` 对各类占用方式（文件锁/映射/管道等）
  的报告完整性、目录路径注册行为均待 Windows 实测；页面已按「RM 未报告 ≠ 绝对无人占用」措辞。
- **批量改名的两阶段执行**：`MoveFileExW` 经同目录临时名处理互换/仅大小写改名、
  失败回滚与撤销逆序恢复的行为待 Windows 实测（纯变换与冲突逻辑已单测）。

- **plan-2 增量交互**：Ctrl+K 命令面板的焦点/键盘行为、任务中心窗口、导航收藏星标、
  Dashboard 指标卡在不同 DPI/窄窗口下的布局 —— 未真机交互验证（纯逻辑部分：搜索匹配、key 往返、
  偏好归一化、风险映射、已用时长格式化已单测）。
- **沙箱依赖与完整构建**：临时 Rust/Zig 工具链可执行独立检查，但 crates.io 依赖尚未恢复；
  完整 `cargo fmt/check/test` 和 Windows Release 验证仍需依赖恢复或 GitHub Actions Windows CI。

- **plan-3 批次 A 新增项**：单实例互斥守卫（双开提示，`--allow-multi` 跳过）、任务 panic 兜底后的
  任务中心收敛表现、偏好原子写在强杀下的恢复 —— 待 Windows 真机验证
  （panic 兜底与原子写的纯逻辑路径已有单测；分层/文档同步门禁在 CI 中以测试形式运行）。

## 兼容性与权限

- **系统要求**：Windows 10/11 x64（UCRT 内置；使用了 `GetTickCount64`、`RtlGetVersion`、
  `GetAdaptersAddresses`、`DwmGetWindowAttribute` 等 Vista+ API；winit/egui 需要 Win10 级窗口能力）。
- **运行形态**：PE 子系统 = Windows GUI，双击直接运行，无控制台窗口；
  内部错误经通知与日志呈现，主线程 panic 转 MessageBox，后台任务 panic 转失败通知。
- **需要管理员权限**的操作：启动/停止服务、写入 HKLM 等受保护注册表位置、
  结束他人拥有的进程、写入 Hosts、新增/删除本地用户。
  程序本身 **不常驻提权**（保持 `asInvoker`，双击不弹 UAC）；上述操作在非提权时
  按钮置灰，可通过标题栏「以管理员运行」经 UAC 重启后再操作（重启前提示未保存状态将丢失）。
- **单实例**：同一登录会话内重复双击只会提示「已在运行」并退出（命名互斥量随进程存活，进程崩溃后自动失效）；
  确需多开使用 `toolrs.exe --allow-multi`。与剪贴板历史的「仅内存」策略叠加，双开的竞态面已收敛。

## 许可证

MIT
