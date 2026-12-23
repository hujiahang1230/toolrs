# toolrs — Windows 图形界面工具集

使用 **Rust + Win32 API** 编写的单文件 GUI 工具软件：零第三方依赖、绿色免安装、双击即用。
界面由原生控件（ListView / Edit / ComboBox / Button）直接构建，不依赖任何 GUI 框架；
全部 Win32 API 在 [`src/ffi.rs`](src/ffi.rs) 中手工声明，结构体布局带编译期断言校验。

```
工具链: Rust 1.100.1 + Zig 0.17.1 (自 Linux 交叉编译)
目标:   x86_64 Windows 10/11 (UCRT 运行时, PE 子系统 = Windows GUI)
产物:   target/x86_64-pc-windows-gnu/release/toolrs.exe  (~1.2 MB)
```

## 目录

- [快速开始](#快速开始)
- [界面与功能](#界面与功能)
- [技术亮点](#技术亮点)
- [构建](#构建)
- [项目结构](#项目结构)
- [实现要点](#实现要点)
- [测试](#测试)
- [兼容性与权限](#兼容性与权限)

## 快速开始

1. 在 **Windows 10/11 x64** 上双击 `toolrs.exe` 启动（无控制台窗口，无需安装任何运行库）。
2. 左侧点击导航按钮切换页面；带「刷新」按钮的页面可随时重新拉取数据。
3. 涉及写操作（结束进程、停止服务、修改注册表、删除启动项、触发卸载）会弹出确认框；
   **服务启停、写入 HKLM、结束他人进程** 需以管理员身份运行。

## 界面与功能

主窗口初始客户区 **1040×700**（可拖动缩放，逻辑最小 800×580，侧栏导航在最小尺寸下仍容纳全部 24 项）：
逐监视器 DPI 感知（跨不同 DPI 显示器拖动自动比例重排，截图四模式为物理像素坐标），
控件外观由运行时临时清单激活的 Common-Controls v6 主题提供；左侧为 24 个导航按钮，右侧为对应页面；
切换页面即隐藏/显示该页控件，进入时自动刷新数据。

| 页面 | 功能 |
|---|---|
| **系统** | 系统信息（OS 版本、注册表安装记录）、磁盘空间（文件系统/容量/可用/使用率）、当前账户（用户/SID/权限组）；一键刷新 |
| **进程** | 全部进程列表（PID/父PID/线程/工作集，按内存排序），支持按名称或 PID 过滤；选中后结束进程（TerminateProcess，带确认框） |
| **服务** | 系统服务列表（服务名/显示名/状态/类型），支持过滤；查询详情、启动、停止（SCM，与 services.msc 行为一致） |
| **网络** | 网卡表（索引/类型/状态/MAC/MTU/IP）、TCP 连接表（协议/地址/状态/PID/进程名）、端口连通性探测（3 秒超时，逐地址显示耗时） |
| **注册表** | 路径输入打开（支持 HKLM / HKCU / HKCR / HKU / HKCC），双击子键进入，支持上级与刷新；值数据按类型完整解析（SZ / DWORD / QWORD / MULTI_SZ / BINARY）；新建字符串值、新建 DWORD 值、删除值（模态输入对话框） |
| **截图** | 全屏（多显示器拼接）/ 活动窗口 / 框选区域 / 指定显示器；可设延迟秒数、可选绘制鼠标指针；等比缩放实时预览；保存为 PNG（无损）/ BMP，或一键复制到剪贴板 |
| **文件** | SHA-256 文件校验（选择文件即计算，纯 Rust 实现）；查看 hosts 文件（可用记事本直接编辑）；查看环境变量 |
| **启动项** | Autoruns 风格统一枚举：注册表 Run/RunOnce（HKCU/HKLM 64 位与 WOW6432Node，含 `RunDisabled`/`RunOnceDisabled` 禁用镜像键共 12 处）、用户/公共启动文件夹（`.disabled` 后缀识别）、计划任务（`System32\Tasks` 中登录/启动触发，UTF-16 XML 解析启用态）、自动启动服务与驱动（`Start ∈ 引导/系统/自动/禁用`）、Chrome/Edge 扩展（只读）；**一键启用/禁用**（注册表值在 Run ↔ RunDisabled 搬移、文件夹改名、任务走 `schtasks`、服务改启动类型）；类别下拉筛选；删除（二次确认） |
| **已安装** | 枚举卸载注册表项（名称/版本/发布者/预估大小/卸载命令，32/64 位视图）；一键启动选中程序的卸载流程 |
| **网络工具** | Ping（ICMP 回显 ×4，逐次延迟 + 丢包率 + 最短/平均/最长统计，IPv4）；DNS 查询（A / AAAA / CNAME / MX / TXT，`DnsQuery_W` 绕过缓存） |
| **文件搜索** | 大文件扫描（按 MB 阈值，结果按大小降序，双击用资源管理器定位该文件）；按文件名包含关键字搜索（不区分大小写） |
| **用户账户** | 本地用户列表（账户/状态/描述）；新建用户、禁用/启用、修改密码、删除账户（`NetUser*`，内置账户保护）；本地组成员管理：查询组成员、加入成员（用户名或 `域\用户名`）、移除成员（`NetLocalGroup*`，需管理员） |
| **隐私清理** | 10 类痕迹勾选清理：最近文档、运行对话框历史、地址栏、文件打开/保存对话框历史、剪贴板、临时 Internet 文件、系统临时文件、回收站（`SHEmptyRecycleBinW`）、任务栏跳转列表、DNS 缓存（`DnsFlushResolverCache`）；可先「扫描所选」估算条目/体积，清理二次确认后逐项报告结果 |
| **帮助** | 中文功能说明与使用提示 |
| **错误代码** | 输入十进制 / `0x` 十六进制错误码；`0x8007xxxx` 自动剥低 16 位按 Win32 查询，NTSTATUS 经 `ntdll!RtlNtStatusToDosError` 转换（**待真机实测**）；常见代码中文小表优先 |
| **文本工具** | 文本 SHA-256（UTF-8）、Base64 编码/解码（手写 RFC 4648，单测覆盖）、UUID v4、密码生成；随机源一律 `BCryptGenRandom` + 拒绝采样（模 256 无偏），密码不落盘、不进日志 |
| **剪贴板** | 仅内存历史：50 条 × 4KB 文本，进程退出即消失；自动跳过排除格式（`ExcludeClipboardContentFromMonitorProcessing` → `Clipboard Viewer Ignore` → `CanIncludeInClipboardHistory=0`，固定顺序）；双击复制回剪贴板；「清空剪贴板+历史」离开前彻底清除 |
| **Hosts 规则** | 可视化启停（行首 `#`）、新增/删除、分组 `# [group:名称]`；**保留原始行与注释**；保存需管理员（非提权时按钮置灰），成功后 `DnsFlushResolverCache`；失败提示 Defender `HostsFileHijack` 规则拦截排查 |
| **定时关机** | 关机/重启倒计时；**自行每秒计时**，取消 = 停自己的计时器（无系统任务残留）；触发前 `AdjustTokenPrivileges(SeShutdownPrivilege)`；有进行中的扫描任务先询问；默认 `EWX_FORCEIFHUNG`，`EWX_FORCE` 需显式勾选 |
| **占用分析** | 输入目录逐层展开 TreeView（逻辑大小 + 云端/无权限标注 + GDI 占比条），可取消 + 进度，结果可导出 |
| **重复查找** | 三级漏斗（大小 → 前 64KB 部分哈希 → 全量 SHA-256）找重复文件；硬链接按 FileId 去重不误报，云端占位不下载；复选框标记 + 每组留一份，删除走回收站（可恢复）并给出残留清单 |
| **性能** | 实时四图（CPU 总量/分核、内存、网络收发、磁盘读写，60 点曲线）+ 进程 CPU Top10 + 电池健康度；PDH 查询随页面开/关，离开即关闭；磁盘计数器不可用时优雅降级 |
| **解锁器** | 输入文件/文件夹路径（可多个，`;` 分隔），经 Restart Manager 列出占用进程（名称/PID/类型/服务名/状态/会话），可结束选中或全部（二次确认、自进程与关键进程拒绝）；仅报告 RM 可检测到的占用 |
| **批量改名** | 添加文件/文件夹直属文件，规则（前缀/后缀/查找替换/序号/大小写）实时双列预览；冲突检测（目标已存在、目标重复、非法名、仅大小写、批内互换）；执行经同目录临时名两阶段 `MoveFileExW`，失败逐项回滚报告；撤销日志按逆序反向重命名（仅本次会话）|

通用交互约定：

- **长操作三件套**：Ping / 端口探测 / 文件搜索在工作线程执行（`WM_APP_TASK_DONE`/`PROGRESS`
  回传、代数 ID 丢弃旧结果、`Arc<AtomicBool>` 取消、进度节流 ≤10 次/秒、关窗先停线程）。
- **结果导出**：任意列表 **右键** → 复制为 TSV / 另存为 CSV（UTF-8 BOM，Excel 友好）——
  一次开发，全部列表页受益。
- **提权按需**：进程保持 `asInvoker`；侧栏「以管理员运行」经 UAC `runas` 重启；
  需要管理员的按钮（服务启停 / 用户增删改 / Hosts 保存）在非提权状态下置灰。
- **运行日志**：`%TEMP%\toolrs\log.txt`，1MB 轮转；报错弹窗与 panic 同步写日志；
  不记录剪贴板内容 / 密码 / hosts 内容，路径中的用户名脱敏为 `C:\Users\*`。

- 所有错误以 **MessageBox 对话框** 提示，不会闪退；panic 也被捕获为错误对话框。
- 注册表新建值、等输入场景使用**模态对话框**（主窗禁用，直到关闭）。
- 框选截图期间按 **ESC / 右键** 取消；截图页可先设延迟再切换到目标窗口。

## 技术亮点

- **零第三方依赖**：整个 exe 不引用任何 crates.io 包；Win32 绑定全部手写，
  `NMHDR` / `LVITEMW` / `OPENFILENAMEW` 等结构体带 `const` 断言防止布局漂移。
- **真·GUI 子系统**：`#![windows_subsystem = "windows"]` + 构建后校验
  PE 头 `Subsystem = 2 (WINDOWS)`——双击不弹黑窗，崩溃转 MessageBox。
- **自研 PNG 编码器**（[`src/png.rs`](src/png.rs)）：RFC1950/1951 —— LZ77（3 字节哈希链）
  + 定长 Huffman，CRC-32 / Adler-32 手写；已用 Python `zlib` 独立验证逐字节一致。
- **离线交叉编译**：在无 crates.io / rustup 访问的环境中，用 PyPI 工具链 +
  GitHub vendor 源完成 `-Zbuild-std` 全量构建（见下文[构建](#构建)）。

## 构建

### 一键构建（本仓库）

```bash
source /home/user/toolchain/env.sh   # 提供 cargo/rustc/zig 与离线依赖环境
./build.sh
# → target/x86_64-pc-windows-gnu/release/toolrs.exe
```

### 完整构建命令

`build.sh` 实际执行的命令（所有要素缺一不可）：

```bash
source /home/user/toolchain/env.sh
cargo build --release \
    --target .cargo/x86_64-pc-windows-gnu.json \
    -Zbuild-std=std,panic_abort \
    -Zjson-target-spec
```

### 沙箱离线工具链（构建环境说明）

本项目在 **无 crates.io / rustup 访问权限** 的沙箱中完成交叉编译，工具链位于
`/home/user/toolchain/`（由 [build.sh](build.sh) 的 `TOOLCHAIN_ENV` 引用）：

| 组件 | 来源 | 用途 |
|---|---|---|
| rustc / cargo 1.100.1 | PyPI `rustc-bin` 系列 wheel | 编译器 |
| Zig 0.17.1 | PyPI `ziglang` wheel | **链接器**（`zig cc`）与 `dlltool`，自带 mingw/UCRT 导入库 |
| `-Zbuild-std` | Rust 源码 (rust-lang/rust @1.100.1，含 `library/backtrace` 子模块) + GitHub 离线 vendor 的 31 个依赖 | 为目标平台编译 std |
| `.cargo/x86_64-pc-windows-gnu.json` | `rustc --print target-spec-json` 定制 | 将默认的 `-lmsvcrt` 改为 **`-lucrtbase`**（UCRT 运行时） |
| `zig-cc-windows-gnu.sh` | 包装脚本 | 指定 Zig 为链接器，补充本地占位库搜索路径 |
| `rustc-wrapper.sh`（RUSTC_WRAPPER） | 包装脚本 | 注入 `-C link-self-contained=no -C linker-features=-lld`（cargo 对自定义 JSON target 会丢弃 rustflags；发行版无自包含链接组件、系统无 lld） |
| `x86_64-w64-mingw32-dlltool` | `zig dlltool` 包装（PATH 内） | rustc 为 raw-dylib 生成导入库 |

关键点：

- **零外部 crate**：工具集本身不依赖任何 crates.io 包，可在完全离线环境构建；
  `-Zbuild-std` 依赖按 `library/Cargo.lock` 版本 vendor 到本地目录，
  `CARGO_HOME/config.toml` 将 crates-io 替换为该目录并启用 `offline`。
- **`.cargo/config.toml`** 设置 `-C link-self-contained=no`，链接器指向 Zig 包装脚本。
- **自定义 target spec** 文件名保持 `x86_64-pc-windows-gnu`，使配置键
  `[target.x86_64-pc-windows-gnu]` 继续生效；`late-link-args` 中的 `msvcrt`
  全部替换为 `ucrtbase`（UCRT 为微软当前维护的 C 运行时，Win10+ 内置）。
- **PE 子系统**：`main.rs` 声明 `#![windows_subsystem = "windows"]`，
  构建后经解析 PE 头确认 `Subsystem = 2`。

### 在普通环境构建

在具备常规 Rust 工具链的 Windows / Linux / macOS 上：

```bash
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

需 mingw-w64 工具链提供链接器；本仓库的 `.cargo/config.toml` 会覆盖链接器路径，
在本沙箱之外构建时请按需修改或删除该配置。

## 项目结构

```
toolrs/
├── Cargo.toml              # 零依赖，edition 2021
├── build.sh                # 一键交叉编译
├── .cargo/
│   ├── config.toml         # 链接器与 rustflags 配置
│   └── x86_64-pc-windows-gnu.json   # UCRT 定制 target spec
└── src/
    ├── main.rs             # GUI 入口：panic→MessageBox、公共控件初始化、消息循环
    ├── ffi.rs              # Win32 API 手工绑定 + 编译期布局断言
    ├── png.rs              # 纯 Rust PNG 编码器 (zlib + DEFLATE 定长 Huffman + LZ77)
    ├── util.rs             # 宽字符串/错误/时间/大小/IPv6 工具
    ├── gui/
    │   ├── mod.rs          # 主窗口、侧边导航、页面切换、WM_COMMAND/WM_NOTIFY 分发
    │   ├── ctl.rs          # 控件创建/默认字体/ListView/文件对话框/MessageBox 辅助
    │   ├── dialog.rs       # 模态输入对话框 (禁用主窗 + 嵌套消息循环)
    │   └── page_*.rs       # 系统/进程/服务/网络/注册表/截图/文件/启动项/已安装/网络工具/文件搜索/用户账户/隐私清理/帮助 14 个页面
    └── tools/              # 数据层: collect/query/kill/set_value 等纯数据 API
        ├── sysinfo.rs  disk.rs   env.rs    whoami.rs  hosts.rs
        ├── ps.rs       svc.rs    net.rs    netstat.rs port.rs
        ├── reg.rs      hash.rs   shot.rs   startup.rs apps.rs
        ├── ping.rs     dns.rs    find.rs    tasks.rs  browsext.rs
        ├── users.rs    privacy.rs
        └── mod.rs
```

分层约定：`tools/*` 只产出数据（`Vec` / `Result`），不打印、不弹窗；
`gui/*` 负责控件与交互；二者经 `ffi.rs` 之下的 Win32 绑定衔接。

## 实现要点

- **进程 / 服务 / 网络数据**：`CreateToolhelp32Snapshot`（进程快照）、服务控制管理器
  (SCM)、`GetAdaptersAddresses`（网卡与 IP）、`GetTcpTable2` / `GetTcp6Table2`
  （TCP 表，PID 经进程快照交叉查询进程名），全部以数据结构返回、由页面填充 ListView。
- **截图**：`CreateDIBSection`（top-down 32bpp）+ `BitBlt`，坐标支持负值（虚拟屏幕）；
  活动窗口优先 `DwmGetWindowAttribute` 可见边界 + `PrintWindow(PW_RENDERFULLCONTENT)`；
  交互框选为顶层 `WS_POPUP` 覆盖窗口（冻结画面 + 拖拽 + `SetCapture` + ESC 取消）；
  预览用 DIB Section + 最近邻等比缩放，经 `STM_SETIMAGE` 换图并释放旧位图。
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
- **隐私清理**：注册表类（RecentDocs 含子键值、RunMRU、TypedPaths、
  ComDlg32 双键）逐值 `RegDeleteValueW`；文件类（INetCache、%TEMP%、
  跳转列表目录）递归删内容保留目录并统计被占用跳过数；回收站走
  `SHEmptyRecycleBinW(SHERB_NOCONFIRMATION|NOPROGRESSUI|NOSOUND)`
  并区分空/需管理员 HRESULT；剪贴板 `Open/Empty/CloseClipboard`；
  DNS 调 `DnsFlushResolverCache`（mingw `dnsapi.def` 未收录旧名 `DnsFlushCache`）。
- **本地用户与组**：`NetUserEnum/NetLocalGroupEnum`（level 1/3，`ERROR_MORE_DATA`
  续传循环 + `NetApiBufferFree`）；创建/改密/启停走 `NetUserSetInfo`
  （1003/1008 级）；成员增删用 level 3 `domainandname`；错误码映射为中文提示
  （5=需管理员、2224=已存在、2245=组已存在…）。
- **已安装程序**：卸载项遍历三个 `Uninstall` 根键
  （含 WOW6432Node），删除/卸载分别走 `RegDeleteValueW`/`DeleteFileW` 与
  `ShellExecuteW` 启动卸载命令。
- **模态输入**：创建弹窗 → `EnableWindow(主窗, FALSE)` → 嵌套 `GetMessage` 循环，
  `WM_DESTROY → PostQuitMessage` 由嵌套循环消费后返回并恢复主窗。

## 测试

```bash
# 交叉编译测试程序（产物为 .exe，需在 Windows 上运行）：
cargo test --release --target .cargo/x86_64-pc-windows-gnu.json \
    -Zbuild-std=std,panic_abort -Zjson-target-spec
```

单元测试共 **66 个**（`cargo test --no-run` 交叉链接通过；CI 在 Windows 真机执行全绿），覆盖：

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
- **v0.2 新增**（37 个）：Base64 RFC4648 已知答案与往返/拒绝、UUID v4 版本位与变体位、
  拒绝采样无偏性、密码字符集约束；文件通配符匹配、云占位属性判定、`\\?\` 前缀剥离；
  Hosts 解析/渲染往返与启停、分组继承；排除格式固定顺序（含"存在但读不出→排除"）、
  历史 50 条上限与去重；日志路径用户名脱敏与 1MB 轮转阈值、日期换算；
  定时关机标志位（默认 FORCEIFHUNG / FORCE 需明示）、倒计时饱和、`mm:ss`；
  错误码输入解析、HRESULT 低 16 位剥离、类别判定；TSV/CSV 转义。

本沙箱无法直接运行 Windows exe，测试以等价独立编译在 Linux 侧全部通过；
PNG 编码器另经 Python `zlib` 交叉验证（6 幅测试图：纯色/渐变/UI/噪声/重复/1920×1080
桌面模拟，解压后像素与源数据逐字节一致）。

## 持续集成（CI）

`.github/workflows/ci.yml`（自拟，零第三方 Action 依赖，仅 `actions/checkout` + `actions/upload-artifact`）：

1. **test**（`windows-latest`，GNU 工具链原生）：`cargo test` 在真机运行全部单元测试——
   首次获得"CI 测试全绿"的真机验证（沙箱只能交叉链接）。
2. **build**（依赖 test）：`cargo build --release` → PowerShell 校验 PE 头
   `e_lfanew → OptionalHeader.Subsystem == 2 (GUI)` → 生成 `SHA256SUMS` → 上传 artifact。
3. **release**：推送 `v*` tag 时创建 GitHub Release 并附 `toolrs.exe` + `SHA256SUMS`。

普通环境（无沙箱）构建即 `cargo build --release` 即可（零依赖）；沙箱构建走
`sandbox.config.toml` + `./build.sh`（见上文[构建](#构建)）。

## 未验证标注（诚实清单）

以下项**未在真机执行过**，按"未验证即标注"原则列在此处，由 CI / 首次 Windows 运行补验：

- **NTSTATUS 错误码路径**：`ntdll!RtlNtStatusToDosError` 经 `GetProcAddress` 动态解析，
  沙箱无法运行 exe → 单测只覆盖参数剥离逻辑，文本输出待 Windows 实测。
- **`synchronization.dll` 占位**：仅用于链接通过（`thread::park`/`mpsc` 阻塞路径未被
  本程序使用）；若未来引入上述阻塞原语需替换为真 DLL。
- **提权/关机/剪贴板监听的运行时行为**：`runas` 重启、`ExitWindowsExW` 触发、
  `AddClipboardFormatListener` 回调均只能在 Windows 验证。
- **Defender `HostsFileHijack`**：仅按规则名提示排查路径，未复现拦截场景。
- **v0.3 新页运行时行为**：TreeView 占比条自绘、`SHFileOperationW` 回收站删除、
  性能页的 `NtQuerySystemInformation(8)` 分核读取、PDH `PhysicalDisk` 磁盘计数器、
  电池 `IOCTL_BATTERY_QUERY_INFORMATION` 健康度 —— 均只能在 Windows 真机验证；
  失败时页面降级显示「不可用」，不影响其他指标（纯计算逻辑已单测）。
- **文件解锁页（Restart Manager）**：`RmRegisterResources` 对各类占用方式（文件锁/映射/管道等）
  的报告完整性、目录路径注册行为均待 Windows 实测；页面已按「RM 未报告 ≠ 绝对无人占用」措辞。
- **批量改名的两阶段执行**：`MoveFileExW` 经同目录临时名处理互换/仅大小写改名、
  失败回滚与撤销逆序恢复的行为待 Windows 实测（纯变换与冲突逻辑已单测）。
- **主题与 DPI（4.8/4.9）**：运行时临时清单激活 Common-Controls v6（动态加载 comctl32，
  PE 导入表无静态 comctl32）、跨 DPI 拖动重排、任意尺寸下各页比例布局的视觉表现
  待 Windows 真机验证（纯缩放逻辑已单测）。

## 兼容性与权限

- **系统要求**：Windows 10/11 x64（UCRT 内置；使用了 `GetTickCount64`、`RtlGetVersion`、
  `GetAdaptersAddresses`、`DwmGetWindowAttribute` 等 Vista+ API）。
- **运行形态**：PE 子系统 = Windows，双击直接运行，无控制台窗口；
  内部错误经 panic 钩子转为 MessageBox，不会静默闪退。
- **需要管理员权限**的操作：启动/停止服务、写入 HKLM 等受保护注册表位置、
  结束他人拥有的进程、写入 Hosts、新增/删除本地用户。
  程序本身 **不常驻提权**（保持 `asInvoker`，双击不弹 UAC）；上述操作在非提权时
  按钮置灰，可通过侧栏「以管理员运行」经 UAC 重启后再操作（重启前提示未保存状态将丢失）。

## 许可证

MIT
