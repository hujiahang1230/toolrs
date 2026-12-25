# 沙箱离线构建环境

> 本文档由 README「构建 / 沙箱构建环境」章节迁出（瘦身主 README）：内容与原章节一致，
> 仅增加本说明。普通环境构建无需阅读本文——直接 `cargo build --release` 即可（见 README）。

本项目在 **无 crates.io / rustup 访问权限** 的沙箱中完成交叉编译，工具链位于
`/home/user/toolchain/`（由 [build.sh](../build.sh) 的 `TOOLCHAIN_ENV` 引用）：

| 组件 | 来源 | 用途 |
|---|---|---|
| rustc / cargo 1.100.1 | PyPI `rustc-bin` 系列 wheel | 编译器 |
| Zig 0.17.1 | PyPI `ziglang` wheel | **链接器**（`zig cc`），自带 mingw/UCRT 导入库 |
| `-Zbuild-std` | Rust 源码 (rust-lang/rust @1.100.1，含 `library/backtrace` 子模块) + GitHub 离线 vendor 的 std 闭包与 egui 全栈（`/home/user/toolchain/vendor-egui`、`/tmp/vendor-egui-config.toml`） | 为目标平台编译 std 及全部依赖 |
| `.cargo/x86_64-pc-windows-gnu.json` | `rustc --print target-spec-json` 定制 | 将默认的 `-lmsvcrt` 改为 **`-lucrtbase`**（UCRT 运行时） |
| `zig-cc-windows-gnu.sh` | 包装脚本 | 指定 Zig 为链接器，补充沙箱桩导入库搜索路径（`-L/home/user/toolchain/stublibs`，仅沙箱链接用） |
| `rustc-wrapper.sh`（RUSTC_WRAPPER） | 包装脚本 | 注入 `-C link-self-contained=no -C linker-features=-lld`（cargo 对自定义 JSON target 会丢弃 rustflags；发行版无自包含链接组件、系统无 lld） |

关键点：

- **离线依赖**：2.0 起 GUI 依赖 eframe/egui 栈，沙箱构建从本地 vendor 目录
  （`/home/user/toolchain/vendor-egui`，由 `/tmp/vendor-egui-config.toml` 指向）解析，并启用 `offline`。
- **`sandbox.config.toml`** 设置 `-C link-self-contained=no`，链接器指向 Zig 包装脚本；它只被
  `build.sh` 显式引用，不影响普通环境。
- **自定义 target spec** 文件名保持 `x86_64-pc-windows-gnu`，使配置键
  `[target.x86_64-pc-windows-gnu]` 继续生效；`late-link-args` 中的 `msvcrt`
  全部替换为 `ucrtbase`（UCRT 为微软当前维护的 C 运行时，Win10+ 内置）。
- **PE 子系统**：Windows GUI 目标默认链接 GUI 子系统，构建后经解析 PE 头确认 `Subsystem = 2`
  （CI 同样校验）。
