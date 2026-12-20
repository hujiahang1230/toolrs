# toolrs — Windows 图形界面工具集

使用 **Rust + Win32 API** 编写的单文件 GUI 工具软件，零第三方依赖，绿色免安装。
所有 Win32 API 均在 [`src/ffi.rs`](src/ffi.rs) 中手工声明，结构体布局带编译期断言校验；
界面由原生控件（ListView / Edit / ComboBox / Button）直接构建，不依赖任何 GUI 框架。

```
工具链: Rust 1.100.1 + Zig 0.17.1 (交叉编译自 Linux)
目标:   x86_64 Windows (UCRT 运行时, PE 子系统 = Windows GUI)
产物:   target/x86_64-pc-windows-gnu/release/toolrs.exe  (~1.2 MB)
```

## 界面与功能

双击 `toolrs.exe` 打开主窗口（约 1040×700，不可缩放）。左侧为 8 个导航按钮，右侧对应 8 个页面：

| 页面 | 功能 |
|---|---|
| **系统** | 系统信息（OS 版本/注册表安装记录）、磁盘空间（容量/可用/使用率）、当前账户（用户/SID/权限组）；可一键刷新 |
| **进程** | 全部进程列表（按内存排序），支持按名称/PID 过滤；选中后可结束进程（TerminateProcess，带确认） |
| **服务** | 系统服务列表（名称/显示名/状态/类型），支持过滤；查询详情、启动、停止（SCM，与 services.msc 一致） |
| **网络** | 网卡表（类型/状态/MAC/MTU/IP）、TCP 连接表（含进程名）、任意主机端口连通性探测（3s 超时，显示耗时） |
| **注册表** | 路径输入打开（HKLM/HKCU/HKCR/HKU/HKCC），双击子键进入，上级/刷新；值的类型与数据完整解析（SZ/DWORD/QWORD/MULTI/BINARY）；新建字符串值、新建 DWORD 值、删除值 |
| **截图** | 全屏（多显示器拼接）/ 活动窗口 / 框选区域 / 指定显示器；延迟秒数、是否绘制鼠标指针；实时预览（等比缩放）；保存为 PNG（无损）/ BMP，或一键复制到剪贴板 |
| **文件** | SHA-256 文件校验（选择文件即算，纯 Rust 实现）；查看 hosts 文件；查看环境变量 |
| **帮助** | 中文功能说明与提示 |

所有错误均以 MessageBox 对话框提示；注册表新建值等输入使用模态对话框。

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

### 构建环境说明（本沙箱的离线工具链）

本项目在 **无 crates.io / rustup 访问权限** 的沙箱中完成交叉编译，工具链构成如下
（位于 `/home/user/toolchain/`，由 [build.sh](build.sh) 的 `TOOLCHAIN_ENV` 引用）：

| 组件 | 来源 | 用途 |
|---|---|---|
| rustc / cargo 1.100.1 | PyPI `rustc-bin` 系列 wheel | 编译器 |
| Zig 0.17.1 | PyPI `ziglang` wheel | **链接器**（`zig cc`）与 `dlltool`，自带 mingw/UCRT 导入库 |
| `-Zbuild-std` | Rust 源码 (rust-lang/rust @1.100.1，含 `library/backtrace` 子模块) + GitHub 离线 vendor 的 31 个依赖 | 为目标平台编译 std |
| `.cargo/x86_64-pc-windows-gnu.json` | `rustc --print target-spec-json` 定制 | 将默认的 `-lmsvcrt` 改为 **`-lucrtbase`**（UCRT 运行时） |
| `zig-cc-windows-gnu.sh` | 包装脚本 | 指定 Zig 为链接器，补充本地占位库搜索路径 |
| `rustc-wrapper.sh` (RUSTC_WRAPPER) | 包装脚本 | 注入 `-C link-self-contained=no -C linker-features=-lld`（cargo 对自定义 JSON target 会丢弃 rustflags，且发行版无自包含链接组件/系统无 lld） |
| `x86_64-w64-mingw32-dlltool` | `zig dlltool` 包装（PATH 内） | rustc 为 raw-dylib 生成导入库 |

关键点：

- **零外部 crate**：工具集本身不依赖任何 crates.io 包，因此可在完全离线环境构建；
  `-Zbuild-std` 所需依赖已按 `library/Cargo.lock` 版本 vendor 到本地目录
  （`CARGO_HOME/config.toml` 将 crates-io 替换为该目录，离线模式）。
- **`.cargo/config.toml`** 设置 `-C link-self-contained=no`，并把链接器指向 Zig 包装脚本。
- **自定义 target spec** 文件名保持 `x86_64-pc-windows-gnu`，使配置键
  `[target.x86_64-pc-windows-gnu]` 继续生效；`late-link-args` 中的
  `msvcrt` 全部替换为 `ucrtbase`（UCRT 是微软当前维护的 C 运行时，Win10+ 内置）。
