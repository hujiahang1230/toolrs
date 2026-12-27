# 文件管理器：可行性分析与实施方案

> 背景：真机走查后提出——当前工具中的文件类功能可以优化，最好用 Rust 重写一个
> Windows 文件资源管理器。本文档回答「是否可行、如何实施」，并记录落地状态。

## 1. 结论

**在 ToolRS 内实现一个应用级文件管理器：可行，且应做。**
**完整替代 Windows 资源管理器外壳（Shell）：不可行，也没有必要。**

理由：真正的「资源管理器」是 Windows Shell 的一部分——桌面、任务栏、开始菜单、
COM 命名空间扩展（IShellFolder/IShellView）、预览处理器与缩略图提供程序、
库（Libraries）、OneDrive 占位符集成等都由 shell 进程与第三方 COM 组件承担，
单文件 exe 无法（也不应）接管这些系统级职责。

但日常文件任务（浏览、导航、搜索过滤、复制/移动、重命名、新建、删除、属性、
打开方式定位）完全可以用 Rust `std::fs` + 已封装的 Win32 API
（ShellExecuteW、SHFileOperationW、GetLogicalDriveStringsW 等，本仓库
`src/platform/windows/ffi.rs`、`dialogs.rs` 已有现成封装）在 egui 内实现，
且与现有页面（磁盘占用、文件搜索、重复清理、批量改名）形成合力。

## 2. 现状盘点（实施前）

原「文件」页（`page_files.rs`，约 97 行）只有三块只读工具：SHA-256 校验、
hosts 预览、环境变量列表，**没有目录浏览能力**。可复用资产：

| 资产 | 位置 | 用途 |
|---|---|---|
| 回收站删除 `recycle_files` | `platform/windows/dialogs.rs` | 删除（可恢复） |
| 资源管理器定位 `reveal_in_explorer` | 同上 | 一键交还系统外壳 |
| 目录递归扫描/大小 | `tools/scan.rs`、`tools/du.rs` | 大小统计、进度参考 |
| SHA-256 | `tools/hash.rs` | 文件工具页保留 |
| 后台任务框架 | `core/task_manager.rs` | 复制/移动/彻底删除异步执行 |
| 确认对话框 + 风险分级 | `confirm_dialog.rs`、`PendingAction` | 删除二次确认 |
| 表格组件经验 | `ui/components/data_table.rs` | 列裁剪/截断的渲染纪律 |

## 3. 实施方案（本期落地）

分层严格遵循仓库既有门禁（`tests/architecture.rs`：tools 层纯数据、禁止 egui）：

- **`src/tools/filemgr.rs`（新增，纯数据层）**
  - `list_dir`：目录枚举（名称/路径/是否目录/大小/修改时间/只读/隐藏），
    符号链接不跟随枚举（`symlink_metadata`），单个条目元数据不可读时跳过；
    `ReadDir` 或条目枚举错误则返回错误，不静默省略目录内容；
  - `sort_entries`：文件夹恒置前 + 名称/大小/类型/时间排序（纯函数、可测）；
  - `drives()`：逻辑驱动器枚举（GetLogicalDriveStringsW + GetDriveTypeW +
    卷标 GetVolumeInformationW）；
  - `quick_folders()`：主文件夹/桌面/文档/下载/图片/音乐/视频（%USERPROFILE%
    约定布局 + 存在性过滤）；
  - `breadcrumbs()`、`normalize_input()`：面包屑与地址栏解析（相对路径、
    `..`、引号、%VAR% 展开，纯词法不触磁盘）；
  - 操作：`open_path`（ShellExecuteW）、`create_folder`、
    `rename_entry`（含仅大小写变化的两步重命名、重名/非法名/
    保留设备名校验）、`copy_entries`（递归复制/移动，跨卷自动退化为
    复制+删除，重名自动加「(2)」后缀，支持取消与进度回调）、
    `delete_permanent`、`dir_size`。
- **`src/app_state.rs`（状态层）**：导航历史栈（后退/前进）、当前目录、
  排序键、内部剪贴板、重命名/地址编辑态；复制/移动/彻底删除经
  `TaskManager` 异步执行（新增 `TaskKind::FileOp` / `Outcome::FileOp`），
  完成经 `poll_events` 回刷目录；删除确认走既有 `PendingAction` +
  L1/L2 风险确认框。
