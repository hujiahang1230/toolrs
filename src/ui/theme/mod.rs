//! 主题 Token（plan.md §6）：浅/深双色的色板映射为 egui `Visuals`。
//! 尺寸常量集中于此：侧栏 224/68、顶栏 60、底栏 28、页边距 24、卡片内边距 16、圆角 10。

use crate::core::settings::ThemeMode;
use eframe::egui;
use egui::{Color32, CornerRadius, Stroke};

/// 侧栏展开/折叠宽度
pub const SIDEBAR_W: f32 = 224.0;
pub const SIDEBAR_W_COLLAPSED: f32 = 68.0;
/// 顶部栏 / 底部状态栏高度
pub const HEADER_H: f32 = 60.0;
pub const FOOTER_H: f32 = 28.0;
/// 页面边距 / 卡片内边距 / 卡片圆角
pub const PAGE_MARGIN: f32 = 24.0;
pub const CARD_PADDING: f32 = 16.0;
pub const CARD_RADIUS: u8 = 10;

pub struct Palette {
    pub accent: Color32,
    pub page_bg: Color32,
    pub card_bg: Color32,
    pub sidebar_bg: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub divider: Color32,
    pub danger: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub overlay_bg: Color32,
}

impl Palette {
    pub fn light() -> Self {
        Self {
            accent: Color32::from_rgb(0x0F, 0x6C, 0xBD),
            page_bg: Color32::from_rgb(0xF5, 0xF7, 0xFA),
            card_bg: Color32::WHITE,
            sidebar_bg: Color32::from_rgb(0xF0, 0xF3, 0xF7),
            text_primary: Color32::from_rgb(0x24, 0x24, 0x24),
            text_secondary: Color32::from_rgb(0x61, 0x61, 0x61),
            divider: Color32::from_rgb(0xE1, 0xE5, 0xEA),
            danger: Color32::from_rgb(0xC4, 0x2B, 0x1C),
            success: Color32::from_rgb(0x10, 0x7C, 0x10),
            warning: Color32::from_rgb(0x9D, 0x5D, 0x00),
            overlay_bg: Color32::WHITE,
        }
    }

    pub fn dark() -> Self {
        Self {
            accent: Color32::from_rgb(0x60, 0xAF, 0xFF),
            page_bg: Color32::from_rgb(0x20, 0x20, 0x20),
            card_bg: Color32::from_rgb(0x2D, 0x2D, 0x2D),
            sidebar_bg: Color32::from_rgb(0x27, 0x27, 0x27),
            text_primary: Color32::from_rgb(0xF5, 0xF5, 0xF5),
            text_secondary: Color32::from_rgb(0xB4, 0xB4, 0xB4),
            divider: Color32::from_rgb(0x41, 0x41, 0x41),
            danger: Color32::from_rgb(0xE8, 0x8B, 0x7D),
            success: Color32::from_rgb(0x9E, 0xC6, 0x9E),
            warning: Color32::from_rgb(0xF2, 0xCB, 0x6E),
            overlay_bg: Color32::from_rgb(0x38, 0x38, 0x38),
        }
    }

    pub fn from_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            _ => Self::light(),
        }
    }
}

/// 由模式构建 egui Visuals（强调色、页面/卡片底色、分隔线、危险/成功/警告色）
pub fn visuals_for(p: &Palette, dark: bool) -> egui::Visuals {
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = p.page_bg;
    v.window_fill = p.overlay_bg;
    v.faint_bg_color = p.sidebar_bg;
    v.extreme_bg_color = p.card_bg;
    v.text_edit_bg_color = Some(p.card_bg);
    v.selection.bg_fill = p.accent.gamma_multiply(0.25);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.danger;
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(10);
    v.window_stroke = Stroke::new(1.0, p.divider);

    let apply = |w: &mut egui::style::WidgetVisuals, radius: u8| {
        w.corner_radius = CornerRadius::same(radius);
        w.bg_stroke = Stroke::new(1.0, p.divider);
        w.fg_stroke = Stroke::new(1.0, p.text_primary);
    };
    apply(&mut v.widgets.noninteractive, 10);
    v.widgets.noninteractive.bg_fill = p.card_bg;
    apply(&mut v.widgets.inactive, 8);
    v.widgets.inactive.weak_bg_fill = p.card_bg;
    apply(&mut v.widgets.hovered, 8);
    apply(&mut v.widgets.active, 8);
    v.widgets.active.bg_fill = p.accent;
    v.widgets.open.bg_fill = p.sidebar_bg;
    apply(&mut v.widgets.open, 8);
    v
}

/// 应用主题与基础尺寸到 egui Style（卡片圆角不在 egui 全局概念内，
/// 由 components::card 以 Frame 实现；窗口/菜单圆角在此设定）
pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let dark = mode == ThemeMode::Dark;
    let palette = Palette::from_mode(mode);
    ctx.set_visuals(visuals_for(&palette, dark));
    let theme = if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.style_mut_of(theme, |s| {
        s.spacing.window_margin = egui::Margin::same(12);
        s.spacing.menu_margin = egui::Margin::same(8);
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 4.0);
        s.visuals.window_corner_radius = CornerRadius::same(10);
    });
}
