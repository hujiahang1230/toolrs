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
/// 间距 Token（plan-2 §3.5）：1 图标与文字 / 2 小控件内 / 3 表单项 / 4 卡片内 / 5 区块间 / 6 页面级
pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_5: f32 = 20.0;
pub const SPACE_6: f32 = 24.0;
/// 圆角 Token：小（按钮/输入/徽标）/ 中（卡片）/ 大（窗口/弹窗）
pub const RADIUS_SMALL: u8 = 6;
pub const RADIUS_MEDIUM: u8 = 10;
pub const RADIUS_LARGE: u8 = 14;
/// 通用控件高度（导航项、工具栏按钮）
pub const CONTROL_H: f32 = 30.0;

pub struct Palette {
    pub accent: Color32,
    /// 主强调色上的文字，保证浅/深主题都有足够对比度
    pub on_accent: Color32,
    pub page_bg: Color32,
    pub card_bg: Color32,
    pub sidebar_bg: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub divider: Color32,
    pub danger: Color32,
    pub success: Color32,
    pub warning: Color32,
    /// 信息提示语义色（plan-2 §3.4 info）
    pub info: Color32,
    pub overlay_bg: Color32,
    /// 弹窗/浮层底色（与 overlay_bg 同源，语义上对应 Token 表 bg_elevated）
    pub bg_elevated: Color32,
}

impl Palette {
    pub fn light() -> Self {
        Self {
            accent: Color32::from_rgb(0x0F, 0x6C, 0xBD),
            on_accent: Color32::WHITE,
            page_bg: Color32::from_rgb(0xF5, 0xF7, 0xFA),
            card_bg: Color32::WHITE,
            sidebar_bg: Color32::from_rgb(0xF0, 0xF3, 0xF7),
            text_primary: Color32::from_rgb(0x24, 0x24, 0x24),
            text_secondary: Color32::from_rgb(0x61, 0x61, 0x61),
            divider: Color32::from_rgb(0xE1, 0xE5, 0xEA),
            danger: Color32::from_rgb(0xC4, 0x2B, 0x1C),
            success: Color32::from_rgb(0x10, 0x7C, 0x10),
            warning: Color32::from_rgb(0x9D, 0x5D, 0x00),
            info: Color32::from_rgb(0x0F, 0x6C, 0xBD),
            overlay_bg: Color32::WHITE,
            bg_elevated: Color32::WHITE,
        }
    }

    pub fn dark() -> Self {
        Self {
            accent: Color32::from_rgb(0x60, 0xAF, 0xFF),
            on_accent: Color32::from_rgb(0x20, 0x20, 0x20),
            page_bg: Color32::from_rgb(0x20, 0x20, 0x20),
            card_bg: Color32::from_rgb(0x2D, 0x2D, 0x2D),
            sidebar_bg: Color32::from_rgb(0x27, 0x27, 0x27),
            text_primary: Color32::from_rgb(0xF5, 0xF5, 0xF5),
            text_secondary: Color32::from_rgb(0xB4, 0xB4, 0xB4),
            divider: Color32::from_rgb(0x41, 0x41, 0x41),
            danger: Color32::from_rgb(0xE8, 0x8B, 0x7D),
            success: Color32::from_rgb(0x9E, 0xC6, 0x9E),
            warning: Color32::from_rgb(0xF2, 0xCB, 0x6E),
            info: Color32::from_rgb(0x7A, 0xC7, 0xFF),
            overlay_bg: Color32::from_rgb(0x38, 0x38, 0x38),
            bg_elevated: Color32::from_rgb(0x38, 0x38, 0x38),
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
    v.window_corner_radius = CornerRadius::same(RADIUS_LARGE);
    v.menu_corner_radius = CornerRadius::same(RADIUS_LARGE);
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
        s.visuals.window_corner_radius = CornerRadius::same(RADIUS_LARGE);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palettes_define_all_semantic_tokens() {
        let l = Palette::light();
        let d = Palette::dark();
        assert_ne!(l.accent, d.accent);
        assert_ne!(l.on_accent, d.on_accent);
        assert_ne!(l.page_bg, d.page_bg);
        assert_ne!(l.info, d.info);
        assert_eq!(l.bg_elevated, l.overlay_bg);
        assert_eq!(d.bg_elevated, d.overlay_bg);
    }

    #[test]
    fn spacing_tokens_increase() {
        assert!(SPACE_1 < SPACE_2 && SPACE_2 < SPACE_3 && SPACE_3 < SPACE_4);
        assert!(SPACE_4 < SPACE_5 && SPACE_5 < SPACE_6);
        assert!(RADIUS_SMALL < RADIUS_MEDIUM && RADIUS_MEDIUM < RADIUS_LARGE);
        assert_eq!(CARD_PADDING, SPACE_4);
        assert_eq!(CARD_RADIUS, RADIUS_MEDIUM);
        assert_eq!(PAGE_MARGIN, SPACE_6);
    }

    fn relative_luminance(color: Color32) -> f32 {
        let [r, g, b, _] = color.to_array();
        let channel = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
    }

    #[test]
    fn accent_foreground_has_readable_contrast() {
        for palette in [Palette::light(), Palette::dark()] {
            let accent = relative_luminance(palette.accent);
            let foreground = relative_luminance(palette.on_accent);
            let contrast = (accent.max(foreground) + 0.05) / (accent.min(foreground) + 0.05);
            assert!(
                contrast >= 4.5,
                "accent foreground contrast is too low: {contrast}"
            );
        }
    }
}