- **`src/ui/pages/page_files.rs`（重写）**：子页签「文件管理器」（默认）+
  「文件工具」（原三卡片原样保留，不删功能）。工具栏（后退/前进/上级/
  刷新/地址栏/面包屑/过滤搜索）、左侧驱动器与快速访问栏、文件表
  （双击打开、单击选中、右键菜单、表头点击排序、行内重命名）、
  底部状态行（条目数/选中项）；快捷键 Backspace/Enter/Delete/F2/Ctrl+C·X·V。

## 4. 取舍与后续阶段（不在本期）

| 事项 | 本期处理 | 后续方向 |
|---|---|---|
| 系统级外壳集成（预览/缩略图/COM 命名空间） | 不做；「在资源管理器中定位」按钮交还系统处理 | 终身不做（超出应用职责） |
| 文件图标 | SHGetFileInfoW 提取系统小/大图标并按扩展名缓存；大图标有独立纹理缓存（失败回退 📁/📄） | 真机验证渲染效果 |
| 多选（Ctrl/Shift） | 单选 + 内部剪贴板 | 多选集合与批量确认 |
| 递归搜索 | 当前目录名称过滤 | 复用「文件搜索」页或任务化全盘搜索 |
| 长路径（>260） | std::fs/哈希/属性经 `scan::api_path` 在 >240 UTF-16 代码单元时加 verbatim 前缀 | 回收站、ShellExecute 与 Explorer 等 legacy Shell API 仍可能受 MAX_PATH 限制，需真机复验 |
| 大文件 SHA-256 右键项 | 不在右键菜单（避免 UI 线程阻塞） | 任务化哈希（新增 Outcome） |
| 已知文件夹重定向（OneDrive） | SHGetKnownFolderPath 优先（官方 FOLDERID 真值），失败回退 %USERPROFILE% 布局 | — |

## 5. 验证

- 单测（filemgr 纯函数与临时目录往返操作）随 CI 在 Windows runner 执行；
- 渲染与交互（双击/右键/键盘/任务进度）CI 无 GUI，**需真机走查复验**：
  侧栏驱动器切换、面包屑跳转、地址栏相对路径、复制大目录时 UI 不冻结、
  重命名仅大小写、彻底删除强确认、回收站恢复。

## 6. 迭代记录

- **第二轮**：多选（Ctrl 切换 / Shift 范围）与批量复制、剪切、删除
  （工具栏「删除…/属性」按钮与右键集合菜单）；当前目录递归搜索
  （`TaskKind::FmSearch`，结果上限 5000，搜索模式下名称列附父路径，
  双击文件夹进入该目录）；右键「计算 SHA-256 并复制」（`TaskKind::FileHash`
  异步任务，完成回填文件工具页结果并写入剪贴板）。
- **第三轮**：系统文件图标（`platform/windows/icons.rs`：SHGetFileInfoW→HICON→
  GetDIBits 转 RGBA，按扩展名/目录缓存为 egui 纹理，失败回退徽章）；
  快速访问改走 SHGetKnownFolderPath（含官方 FOLDERID 真值，自动适应
  OneDrive 重定向，失败回退 %USERPROFILE% 布局）。
- **第四轮**：长路径支持——`scan::api_path()` 为 >240 UTF-16 代码单元的本地/UNC
  绝对路径添加 verbatim 前缀（本地 `\\?\`、UNC `\\?\UNC\`），已有前缀/
  device 路径保持原样；`filemgr` 的枚举、复制/移动/删除/测大小/搜索、属性与
  异步 SHA-256 共用该转换，`strip_v()` 保持显示路径干净。回收站与
  ShellExecute/Explorer 等 legacy Shell API 仍可能受 MAX_PATH 限制，错误会如实提示。
- **第五轮（界面可视化）**：文件页改用资源管理器风格的命令栏、地址栏与导航侧栏；
  驱动器显示容量进度条，文件类型增加语义色和可读名称；新增详情列表/大图标切换，
  宽窗口显示选中项预览，窄窗口自动隐藏预览以保证列表可读。现有文件操作、多选、
  搜索、哈希和「文件工具」子页签保持不变。
- **第六轮（大图标细节）**：`platform/windows/icons.rs` 将小/大图标提取统一到同一句柄与
  位图释放链路，新增 `SHGFI_LARGEICON`；大图标网格和预览使用独立纹理缓存与失败负缓存，
  详情列表仍只提取小图标。不引入 Shell 缩略图处理器或 COM 扩展。
