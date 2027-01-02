# ToolRS — Windows System Toolkit

A portable, single-file Windows desktop toolkit written in **Rust + egui (eframe)**:
30 built-in tools for inspecting and maintaining Windows 10/11 (x64). No installer,
no runtime dependencies — just `toolrs.exe`.

> **Verification status**: compilation, unit tests and the release pipeline are verified
> by GitHub Actions on Windows. GUI runtime behaviour (windowing, DPI, themes, clipboard
> monitoring, UAC elevation, timed shutdown, …) has **not** been fully verified on a real
> Windows desktop yet. See the Chinese README's “未验证标注” section and
> [`docs/audit/known-issues.md`](docs/audit/known-issues.md) for the honest list.
> The full manual is in [`README.md`](README.md) (Chinese).
>
> Wi-Fi/Native WLAN additionally remains pending full-project compilation, complete Windows
> standard-library module builds, and on-device scan/connect/disconnect validation. C SDK x64/x86 layout
> probes, host Rust assertions, and real `wlan.rs` type-checks with temporary `std/alloc` shims for
> x64/x86 have passed, but do not constitute full ABI or device validation.

## Features (30 pages)

- **Overview / System** — dashboard, system info, hardware inventory, read-only diagnostics with a 0–100 health score and HTML report export.
- **Performance & processes** — live CPU/memory/network/disk charts, process list with detail panel and confirm-guarded termination (with PID-reuse revalidation), services management via SCM.
- **Network & Wi-Fi** — adapters, TCP connection table, port probe, ping and DNS lookup tools; wireless interface/profile listing, current-connection details, on-demand scans, connecting to saved profiles or discovering open networks, and disconnecting. Saved profiles can reveal a text password after administrator confirmation; it is masked by default, session-only, and copyable. ToolRS does not log, export, or persist passwords itself; copying writes only to the system clipboard, and configurations without a plaintext key are reported explicitly (Windows may request precise-location permission).
- **Files** — SHA-256 hashing, big-file / filename search, disk-usage analysis, duplicate finder (size → partial hash → full SHA-256, deletes go to the Recycle Bin), file-unlock via Restart Manager, batch rename with preview/conflict detection/two-phase rename/undo, and a screenshot editor (full screen / other active window / region / monitor, zoomable preview, crop, rotate/flip, rectangle/arrow/text annotations, undo, session history, quick PNG save, PNG/BMP export and annotated clipboard copy).
- **System configuration** — registry browser/editor, startup-item manager (registry, folders, scheduled tasks, services, browser extensions), installed-program uninstall launcher, local users & groups, visual Hosts rules editor, privacy cleanup (10 categories), in-memory clipboard history, timed shutdown/reboot with countdown.
- **Utilities & settings** — searchable CMD/PowerShell command reference with category filters and one-click copy (reference only, never executes commands), Windows error-code lookup, text tools (SHA-256/Base64/UUID/password generation), light/dark/system themes, persisted preferences.

Productivity touches: **`Ctrl+K` global search** across all pages, eight collapsible sidebar modules with optional favorites/recent shortcuts, a sidebar whose expanded width can be dragged between 180–420 px, a customizable preferences file path, a **task center** for background jobs (progress/cancel), an L0–L3 risk model with strong confirmations for destructive actions, and CSV/TSV export from every table (right-click).

## Architecture

```text
ui/pages → app_state → services / core → tools/* (pure data APIs, no egui)
                                        → platform/windows (hand-written Win32 FFI with layout asserts)
```

Hand-written Win32 bindings (no `windows` crate), a self-contained Rust PNG encoder
(LZ77 + fixed Huffman, verified byte-for-byte against Python `zlib`), and a unified
background `TaskManager` (channels, throttling, cancellation tokens, panic containment).

## Build

On a normal Windows machine with a Rust toolchain:

```bash
cargo build --release
# → target/release/toolrs.exe  (GUI subsystem, ~9 MB)
```

Requirements: Windows 10/11 x64 (GNU or MSVC target both work; CI uses
`x86_64-pc-windows-gnu` on `windows-latest`).

## Tests & CI

```bash
cargo test   # 137+ unit tests; CI runs them natively on Windows
```

CI (`.github/workflows/ci.yml`): `cargo fmt --check` → clippy report → unit tests →
release build → PE GUI-subsystem verification → `SHA256SUMS`. Pushing a `v*` tag
creates a GitHub Release with `toolrs.exe` + `SHA256SUMS`.

## License

MIT
