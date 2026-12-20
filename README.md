# toolrs — Windows 平台工具集

使用 **Rust** 编写的 Windows 命令行工具集，零第三方依赖，单文件绿色免安装。
所有 Win32 API 均在 [`src/ffi.rs`](src/ffi.rs) 中手工声明，结构体布局带编译期断言校验。

```
工具链: Rust 1.100.1 + Zig 0.17.1 (交叉编译自 Linux)
目标:   x86_64 Windows (UCRT 运行时)
产物:   target/x86_64-pc-windows-gnu/release/toolrs.exe  (~1.1 MB)
```

## 功能一览

| 命令 | 说明 |
|---|---|
| `toolrs sysinfo` | 系统概况：OS 版本、主机名、CPU、内存、运行时间、开机时间 |
| `toolrs disk` | 逻辑驱动器：类型、文件系统、卷标、容量与使用率 |
| `toolrs ps` | 进程列表（PID/父PID/线程/内存，按内存占用排序） |
| `toolrs ps kill <PID>` | 结束进程 |
| `toolrs net` | 网卡与 IP：状态、MAC、MTU、单播地址、DHCP |
| `toolrs netstat` | TCP 连接表（IPv4/IPv6，含所属进程名） |
| `toolrs port <主机> <端口>` | TCP 端口连通性测试（支持多地址，3s 超时） |
| `toolrs shot` | **截图**: 全屏（虚拟屏幕）/ `active` 活动窗口 / `region` 交互框选 / `screen <n>` 单显示器 / `<x y w h>` 指定区域 / `list` 显示器列表 |
| `toolrs shot …` 选项 | `-o <文件>` 输出路径、`-d <秒>` 延迟、`--bmp` 格式、`--clip` 剪贴板、`--cursor` 含指针（`toolrs help shot` 详情） |
| `toolrs svc list [过滤词]` | Windows 服务列表（状态/类型） |
| `toolrs svc query/start/stop <服务名>` | 查询 / 启动 / 停止服务（start、stop 需管理员） |
| `toolrs reg get <键> [值]` | 读取注册表值；不带值名则列出该键全部值 |
| `toolrs reg ls <键>` | 列出子键与值 |
| `toolrs reg set <键> <值> <数据> [类型]` | 写入注册表值（sz/expand_sz/dword/qword/multi/binary） |
| `toolrs reg del <键> [值]` | 删除值；不带值名删除整个键 |
| `toolrs hash <文件>...` | 计算文件 SHA-256（纯 Rust 实现） |
| `toolrs env [过滤词]` | 环境变量列表 |
| `toolrs whoami` | 当前用户名、完整账户、SID、计算机名 |
| `toolrs hosts` | 查看 `hosts` 文件条目 |
| `toolrs help` | 中文帮助 |

注册表路径示例：

```console
> toolrs reg get HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion ProductName
> toolrs reg ls HKCU\Environment
> toolrs reg set HKCU\Environment MY_VAR "hello" sz
> toolrs reg set HKLM\SOFTWARE\Demo Port 8080 dword
```

## 构建

### 一键构建（本仓库）

```bash
./build.sh
# → target/x86_64-pc-windows-gnu/release/toolrs.exe
```

### 完整构建命令

`build.sh` 实际执行的命令（所有要素缺一不可）：

```bash
source /home/user/toolchain/env.sh   # 提供 cargo/rustc/zig 与离线依赖环境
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
| `-Zbuild-std` | Rust 源码 (rust-lang/rust @1.100.1) + GitHub 离线 vendor 的 31 个依赖 | 为目标平台编译 std |
| `.cargo/x86_64-pc-windows-gnu.json` | `rustc --print target-spec-json` 定制 | 将默认的 `-lmsvcrt` 改为 **`-lucrtbase`**（UCRT 运行时） |
| `zig-cc-windows-gnu.sh` | 包装脚本 | 指定 Zig 为链接器，并补充 `libpthread.a` / `libsynchronization.a` 搜索路径 |

关键点：

- **零外部 crate**：工具集本身不依赖任何 crates.io 包，因此可在完全离线环境构建；
  `-Zbuild-std` 所需依赖已按 `library/Cargo.lock` 版本 vendor 到本机。
- **`.cargo/config.toml`** 设置 `-C link-self-contained=no`（发行版不含自包含组件），
  并把链接器指向 Zig 包装脚本。
- **自定义 target spec** 文件名保持 `x86_64-pc-windows-gnu`，使配置键
  `[target.x86_64-pc-windows-gnu]` 继续生效；仅将 `late-link-args` 中的
  `msvcrt` 全部替换为 `ucrtbase`（UCRT 是微软当前维护的 C 运行时，Win10+ 内置）。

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
    ├── main.rs             # 子命令分发 + 中文帮助
    ├── ffi.rs              # Win32 API 手工绑定 + 编译期布局断言
    ├── png.rs              # 纯 Rust PNG 编码器 (zlib + DEFLATE 定长 Huffman + LZ77)
    ├── util.rs             # 宽字符串/错误/表格/时间/大小/IPv6 工具
    └── tools/
        ├── sysinfo.rs  disk.rs   env.rs    whoami.rs  hosts.rs
        ├── ps.rs       svc.rs    net.rs    netstat.rs port.rs
        ├── reg.rs      hash.rs   shot.rs
        └── mod.rs
```

### 截图工具实现要点

- **采集**: `CreateDIBSection`（top-down 32bpp）+ `BitBlt`，坐标支持负值（虚拟屏幕）；
  活动窗口优先 `DwmGetWindowAttribute` 可见边界 + `PrintWindow(PW_RENDERFULLCONTENT)`
  （失败或全黑时回退屏幕截取）。
- **交互框选**: 采集冻结画面 → 顶层全屏 `WS_POPUP` 覆盖窗口绘制背景与拖拽框，
  消息循环 + `SetCapture`，ESC/右键取消。
- **PNG 编码**: 自研 RFC1950/1951 实现——LZ77（3字节哈希链，窗口32KB）+
  定长 Huffman，CRC-32/Adler-32 手写；已用 Python `zlib` 独立验证
  （解压、CRC、像素逐字节一致），典型桌面截图压缩至原始数据的 ~1%。
- **剪贴板**: `CF_DIB`（bottom-up 32bpp，最大兼容）；**BMP** 手写文件头（pack2）。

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

- 目标：**Windows 10/11 x64**（UCRT 内置；使用了 `GetTickCount64`、
  `RtlGetVersion`、`GetAdaptersAddresses` 等 Vista+ API）。
- 控制台输出 UTF-8（自动 `SetConsoleOutputCP(65001)`），中文表格对齐
  按 CJK 双宽字符计算。
- 需要管理员权限的命令：`svc start` / `svc stop`（以及 `reg` 写入
  HKLM 等受保护位置）。

## 许可证

MIT