- **PE 子系统**：`main.rs` 声明 `#![windows_subsystem = "windows"]`，构建后经确认
  PE 头 `Subsystem = 2 (WINDOWS)` —— 双击运行不会弹出控制台窗口。

### 在普通环境构建

在具备常规 Rust 工具链的 Windows/Linux/macOS 上，只需：

```bash
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

（需 mingw-w64 工具链提供链接器；本仓库的 `.cargo/config.toml` 会覆盖链接器路径，
如在本沙箱之外构建，请按需修改或删除该配置。）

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
    │   ├── ctl.rs          # 控件创建/字体/ListView/文件对话框/MessageBox 辅助
    │   ├── dialog.rs       # 模态输入对话框 (禁用主窗 + 嵌套消息循环)
    │   └── page_*.rs       # 系统/进程/服务/网络/注册表/截图/文件/帮助 8 个页面
    └── tools/
        ├── sysinfo.rs  disk.rs   env.rs    whoami.rs  hosts.rs
        ├── ps.rs       svc.rs    net.rs    netstat.rs port.rs
        ├── reg.rs      hash.rs   shot.rs
        └── mod.rs
```

### 实现要点

- **进程/服务/网络数据**：`CreateToolhelp32Snapshot`、服务控制管理器 (SCM)、
  `GetIfTable2`/`GetAdaptersAddresses`、`GetExtendedTcpTable`，均以数据结构返回、由页面填充 ListView。
- **截图**: `CreateDIBSection`（top-down 32bpp）+ `BitBlt`，坐标支持负值（虚拟屏幕）；
  活动窗口优先 `DwmGetWindowAttribute` 可见边界 + `PrintWindow(PW_RENDERFULLCONTENT)`；
  交互框选为顶层 `WS_POPUP` 覆盖窗口（冻结画面 + 拖拽 + ESC 取消）；
  预览用 DIB Section + 最近邻等比缩放经 `STM_SETIMAGE` 显示。
- **PNG 编码**: 自研 RFC1950/1951——LZ77（3字节哈希链）+ 定长 Huffman，CRC-32/Adler-32 手写；
  已用 Python `zlib` 独立验证（解压、CRC、像素逐字节一致）。
- **注册表**: `RegOpenKeyExW(KEY_WOW64_64KEY)` 统一 64 位视图；数据按类型渲染
  （SZ/DWORD/QWORD/MULTI_SZ/BINARY hex）。
- **模态输入**: 创建弹窗 → `EnableWindow(主窗, FALSE)` → 嵌套 `GetMessage` 循环，
  `WM_DESTROY → PostQuitMessage` 由嵌套循环消费后返回。

## 测试

```bash
# 交叉编译测试程序（产物为 .exe，需在 Windows 上运行）：
cargo test --release --target .cargo/x86_64-pc-windows-gnu.json \
    -Zbuild-std=std,panic_abort -Zjson-target-spec
```

单元测试共 **20 个**，覆盖：

- **PNG/DEFLATE**（7个）：CRC-32、Adler-32 已知答案测试；块结构校验；
  deflate↔自研解码器往返（伪随机 / 重复文本 / 0~65536 字节边界）；
  完整 PNG「编码→解码→filter→像素」往返；
- **SHA-256**（FIPS 180-4 已知答案测试）：空串、`"abc"`、一百万个 `a`、
  55/56/63/64/65 字节分块边界；
- **日期换算**：Unix 纪元、已知时间戳 `2023-11-14 22:13:20`、闰日 `2024-02-29`；
- **网络格式化**：MIB DWORD→IPv4、端口字节序、IPv6 `::` 压缩各边界；
- **展示格式化**：字节大小、运行时长、UTF-16 宽字符串往返。

这些测试已在 Linux 侧以等价独立编译全部通过（本沙箱无法直接运行 Windows exe）；
PNG 编码器另经 Python `zlib` 交叉验证（6幅测试图：纯色/渐变/UI/噪声/重复/1920×1080
桌面模拟，解压后像素与源数据逐字节一致）。

## 兼容性与权限

- 目标：**Windows 10/11 x64**（UCRT 内置；使用了 `GetTickCount64`、`RtlGetVersion`、
  `GetAdaptersAddresses`、`DwmGetWindowAttribute` 等 Vista+ API）。
- **PE 子系统 = Windows**：双击直接运行，无控制台窗口；崩溃时弹出错误对话框而非闪退。
- 需要管理员权限的操作：服务启动/停止、写入 HKLM 等受保护注册表位置、结束他人进程。

## 许可证

MIT
