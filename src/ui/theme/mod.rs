//! 主题 Token：浅/深双色的玻璃表面映射为 egui `Visuals`。
//! 尺寸常量集中于此：侧栏默认 248/72（展开可拖动 180–420）、顶栏 60、底栏 28、页边距 24、卡片内边距 16、圆角 10。

use crate::core::settings::ThemeMode;
use eframe::egui;
use egui::{Color32, CornerRadius, Stroke};

/// 侧栏默认展开/折叠宽度，以及展开模式的拖拽范围（均包含面板边距）
pub const SIDEBAR_W: f32 = 248.0;
pub const SIDEBAR_W_COLLAPSED: f32 = 72.0;
pub const SIDEBAR_W_MIN: f32 = 180.0;
pub const SIDEBAR_W_MAX: f32 = 420.0;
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

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

pub struct Palette {
    pub accent: Color32,
    /// 主强调色上的文字，保证浅/深主题都有足够对比度
    pub on_accent: Color32,
    pub page_bg: Color32,
    pub card_bg: Color32,
    pub sidebar_bg: Color32,
    /// 玻璃表面的细高光/描边，使用 alpha 保持轻量层次。
    pub glass_stroke: Color32,
    /// 导航 hover/选中态的半透明底色和可读前景色
    pub nav_hover: Color32,
    pub nav_selected: Color32,
    pub nav_selected_fg: Color32,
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
            accent: Color32::from_rgb(0x25, 0x63, 0xEB),
            on_accent: Color32::WHITE,
            page_bg: rgba(0xF4, 0xF7, 0xFC, 235),
            card_bg: rgba(0xFF, 0xFF, 0xFF, 222),
            sidebar_bg: rgba(0xEA, 0xF0, 0xF8, 225),
            glass_stroke: rgba(0x94, 0xA3, 0xB8, 90),
            nav_hover: rgba(0x25, 0x63, 0xEB, 18),
            nav_selected: rgba(0x25, 0x63, 0xEB, 26),
            nav_selected_fg: Color32::from_rgb(0x1D, 0x4E, 0xD8),
            text_primary: Color32::from_rgb(0x17, 0x20, 0x33),
            text_secondary: Color32::from_rgb(0x5B, 0x6B, 0x82),
            divider: rgba(0x94, 0xA3, 0xB8, 80),
            danger: Color32::from_rgb(0xC4, 0x32, 0x2B),
            success: Color32::from_rgb(0x15, 0x7A, 0x4A),
            warning: Color32::from_rgb(0x9A, 0x62, 0x00),
            info: Color32::from_rgb(0x25, 0x63, 0xEB),
            overlay_bg: rgba(0xFF, 0xFF, 0xFF, 242),
            bg_elevated: rgba(0xFF, 0xFF, 0xFF, 242),
        }
    }

    pub fn dark() -> Self {
        Self {
            accent: Color32::from_rgb(0x7A, 0xA7, 0xFF),
            on_accent: Color32::from_rgb(0x10, 0x18, 0x28),
            page_bg: rgba(0x0F, 0x17, 0x2A, 226),
            card_bg: rgba(0x1E, 0x2A, 0x3D, 214),
            sidebar_bg: rgba(0x11, 0x1B, 0x30, 220),
            glass_stroke: rgba(0xC7, 0xD2, 0xE4, 45),
            nav_hover: rgba(0xC7, 0xD2, 0xE4, 22),
            nav_selected: rgba(0x7A, 0xA7, 0xFF, 38),
            nav_selected_fg: Color32::from_rgb(0xD6, 0xE4, 0xFF),
            text_primary: Color32::from_rgb(0xF4, 0xF7, 0xFB),
            text_secondary: Color32::from_rgb(0xA5, 0xB2, 0xC5),
            divider: rgba(0x94, 0xA3, 0xB8, 55),
            danger: Color32::from_rgb(0xF0, 0x8A, 0x80),
            success: Color32::from_rgb(0x8F, 0xD3, 0xA8),
            warning: Color32::from_rgb(0xE7, 0xC5, 0x6D),
            info: Color32::from_rgb(0x8F, 0xC5, 0xFF),
            overlay_bg: rgba(0x1E, 0x2A, 0x3D, 242),
            bg_elevated: rgba(0x1E, 0x2A, 0x3D, 242),
        }
    }

    pub fn from_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            _ => Self::light(),
        }
    }
}

