# UI 设计系统（plan-2 阶段 1）

定位：Fluent-inspired（借鉴 Fluent 视觉语言，非 egui 原生 Fluent 控件）。
实现：`src/ui/theme/mod.rs`（Token）+ `src/ui/components/`（组件）。页面只消费
Token 与组件，不硬编码颜色/尺寸（Toast、确认框已按此收敛）。

## 1. 语义色 Token（Palette）

| Token 字段 | 用途 | 浅色 | 深色 |
|---|---|---|---|
| `page_bg` | 应用背景 bg_app | `#F5F7FA` | `#202020` |
| `card_bg` | 卡片/面板 bg_surface | `#FFFFFF` | `#2D2D2D` |
| `bg_elevated` | 弹窗/浮层（= overlay_bg） | `#FFFFFF` | `#383838` |
| `sidebar_bg` | 侧栏/状态栏 | `#F0F3F7` | `#272727` |
| `text_primary` | 主文本 | `#242424` | `#F5F5F5` |
| `text_secondary` | 次级说明 | `#616161` | `#B4B4B4` |
| `divider` | 分割线 border_subtle | `#E1E5EA` | `#414141` |
| `accent` | 主操作/选中态 | `#0F6CBD` | `#60AFFF` |
| `success` | 成功语义 | `#107C10` | `#9EC69E` |
| `warning` | 警告语义 | `#9D5D00` | `#F2CB6E` |
| `danger` | 危险操作 | `#C42B1C` | `#E88B7D` |
| `info` | 信息提示 | `#0F6CBD` | `#7AC7FF` |

模式：浅色 / 深色 / 跟随系统（`ThemeMode`，System 按 `ctx.system_theme()` 解析）。

## 2. 尺寸 Token

| Token | 值 | 用途 |
|---|---|---|
| `SPACE_1` | 4 | 图标与文字、小控件内间距 |
| `SPACE_2` | 8 | 组件内间距 |
| `SPACE_3` | 12 | 表单项、区块内间距 |
| `SPACE_4` | 16 | 卡片内边距（= `CARD_PADDING`） |
| `SPACE_5` | 20 | 区块间间距 |
| `SPACE_6` | 24 | 页面边距（= `PAGE_MARGIN`） |
| `RADIUS_SMALL` | 6 | 输入框、按钮、徽标 |
| `RADIUS_MEDIUM` | 10 | 卡片（= `CARD_RADIUS`） |
| `RADIUS_LARGE` | 14 | 窗口/菜单/弹窗 |
| `CONTROL_H` | 30 | 导航项、工具栏按钮高度 |
| `SIDEBAR_W` / `_COLLAPSED` | 224 / 68 | 侧栏展开/图标模式 |
| `HEADER_H` / `FOOTER_H` | 60 / 28 | 顶栏/状态栏 |

字号层级（既有约定）：页面标题 18–20 粗体、卡片标题粗体默认、说明文字
`weak_text_color` 小号；指标数值 20 粗体（MetricCard）。

## 3. 组件清单（src/ui/components/）

| 组件 | 文件 | 用途 |
|---|---|---|
| `card` | card.rs | 卡片容器（底色+描边+圆角+内边距） |
| `metric_card` | metric_card.rs | 指标卡：标签+大数值+说明+可选进度条；不可用时数值传“不可用”+危险色，不伪造 0 |
| `status_badge` | status_badge.rs | 语义徽标（Success/Warning/Danger/Info/Neutral），风险等级/任务状态/诊断状态共用 |
| `page_scaffold` | page_scaffold.rs | 页面模板：标题+描述+内容区 |
| `search_box` | search_box.rs | 页面内过滤搜索框 |
| `data_table` | data_table.rs | 数据表（排序/选中/右键复制/CSV·TSV 导出分发） |
| `empty_state` | empty_state.rs | 空数据：图标+说明+下一步 |
| `loading_state` / `error_state` | state_views.rs | 加载中提示 / 错误卡片+重试按钮（返回是否点击重试） |
| `show_confirm_dialog` | confirm_dialog.rs | 危险操作确认：影响说明 + L0–L3 风险徽标 + 危险色按钮，Esc 取消 |
| `input_dialog` | input_dialog.rs | 文本输入对话框（注册表新建值等） |
| `ToastState` | toast.rs | 右下角轻提示队列（颜色取 Token） |
| `show_task_center` | task_center.rs | 任务中心窗口：任务状态/进度/取消 + 最近通知 |
| `show_command_palette` | command_palette.rs | 全局搜索窗口（Ctrl+K）：搜索、跳转、就地收藏 |

## 4. 页面模板约定

1. 结构：`page_scaffold(标题, 描述)` → 工具栏行（搜索/刷新/主操作）→ 内容卡片。
2. 状态四态齐备：加载中（后台任务进度或 loading_state）、空数据（empty_state 给下一步）、
   错误（error_state + 重试或通知）、无权限（按钮置灰 + 可读提示）。
3. 复杂对象用“列表 + 详情”：如进程页选中行下方详情面板（名称/PID/父PID/线程/工作集 + 操作）。
4. 危险操作统一走 `OperationRequest`（标题/影响说明/风险等级/是否需管理员）+ 确认对话框；
   L2/L3 强确认。风险定义见 `core::events::OperationRisk`。
5. 长任务一律经 `TaskManager` 后台执行；页面切换不取消任务；任务中心统一查看进度与取消。

## 5. 窗口布局基线

```text
┌──────────────────────────────────────────────────────────────┐
│ 页标题        [全局搜索 Ctrl+K] [任务 (n)] [主题] [提权]       │
├──────────────┬───────────────────────────────────────────────┤
│ 收藏/最近使用 │  页面：标题 + 描述 + 工具栏 + 内容卡片          │
│ 分组导航      │                                               │
│ [«]           │                                               │
├──────────────┴───────────────────────────────────────────────┤
│ 状态消息  [任务中心按钮]  倒计时              权限 · 版本      │
└──────────────────────────────────────────────────────────────┘
```
