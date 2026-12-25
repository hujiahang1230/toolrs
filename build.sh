#!/usr/bin/env bash
# toolrs — 一键交叉编译为 Windows x86_64 可执行文件
#
# 前置条件（详见 README.md「构建环境」一节）：
#   1. /home/user/toolchain/env.sh 存在，且其中包含：
#      - rustc/cargo 1.100.1  (来源: PyPI rustc-bin)
#      - Zig 0.17.1           (来源: PyPI ziglang，作为链接器/dlltool)
#      - CARGO_HOME 指向已配置离线 vendor 源的目录
#      - RUSTC_BOOTSTRAP=1    (启用 -Zbuild-std 等不稳定特性)
set -euo pipefail

TOOLCHAIN_ENV="${TOOLCHAIN_ENV:-/home/user/toolchain/env.sh}"
if [ ! -f "$TOOLCHAIN_ENV" ]; then
    echo "错误: 找不到工具链环境脚本 $TOOLCHAIN_ENV" >&2
    echo "请先按 docs/sandbox-build.md 准备交叉编译工具链。" >&2
    exit 1
fi
# shellcheck disable=SC1090
source "$TOOLCHAIN_ENV"

cd "$(dirname "$0")"

# 2.0 起 GUI 依赖 eframe/egui 0.38 栈: 沙箱离线构建时存在 vendor 配置则带上
VENDOR_CONFIG=()
if [ -f /tmp/vendor-egui-config.toml ]; then
    VENDOR_CONFIG=(--config /tmp/vendor-egui-config.toml --offline)
fi

cargo build --release \
    --config sandbox.config.toml \
    "${VENDOR_CONFIG[@]}" \
    --target .cargo/x86_64-pc-windows-gnu.json \
    -Zbuild-std=std,panic_abort \
    -Zjson-target-spec \
    "$@"

echo
echo "构建完成 -> target/x86_64-pc-windows-gnu/release/toolrs.exe"