/// 由模式构建 egui Visuals（强调色、玻璃表面、分隔线、危险/成功/警告色）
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
    v.selection.bg_fill = p.nav_selected;
    v.selection.stroke = Stroke::new(1.0, p.text_primary);
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.danger;
    v.window_corner_radius = CornerRadius::same(RADIUS_LARGE);
    v.menu_corner_radius = CornerRadius::same(RADIUS_LARGE);
    v.window_stroke = Stroke::new(1.0, p.glass_stroke);

    let apply = |w: &mut egui::style::WidgetVisuals, radius: u8| {
        w.corner_radius = CornerRadius::same(radius);
        w.bg_stroke = Stroke::new(1.0, p.glass_stroke);
        w.fg_stroke = Stroke::new(1.0, p.text_primary);
    };
    apply(&mut v.widgets.noninteractive, 10);
    v.widgets.noninteractive.bg_fill = p.card_bg;
    apply(&mut v.widgets.inactive, 8);
    v.widgets.inactive.bg_fill = p.card_bg;
    v.widgets.inactive.weak_bg_fill = p.card_bg;
    apply(&mut v.widgets.hovered, 8);
    v.widgets.hovered.bg_fill = p.sidebar_bg;
    v.widgets.hovered.weak_bg_fill = p.sidebar_bg;
    // egui 也用 active.fg_stroke 渲染 `.strong()` 文字。这里必须保留主文字色，
    // 不能把 on_accent 写入 active，否则浅/深主题的标题都会消失。
    apply(&mut v.widgets.active, 8);
    v.widgets.active.bg_fill = p.nav_selected;
    v.widgets.active.weak_bg_fill = p.nav_selected;
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.text_primary);
    apply(&mut v.widgets.open, 8);
    v.widgets.open.bg_fill = p.sidebar_bg;
    v
}

/// 应用主题与基础尺寸到 egui Style（卡片圆角不在 egui 全局概念内，
/// 由 components::card 以 Frame 实现；窗口/菜单圆角在此设定）
pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let dark = mode == ThemeMode::Dark;
    let palette = Palette::from_mode(mode);
    let theme = if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    // set_visuals 只修改 ctx 当前主题；先同步 theme，避免默认文字与 palette 混用。
    ctx.set_theme(theme);
    ctx.set_visuals_of(theme, visuals_for(&palette, dark));
    ctx.style_mut_of(theme, |s| {
        s.spacing.window_margin = egui::Margin::same(12);
        s.spacing.menu_margin = egui::Margin::same(8);
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 4.0);
        s.visuals.window_corner_radius = CornerRadius::same(RADIUS_LARGE);
    });
    ctx.request_repaint();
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
    fn glass_surfaces_keep_transparency() {
        for palette in [Palette::light(), Palette::dark()] {
            for color in [
                palette.page_bg,
                palette.card_bg,
                palette.sidebar_bg,
                palette.nav_hover,
                palette.nav_selected,
            ] {
                let alpha = color.to_array()[3];
                assert!(alpha > 0 && alpha < 255, "surface must be translucent");
            }
        }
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

    fn composite_over(foreground: Color32, background: Color32) -> Color32 {
        let [red, green, blue, alpha] = foreground.to_array();
        let [back_red, back_green, back_blue, _] = background.to_array();
        let alpha = f32::from(alpha) / 255.0;
        let blend = |front: u8, back: u8| {
            (f32::from(front) * alpha + f32::from(back) * (1.0 - alpha)).round() as u8
        };
        Color32::from_rgb(
            blend(red, back_red),
            blend(green, back_green),
            blend(blue, back_blue),
        )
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

    #[test]
    fn active_widget_foreground_has_readable_contrast() {
        for (palette, dark) in [(Palette::light(), false), (Palette::dark(), true)] {
            let visuals = visuals_for(&palette, dark);
            let active = visuals.widgets.active;
            let foreground = relative_luminance(active.fg_stroke.color);
            let backdrop = if dark { Color32::BLACK } else { Color32::WHITE };
            for background in [active.bg_fill, active.weak_bg_fill] {
                // 激活态底色是半透明强调色，按实际合成后的颜色计算对比度。
                let background = relative_luminance(composite_over(background, backdrop));
                let contrast =
                    (background.max(foreground) + 0.05) / (background.min(foreground) + 0.05);
                assert!(
                    contrast >= 4.5,
                    "active widget contrast is too low: {contrast}"
                );
            }
        }
    }

    #[test]
    fn strong_text_uses_primary_color() {
        for (palette, dark) in [(Palette::light(), false), (Palette::dark(), true)] {
            let visuals = visuals_for(&palette, dark);
            assert_eq!(visuals.text_color(), palette.text_primary);
            assert_eq!(visuals.strong_text_color(), palette.text_primary);
        }
    }

    #[test]
    fn apply_theme_selects_matching_context_theme() {
        for (mode, expected) in [
            (ThemeMode::Light, egui::Theme::Light),
            (ThemeMode::Dark, egui::Theme::Dark),
        ] {
            let ctx = egui::Context::default();
            apply_theme(&ctx, mode);
            assert_eq!(ctx.theme(), expected);
            let palette = Palette::from_mode(mode);
            assert_eq!(
                ctx.global_style().visuals.strong_text_color(),
                palette.text_primary
            );
        }
    }
}
