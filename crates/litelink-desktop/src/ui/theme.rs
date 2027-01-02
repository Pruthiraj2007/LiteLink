use std::path::Path;

use eframe::egui::{
    self, pos2, Color32, FontId, Frame, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke,
    Vec2,
};

use crate::state::unix_now;

/// Standard 8px-grid spacing constants used across all desktop views.
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 16.0;
pub const SPACE_LG: f32 = 24.0;

/// Color tokens for LiteLink's 7 studio themes, anchored on the Soft-Depth / Airy Bento palette.
#[derive(Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub accent_container: Color32,
    pub on_accent_container: Color32,
    pub warning_bg: Color32,
    pub warning_fg: Color32,
    pub success: Color32,
    pub success_container: Color32,
    pub on_success_container: Color32,
    pub error: Color32,
    pub error_container: Color32,
    pub bg_canvas: Color32,
    pub bg_rail: Color32,
    pub bg_card: Color32,
    pub bg_card_inner: Color32,
    pub bg_card_high: Color32,
    pub bg_card_highest: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub nav_active_bg: Color32,
    pub shadow_color: Color32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            primary: Color32::from_rgb(0xB3, 0xC5, 0xFF),
            primary_container: Color32::from_rgb(0x1D, 0x56, 0xC9),
            on_primary_container: Color32::WHITE,
            accent: Color32::from_rgb(0xFF, 0xB6, 0x88),
            on_accent: Color32::from_rgb(0x11, 0x13, 0x1A),
            accent_container: Color32::from_rgb(0x73, 0x36, 0x00),
            on_accent_container: Color32::from_rgb(0xFF, 0xED, 0xE4),
            warning_bg: Color32::from_rgb(0x73, 0x36, 0x00),
            warning_fg: Color32::from_rgb(0xFF, 0xED, 0xE4),
            success: Color32::from_rgb(0x74, 0xDC, 0x8D),
            success_container: Color32::from_rgb(0x0D, 0x53, 0x24),
            on_success_container: Color32::from_rgb(0xD7, 0xF5, 0xDF),
            error: Color32::from_rgb(0xFF, 0xB4, 0xAB),
            error_container: Color32::from_rgb(0x93, 0x00, 0x0A),
            bg_canvas: Color32::from_rgb(0x11, 0x13, 0x1A),
            bg_rail: Color32::from_rgb(0x19, 0x1B, 0x22),
            bg_card: Color32::from_rgb(0x1D, 0x1F, 0x27),
            bg_card_inner: Color32::from_rgb(0x28, 0x2A, 0x31),
            bg_card_high: Color32::from_rgb(0x28, 0x2A, 0x31),
            bg_card_highest: Color32::from_rgb(0x33, 0x34, 0x3C),
            border: Color32::from_rgb(0x43, 0x46, 0x53),
            text_primary: Color32::from_rgb(0xE2, 0xE2, 0xEC),
            text_muted: Color32::from_rgb(0xC3, 0xC6, 0xD6),
            nav_active_bg: Color32::from_rgb(0x21, 0x30, 0x56),
            shadow_color: Color32::TRANSPARENT,
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            primary: Color32::from_rgb(0x00, 0x3F, 0xA3),
            primary_container: Color32::from_rgb(0x1D, 0x56, 0xC9),
            on_primary_container: Color32::WHITE,
            accent: Color32::from_rgb(0x97, 0x49, 0x00),
            on_accent: Color32::WHITE,
            accent_container: Color32::from_rgb(0xFF, 0xDB, 0xC7),
            on_accent_container: Color32::from_rgb(0x51, 0x24, 0x00),
            warning_bg: Color32::from_rgb(0xFF, 0xDB, 0xC7),
            warning_fg: Color32::from_rgb(0x51, 0x24, 0x00),
            success: Color32::from_rgb(0x14, 0x6C, 0x2E),
            success_container: Color32::from_rgb(0xD7, 0xF5, 0xDF),
            on_success_container: Color32::from_rgb(0x0A, 0x42, 0x1B),
            error: Color32::from_rgb(0xBA, 0x1A, 0x1A),
            error_container: Color32::from_rgb(0xFF, 0xDA, 0xD6),
            bg_canvas: Color32::from_rgb(0xF3, 0xF3, 0xFD),
            bg_rail: Color32::WHITE,
            bg_card: Color32::WHITE,
            bg_card_inner: Color32::from_rgb(0xF3, 0xF3, 0xFD),
            bg_card_high: Color32::from_rgb(0xED, 0xED, 0xF7),
            bg_card_highest: Color32::from_rgb(0xE2, 0xE2, 0xEC),
            border: Color32::from_rgb(0xC3, 0xC6, 0xD6),
            text_primary: Color32::from_rgb(0x19, 0x1B, 0x22),
            text_muted: Color32::from_rgb(0x43, 0x46, 0x53),
            nav_active_bg: Color32::from_rgb(0xDF, 0xE7, 0xFD),
            shadow_color: Color32::from_rgba_unmultiplied(0x19, 0x1B, 0x22, 13),
        }
    }

    pub fn amoled() -> Self {
        Self {
            is_dark: true,
            primary: Color32::from_rgb(0x93, 0xC5, 0xFD),
            primary_container: Color32::from_rgb(0x25, 0x63, 0xEB),
            on_primary_container: Color32::WHITE,
            accent: Color32::from_rgb(0xFF, 0xB6, 0x88),
            on_accent: Color32::from_rgb(0x11, 0x13, 0x1A),
            accent_container: Color32::from_rgb(0x4A, 0x25, 0x00),
            on_accent_container: Color32::from_rgb(0xFF, 0xED, 0xE4),
            warning_bg: Color32::from_rgb(0x3D, 0x20, 0x0A),
            warning_fg: Color32::from_rgb(0xFF, 0xCA, 0x80),
            success: Color32::from_rgb(0x74, 0xDC, 0x8D),
            success_container: Color32::from_rgb(0x0B, 0x3D, 0x1A),
            on_success_container: Color32::from_rgb(0xD7, 0xF5, 0xDF),
            error: Color32::from_rgb(0xFF, 0xB4, 0xAB),
            error_container: Color32::from_rgb(0x4A, 0x14, 0x14),
            bg_canvas: Color32::BLACK,
            bg_rail: Color32::from_rgb(0x08, 0x09, 0x0C),
            bg_card: Color32::from_rgb(0x10, 0x12, 0x18),
            bg_card_inner: Color32::from_rgb(0x19, 0x1C, 0x24),
            bg_card_high: Color32::from_rgb(0x19, 0x1C, 0x24),
            bg_card_highest: Color32::from_rgb(0x24, 0x28, 0x33),
            border: Color32::from_rgb(0x24, 0x28, 0x33),
            text_primary: Color32::from_rgb(0xEC, 0xEF, 0xF4),
            text_muted: Color32::from_rgb(0xA4, 0xAC, 0xBC),
            nav_active_bg: Color32::from_rgb(0x16, 0x23, 0x3D),
            shadow_color: Color32::TRANSPARENT,
        }
    }

    pub fn ocean() -> Self {
        Self {
            is_dark: true,
            primary: Color32::from_rgb(0x7D, 0xD3, 0xFC),
            primary_container: Color32::from_rgb(0x03, 0x69, 0xA1),
            on_primary_container: Color32::WHITE,
            accent: Color32::from_rgb(0x5E, 0xEA, 0xD4),
            on_accent: Color32::from_rgb(0x07, 0x16, 0x22),
            accent_container: Color32::from_rgb(0x11, 0x5E, 0x59),
            on_accent_container: Color32::from_rgb(0xCC, 0xFB, 0xF1),
            warning_bg: Color32::from_rgb(0x3D, 0x29, 0x0E),
            warning_fg: Color32::from_rgb(0xFD, 0xE6, 0x8A),
            success: Color32::from_rgb(0x6E, 0xE7, 0xB7),
            success_container: Color32::from_rgb(0x0C, 0x4A, 0x3D),
            on_success_container: Color32::from_rgb(0xCC, 0xFB, 0xF1),
            error: Color32::from_rgb(0xFF, 0xB4, 0xAB),
            error_container: Color32::from_rgb(0x5A, 0x1A, 0x1A),
            bg_canvas: Color32::from_rgb(0x07, 0x16, 0x22),
            bg_rail: Color32::from_rgb(0x0B, 0x20, 0x30),
            bg_card: Color32::from_rgb(0x0F, 0x29, 0x3D),
            bg_card_inner: Color32::from_rgb(0x16, 0x35, 0x4E),
            bg_card_high: Color32::from_rgb(0x16, 0x35, 0x4E),
            bg_card_highest: Color32::from_rgb(0x1F, 0x42, 0x5E),
            border: Color32::from_rgb(0x1F, 0x42, 0x5E),
            text_primary: Color32::from_rgb(0xE0, 0xF2, 0xFE),
            text_muted: Color32::from_rgb(0x9A, 0xC0, 0xD9),
            nav_active_bg: Color32::from_rgb(0x12, 0x38, 0x56),
            shadow_color: Color32::TRANSPARENT,
        }
    }

    pub fn nord() -> Self {
        Self {
            is_dark: true,
            primary: Color32::from_rgb(0xA6, 0xD4, 0xE2),
            primary_container: Color32::from_rgb(0x45, 0x64, 0x8B),
            on_primary_container: Color32::WHITE,
            accent: Color32::from_rgb(0xEB, 0xCB, 0x8B),
            on_accent: Color32::from_rgb(0x2E, 0x34, 0x40),
            accent_container: Color32::from_rgb(0x4C, 0x56, 0x6A),
            on_accent_container: Color32::from_rgb(0xEC, 0xEF, 0xF4),
            warning_bg: Color32::from_rgb(0x45, 0x38, 0x22),
            warning_fg: Color32::from_rgb(0xEB, 0xCB, 0x8B),
            success: Color32::from_rgb(0xA3, 0xBE, 0x8C),
            success_container: Color32::from_rgb(0x2F, 0x3D, 0x2B),
            on_success_container: Color32::from_rgb(0xEC, 0xEF, 0xF4),
            error: Color32::from_rgb(0xF5, 0xAD, 0xB2),
            error_container: Color32::from_rgb(0x4C, 0x24, 0x28),
            bg_canvas: Color32::from_rgb(0x2E, 0x34, 0x40),
            bg_rail: Color32::from_rgb(0x33, 0x39, 0x47),
            bg_card: Color32::from_rgb(0x3B, 0x42, 0x52),
            bg_card_inner: Color32::from_rgb(0x43, 0x4C, 0x5E),
            bg_card_high: Color32::from_rgb(0x43, 0x4C, 0x5E),
            bg_card_highest: Color32::from_rgb(0x4C, 0x56, 0x6A),
            border: Color32::from_rgb(0x4C, 0x56, 0x6A),
            text_primary: Color32::from_rgb(0xEC, 0xEF, 0xF4),
            text_muted: Color32::from_rgb(0xC8, 0xD0, 0xDE),
            nav_active_bg: Color32::from_rgb(0x43, 0x52, 0x6B),
            shadow_color: Color32::TRANSPARENT,
        }
    }

    pub fn emerald() -> Self {
        Self {
            is_dark: true,
            primary: Color32::from_rgb(0x6E, 0xE7, 0xB7),
            primary_container: Color32::from_rgb(0x04, 0x78, 0x57),
            on_primary_container: Color32::WHITE,
            accent: Color32::from_rgb(0xFC, 0xD3, 0x4D),
            on_accent: Color32::from_rgb(0x09, 0x1A, 0x14),
            accent_container: Color32::from_rgb(0x16, 0x4E, 0x3B),
            on_accent_container: Color32::from_rgb(0xD1, 0xFA, 0xE5),
            warning_bg: Color32::from_rgb(0x42, 0x30, 0x0C),
            warning_fg: Color32::from_rgb(0xFC, 0xD3, 0x4D),
            success: Color32::from_rgb(0x6E, 0xE7, 0xB7),
            success_container: Color32::from_rgb(0x0D, 0x45, 0x32),
            on_success_container: Color32::from_rgb(0xD1, 0xFA, 0xE5),
            error: Color32::from_rgb(0xFF, 0xB4, 0xAB),
            error_container: Color32::from_rgb(0x5A, 0x1A, 0x1A),
            bg_canvas: Color32::from_rgb(0x09, 0x1A, 0x14),
            bg_rail: Color32::from_rgb(0x0E, 0x24, 0x1C),
            bg_card: Color32::from_rgb(0x12, 0x2C, 0x22),
            bg_card_inner: Color32::from_rgb(0x19, 0x39, 0x2D),
            bg_card_high: Color32::from_rgb(0x19, 0x39, 0x2D),
            bg_card_highest: Color32::from_rgb(0x1E, 0x4A, 0x3A),
            border: Color32::from_rgb(0x1E, 0x4A, 0x3A),
            text_primary: Color32::from_rgb(0xEC, 0xFD, 0xF5),
            text_muted: Color32::from_rgb(0x9A, 0xC9, 0xB7),
            nav_active_bg: Color32::from_rgb(0x14, 0x43, 0x33),
            shadow_color: Color32::TRANSPARENT,
        }
    }

    pub fn sunset() -> Self {
        Self {
            is_dark: true,
            primary: Color32::from_rgb(0xFD, 0xBA, 0x74),
            primary_container: Color32::from_rgb(0xC2, 0x41, 0x0C),
            on_primary_container: Color32::WHITE,
            accent: Color32::from_rgb(0xFD, 0xA4, 0xAF),
            on_accent: Color32::from_rgb(0x1B, 0x12, 0x10),
            accent_container: Color32::from_rgb(0x5C, 0x28, 0x19),
            on_accent_container: Color32::from_rgb(0xFF, 0xED, 0xD5),
            warning_bg: Color32::from_rgb(0x4D, 0x26, 0x10),
            warning_fg: Color32::from_rgb(0xFD, 0xBA, 0x74),
            success: Color32::from_rgb(0x74, 0xDC, 0x8D),
            success_container: Color32::from_rgb(0x12, 0x46, 0x23),
            on_success_container: Color32::from_rgb(0xD7, 0xF5, 0xDF),
            error: Color32::from_rgb(0xFF, 0xB4, 0xAB),
            error_container: Color32::from_rgb(0x5A, 0x1A, 0x1A),
            bg_canvas: Color32::from_rgb(0x1B, 0x12, 0x10),
            bg_rail: Color32::from_rgb(0x24, 0x18, 0x15),
            bg_card: Color32::from_rgb(0x2D, 0x1E, 0x1A),
            bg_card_inner: Color32::from_rgb(0x3A, 0x27, 0x22),
            bg_card_high: Color32::from_rgb(0x3A, 0x27, 0x22),
            bg_card_highest: Color32::from_rgb(0x4A, 0x31, 0x2A),
            border: Color32::from_rgb(0x4A, 0x31, 0x2A),
            text_primary: Color32::from_rgb(0xFF, 0xF1, 0xE6),
            text_muted: Color32::from_rgb(0xD9, 0xB8, 0xAA),
            nav_active_bg: Color32::from_rgb(0x4A, 0x26, 0x18),
            shadow_color: Color32::TRANSPARENT,
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id {
            "light" => Self::light(),
            "amoled" => Self::amoled(),
            "ocean" => Self::ocean(),
            "nord" => Self::nord(),
            "emerald" => Self::emerald(),
            "sunset" => Self::sunset(),
            _ => Self::dark(),
        }
    }
}

pub const THEME_OPTIONS: &[(&str, &str, Color32, Color32)] = &[
    (
        "light",
        "Daylight",
        Color32::from_rgb(0xF3, 0xF3, 0xFD),
        Color32::from_rgb(0x1D, 0x56, 0xC9),
    ),
    (
        "dark",
        "Midnight",
        Color32::from_rgb(0x11, 0x13, 0x1A),
        Color32::from_rgb(0x1D, 0x56, 0xC9),
    ),
    (
        "amoled",
        "AMOLED",
        Color32::from_rgb(0x00, 0x00, 0x00),
        Color32::from_rgb(0x25, 0x63, 0xEB),
    ),
    (
        "ocean",
        "Ocean",
        Color32::from_rgb(0x07, 0x16, 0x22),
        Color32::from_rgb(0x03, 0x69, 0xA1),
    ),
    (
        "nord",
        "Nord",
        Color32::from_rgb(0x2E, 0x34, 0x40),
        Color32::from_rgb(0xA6, 0xD4, 0xE2),
    ),
    (
        "emerald",
        "Emerald",
        Color32::from_rgb(0x09, 0x1A, 0x14),
        Color32::from_rgb(0x04, 0x78, 0x57),
    ),
    (
        "sunset",
        "Sunset",
        Color32::from_rgb(0x1B, 0x12, 0x10),
        Color32::from_rgb(0xC2, 0x41, 0x0C),
    ),
];

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum NavTab {
    Home,
    Connect,
    Files,
    Settings,
    About,
}

#[derive(Clone, Copy)]
pub enum MediaIcon {
    Prev,
    Play,
    Pause,
    Next,
    VolDown,
    Mute,
    VolUp,
}

pub fn apply_theme(ctx: &egui::Context, pal: Palette) {
    let mut visuals = if pal.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.window_fill = pal.bg_canvas;
    visuals.panel_fill = pal.bg_canvas;
    visuals.faint_bg_color = pal.bg_card_inner;
    visuals.extreme_bg_color = pal.bg_card_inner;
    visuals.override_text_color = Some(pal.text_primary);
    visuals.widgets.noninteractive.bg_fill = pal.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text_primary);
    visuals.widgets.inactive.bg_fill = pal.bg_card_high;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.inactive.rounding = Rounding::same(10.0);
    visuals.widgets.hovered.bg_fill = pal.nav_active_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.primary);
    visuals.widgets.hovered.rounding = Rounding::same(10.0);
    visuals.widgets.active.bg_fill = pal.nav_active_bg;
    visuals.widgets.active.rounding = Rounding::same(10.0);
    visuals.selection.bg_fill = pal.nav_active_bg;
    visuals.selection.stroke = Stroke::new(1.0_f32, pal.primary);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(SPACE_SM, SPACE_SM);
    style.spacing.button_padding = Vec2::new(14.0, 7.0);
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.bar_inner_margin = 4.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
    style.spacing.scroll.floating = true;
    style
        .text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(13.5));
    ctx.set_style(style);
}

pub fn squircle_card(fill: Color32, stroke: Color32, radius: f32) -> Frame {
    let is_light = (fill.r() as u16 + fill.g() as u16 + fill.b() as u16) > 540;
    let shadow = if is_light {
        egui::epaint::Shadow {
            offset: Vec2::new(0.0, 4.0),
            blur: 16.0,
            spread: -2.0,
            color: Color32::from_rgba_unmultiplied(0x19, 0x1B, 0x22, 12),
        }
    } else {
        egui::epaint::Shadow::NONE
    };
    Frame::none()
        .fill(fill)
        .rounding(Rounding::same(radius.max(16.0)))
        .stroke(Stroke::new(1.0_f32, stroke))
        .shadow(shadow)
        .inner_margin(Margin::same(18.0))
}

/// Soft-Depth / Airy Bento card matching Stitch DESIGN.md (ambient shadow in Light,
/// crisp tonal layering with hairline edge in Dark).
pub fn soft_card(pal: Palette, fill: Color32, stroke: Color32, radius: f32) -> Frame {
    let shadow = if pal.is_dark {
        egui::epaint::Shadow::NONE
    } else {
        egui::epaint::Shadow {
            offset: Vec2::new(0.0, 4.0),
            blur: 18.0,
            spread: -2.0,
            color: pal.shadow_color,
        }
    };
    Frame::none()
        .fill(fill)
        .rounding(Rounding::same(radius))
        .stroke(Stroke::new(1.0_f32, stroke))
        .shadow(shadow)
        .inner_margin(Margin::same(20.0))
}

pub fn status_pill(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    Frame::none()
        .fill(bg)
        .rounding(Rounding::same(99.0))
        .inner_margin(Margin::symmetric(10.0, 4.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).strong().color(fg));
        });
}

pub fn primary_btn(ui: &mut egui::Ui, pal: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .color(pal.on_primary_container)
                .strong()
                .size(13.0),
        )
        .fill(pal.primary_container)
        .rounding(Rounding::same(99.0))
        .min_size(Vec2::new(0.0, 36.0)),
    )
}

pub fn secondary_btn(ui: &mut egui::Ui, pal: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(pal.text_primary).size(12.5).strong())
            .fill(pal.bg_card_high)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .rounding(Rounding::same(99.0))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

pub fn danger_btn(ui: &mut egui::Ui, pal: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(pal.error).strong().size(12.5))
            .fill(pal.error_container)
            .stroke(Stroke::new(1.0_f32, pal.error))
            .rounding(Rounding::same(99.0))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

pub fn pill_small_btn(ui: &mut egui::Ui, pal: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(11.5).strong().color(pal.text_muted))
            .fill(pal.bg_card_high)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .rounding(Rounding::same(99.0))
            .min_size(Vec2::new(0.0, 24.0)),
    )
}

pub fn pill_progress_bar(
    ui: &mut egui::Ui,
    pal: Palette,
    fraction: f32,
    width: f32,
    height: f32,
    fill_color: Color32,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width.max(20.0), height), Sense::hover());
    let p = ui.painter();
    let r = Rounding::same(height * 0.5);
    p.rect_filled(rect, r, pal.bg_card_highest);
    let fw = (rect.width() * fraction.clamp(0.0, 1.0)).max(0.0);
    if fw > 0.0 {
        let min_fw = fw.max(height).min(rect.width());
        p.rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(min_fw, rect.height())),
            r,
            fill_color,
        );
    }
}

pub fn paint_dashed_rect(p: &egui::Painter, rect: Rect, color: Color32, radius: f32) {
    let dash = 5.0_f32;
    let gap = 4.0_f32;
    let stroke = Stroke::new(1.1_f32, color);
    let inset = radius.min(rect.width() * 0.25).min(rect.height() * 0.25);
    // Top & Bottom horizontal dashed runs
    let mut x = rect.left() + inset;
    while x < rect.right() - inset {
        let x2 = (x + dash).min(rect.right() - inset);
        p.line_segment([pos2(x, rect.top()), pos2(x2, rect.top())], stroke);
        p.line_segment([pos2(x, rect.bottom()), pos2(x2, rect.bottom())], stroke);
        x += dash + gap;
    }
    // Left & Right vertical dashed runs
    let mut y = rect.top() + inset;
    while y < rect.bottom() - inset {
        let y2 = (y + dash).min(rect.bottom() - inset);
        p.line_segment([pos2(rect.left(), y), pos2(rect.left(), y2)], stroke);
        p.line_segment([pos2(rect.right(), y), pos2(rect.right(), y2)], stroke);
        y += dash + gap;
    }
    // Clean soft corner arcs approximated with short line segments
    let corners = [
        (pos2(rect.left() + inset, rect.top() + inset), std::f32::consts::PI, std::f32::consts::PI * 1.5),
        (pos2(rect.right() - inset, rect.top() + inset), std::f32::consts::PI * 1.5, std::f32::consts::TAU),
        (pos2(rect.right() - inset, rect.bottom() - inset), 0.0, std::f32::consts::FRAC_PI_2),
        (pos2(rect.left() + inset, rect.bottom() - inset), std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
    ];
    for (center, start, end) in corners {
        let mut pts = Vec::with_capacity(5);
        for i in 0..=4 {
            let a = start + (end - start) * (i as f32 / 4.0);
            pts.push(pos2(center.x + a.cos() * inset, center.y + a.sin() * inset));
        }
        p.add(egui::Shape::line(pts, stroke));
    }
}

/// Circular Sun/Moon toggle at the bottom of the airy left rail.
pub fn draw_theme_toggle_circle(ui: &mut egui::Ui, pal: Palette) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::click());
    let fill = if resp.hovered() {
        pal.nav_active_bg
    } else {
        pal.bg_card_high
    };
    let border = if resp.hovered() { pal.primary } else { pal.border };
    let p = ui.painter();
    p.circle_filled(rect.center(), 20.5, fill);
    p.circle_stroke(rect.center(), 20.5, Stroke::new(1.0_f32, border));
    let c = rect.center();
    let fg = pal.accent;
    if pal.is_dark {
        p.circle_stroke(c, 4.8, Stroke::new(1.8_f32, fg));
        for i in 0..8 {
            let a = (i as f32) * std::f32::consts::FRAC_PI_4;
            let inner = pos2(c.x + a.cos() * 7.4, c.y + a.sin() * 7.4);
            let outer = pos2(c.x + a.cos() * 9.8, c.y + a.sin() * 9.8);
            p.line_segment([inner, outer], Stroke::new(1.6_f32, fg));
        }
    } else {
        p.circle_filled(c + Vec2::new(-0.5, 0.5), 7.2, fg);
        p.circle_filled(pos2(c.x + 2.8, c.y - 2.3), 6.2, fill);
    }
    let label = if pal.is_dark {
        "Switch to Daylight (Light)"
    } else {
        "Switch to Midnight (Dark)"
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    resp.on_hover_text(label)
}

/// Soft music note badge inside the media playback bento card.
pub fn draw_music_badge(ui: &mut egui::Ui, pal: Palette, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(13.0), pal.accent_container);
    let c = rect.center();
    let fg = pal.on_accent_container;
    let s = Stroke::new(2.0_f32, fg);
    // Crisp centered beamed eighth notes
    let lx = c.x - 4.0;
    let rx = c.x + 6.0;
    p.line_segment([pos2(lx, c.y + 5.5), pos2(lx, c.y - 6.5)], s);
    p.line_segment([pos2(rx, c.y + 3.5), pos2(rx, c.y - 8.5)], s);
    p.line_segment([pos2(lx - 0.5, c.y - 6.5), pos2(rx + 0.5, c.y - 8.5)], Stroke::new(2.6_f32, fg));
    p.circle_filled(pos2(lx - 2.6, c.y + 6.0), 3.1, fg);
    p.circle_filled(pos2(rx - 2.6, c.y + 4.0), 3.1, fg);
}

/// Paint a crisp centered vector icon for the airy 104px left navigation rail.
pub fn paint_nav_icon_at(p: &egui::Painter, rect: Rect, tab: NavTab, color: Color32) {
    let s = Stroke::new(1.7_f32, color);
    let c = rect.center();
    match tab {
        NavTab::Home => {
            p.line_segment([pos2(c.x, rect.top() + 2.0), pos2(rect.left() + 1.5, c.y)], s);
            p.line_segment([pos2(c.x, rect.top() + 2.0), pos2(rect.right() - 1.5, c.y)], s);
            p.rect_stroke(
                Rect::from_min_max(
                    pos2(rect.left() + 4.0, c.y - 0.5),
                    pos2(rect.right() - 4.0, rect.bottom() - 1.5),
                ),
                1.5,
                s,
            );
        }
        NavTab::Connect => {
            p.rect_stroke(
                Rect::from_min_max(pos2(rect.left() + 2.0, rect.top() + 2.0), pos2(c.x - 1.2, c.y - 1.2)),
                1.5,
                s,
            );
            p.rect_stroke(
                Rect::from_min_max(pos2(c.x + 1.2, rect.top() + 2.0), pos2(rect.right() - 2.0, c.y - 1.2)),
                1.5,
                s,
            );
            p.rect_stroke(
                Rect::from_min_max(pos2(rect.left() + 2.0, c.y + 1.2), pos2(c.x - 1.2, rect.bottom() - 2.0)),
                1.5,
                s,
            );
            p.rect_filled(
                Rect::from_min_max(pos2(c.x + 1.6, c.y + 1.6), pos2(rect.right() - 2.0, rect.bottom() - 2.0)),
                1.5,
                color,
            );
        }
        NavTab::Files => {
            p.rect_stroke(
                Rect::from_min_max(
                    pos2(rect.left() + 1.5, rect.top() + 4.5),
                    pos2(rect.right() - 1.5, rect.bottom() - 1.5),
                ),
                2.0,
                s,
            );
            p.line_segment(
                [pos2(rect.left() + 1.5, rect.top() + 4.5), pos2(c.x - 0.5, rect.top() + 4.5)],
                s,
            );
            p.line_segment(
                [pos2(rect.left() + 1.5, rect.top() + 2.5), pos2(c.x - 2.5, rect.top() + 2.5)],
                s,
            );
        }
        NavTab::Settings => {
            p.circle_stroke(c, 4.8, s);
            p.circle_filled(c, 1.9, color);
            for i in 0..6 {
                let a = (i as f32) * std::f32::consts::TAU / 6.0;
                p.line_segment(
                    [
                        pos2(c.x + a.cos() * 5.2, c.y + a.sin() * 5.2),
                        pos2(c.x + a.cos() * 7.2, c.y + a.sin() * 7.2),
                    ],
                    s,
                );
            }
        }
        NavTab::About => {
            p.circle_stroke(c, 6.5, s);
            p.circle_filled(pos2(c.x, c.y - 3.0), 1.2, color);
            p.line_segment([pos2(c.x, c.y - 0.4), pos2(c.x, c.y + 3.8)], s);
        }
    }
}

/// Visual theme swatch grid shared by Onboarding and Settings > Appearance.
/// Returns the newly clicked theme id, if any.
pub fn draw_theme_swatch_grid(
    ui: &mut egui::Ui,
    pal: Palette,
    current_theme_id: &str,
) -> Option<&'static str> {
    let mut picked: Option<&'static str> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(SPACE_SM, SPACE_SM);
        for &(id, label, bg_swatch, accent_swatch) in THEME_OPTIONS {
            let selected = current_theme_id == id;
            let preview_pal = Palette::from_id(id);
            let card_fill = if selected {
                pal.nav_active_bg
            } else {
                pal.bg_card_high
            };
            let stroke = Stroke::new(
                if selected { 2.0_f32 } else { 1.0_f32 },
                if selected { pal.primary } else { pal.border },
            );
            let resp = Frame::none()
                .fill(card_fill)
                .stroke(stroke)
                .rounding(Rounding::same(12.0))
                .inner_margin(Margin::same(10.0))
                .show(ui, |ui| {
                    ui.set_width(114.0);
                    ui.vertical(|ui| {
                        // Mini live preview card swatch
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::new(94.0, 36.0), Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(r, Rounding::same(7.0), bg_swatch);
                        p.rect_stroke(
                            r,
                            Rounding::same(7.0),
                            Stroke::new(1.0_f32, preview_pal.border),
                        );
                        // Tiny rail bar + accent pill + text line
                        let rail = Rect::from_min_max(r.min, pos2(r.left() + 20.0, r.bottom()));
                        p.rect_filled(rail, Rounding::same(7.0), preview_pal.bg_rail);
                        p.rect_filled(
                            Rect::from_min_size(pos2(r.left() + 28.0, r.top() + 8.0), Vec2::new(40.0, 6.0)),
                            Rounding::same(3.0),
                            accent_swatch,
                        );
                        p.rect_filled(
                            Rect::from_min_size(pos2(r.left() + 28.0, r.top() + 20.0), Vec2::new(54.0, 5.0)),
                            Rounding::same(2.5),
                            preview_pal.text_muted,
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(label)
                                    .size(12.0)
                                    .strong()
                                    .color(if selected {
                                        pal.primary
                                    } else {
                                        pal.text_primary
                                    }),
                            );
                            if selected {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let (dr, _) =
                                            ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                        ui.painter().circle_filled(dr.center(), 4.0, pal.primary);
                                    },
                                );
                            }
                        });
                    });
                })
                .response
                .interact(Sense::click());
            if resp.clicked() {
                picked = Some(id);
            }
        }
    });
    picked
}

/// Brand squircle matching `assets/logo.svg`.
pub fn draw_logo_mark(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_logo_mark(ui.painter(), rect);
}

pub fn paint_logo_mark(p: &egui::Painter, rect: Rect) {
    let scale = rect.width() / 38.0;
    p.rect_filled(
        rect,
        Rounding::same(10.0 * scale),
        Color32::from_rgb(0x1D, 0x56, 0xC9),
    );
    let c = rect.center();
    let s = Stroke::new((2.2 * scale).max(1.2), Color32::WHITE);
    p.rect_stroke(
        Rect::from_center_size(
            c + Vec2::new(-5.0 * scale, 0.0),
            Vec2::new(12.0 * scale, 7.5 * scale),
        ),
        3.75 * scale,
        s,
    );
    p.rect_stroke(
        Rect::from_center_size(
            c + Vec2::new(5.0 * scale, 0.0),
            Vec2::new(12.0 * scale, 7.5 * scale),
        ),
        3.75 * scale,
        s,
    );
    p.line_segment(
        [
            c + Vec2::new(-3.0 * scale, 0.0),
            c + Vec2::new(3.0 * scale, 0.0),
        ],
        s,
    );
    let dot = pos2(rect.right() - 8.5 * scale, rect.top() + 8.5 * scale);
    p.circle_filled(dot, 3.6 * scale, Color32::from_rgb(0xE0, 0x7A, 0x2B));
    p.circle_stroke(
        dot,
        3.6 * scale,
        Stroke::new((1.1 * scale).max(0.8), Color32::WHITE),
    );
}

#[allow(dead_code)]
pub fn draw_nav_icon(ui: &mut egui::Ui, tab: NavTab, color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
    paint_nav_icon_at(ui.painter(), r, tab, color);
}

pub fn file_type_badge(ui: &mut egui::Ui, pal: Palette, file_name: &str) {
    let ext = Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (label, bg, fg) = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" => (
            "IMG",
            if pal.is_dark {
                Color32::from_rgb(0x1E, 0x3A, 0x5F)
            } else {
                Color32::from_rgb(0xD9, 0xEB, 0xFF)
            },
            if pal.is_dark {
                Color32::from_rgb(0x90, 0xCA, 0xF9)
            } else {
                Color32::from_rgb(0x0D, 0x47, 0xA1)
            },
        ),
        "mp4" | "mkv" | "mov" | "avi" | "webm" => (
            "VID",
            if pal.is_dark {
                Color32::from_rgb(0x3D, 0x22, 0x54)
            } else {
                Color32::from_rgb(0xEE, 0xDF, 0xFF)
            },
            if pal.is_dark {
                Color32::from_rgb(0xCE, 0x93, 0xD8)
            } else {
                Color32::from_rgb(0x6A, 0x1B, 0x9A)
            },
        ),
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" => (
            "AUD",
            if pal.is_dark {
                Color32::from_rgb(0x1A, 0x47, 0x3F)
            } else {
                Color32::from_rgb(0xD2, 0xF4, 0xEC)
            },
            if pal.is_dark {
                Color32::from_rgb(0x80, 0xCB, 0xC4)
            } else {
                Color32::from_rgb(0x00, 0x69, 0x5C)
            },
        ),
        "pdf" => ("PDF", pal.error_container, pal.error),
        "zip" | "tar" | "gz" | "7z" | "rar" => ("ZIP", pal.warning_bg, pal.warning_fg),
        "apk" => ("APK", pal.success_container, pal.success),
        "doc" | "docx" | "txt" | "md" | "rtf" => ("DOC", pal.nav_active_bg, pal.primary),
        _ => ("FILE", pal.bg_card_high, pal.text_muted),
    };

    let (rect, _) = ui.allocate_exact_size(Vec2::new(40.0, 26.0), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(7.0), bg);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::monospace(10.0),
        fg,
    );
}

pub fn draw_indeterminate_bar(ui: &mut egui::Ui, pal: Palette, size: Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(size.y / 2.0), pal.bg_card_high);
    let t = ui.ctx().input(|i| i.time) as f32;
    let phase = (t * 0.9) % 1.0;
    let seg_w = rect.width() * 0.32;
    let start_x = rect.left() - seg_w + phase * (rect.width() + seg_w);
    let seg = Rect::from_min_max(
        pos2(start_x.max(rect.left()), rect.top()),
        pos2((start_x + seg_w).min(rect.right()), rect.bottom()),
    );
    if seg.width() > 0.0 {
        p.rect_filled(seg, Rounding::same(size.y / 2.0), pal.primary_container);
    }
    ui.ctx().request_repaint();
}

pub fn media_icon_btn(
    ui: &mut egui::Ui,
    pal: Palette,
    icon: MediaIcon,
    primary: bool,
    tooltip: &str,
) -> egui::Response {
    let size = if primary {
        Vec2::splat(38.0)
    } else {
        Vec2::splat(32.0)
    };
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if primary {
        if resp.hovered() {
            pal.primary
        } else {
            pal.primary_container
        }
    } else if resp.hovered() {
        pal.nav_active_bg
    } else {
        pal.bg_card_high
    };
    let fg = if primary {
        if resp.hovered() && pal.is_dark {
            Color32::BLACK
        } else {
            pal.on_primary_container
        }
    } else {
        pal.text_primary
    };

    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(size.y / 2.0), fill);
    if !primary {
        p.rect_stroke(
            rect,
            Rounding::same(size.y / 2.0),
            Stroke::new(1.0_f32, pal.border),
        );
    }

    let c = rect.center();
    let s = Stroke::new(1.8_f32, fg);
    match icon {
        MediaIcon::Prev => {
            p.line_segment([pos2(c.x - 5.5, c.y - 5.5), pos2(c.x - 5.5, c.y + 5.5)], s);
            p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(c.x - 3.5, c.y),
                    pos2(c.x + 5.5, c.y - 5.5),
                    pos2(c.x + 5.5, c.y + 5.5),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        MediaIcon::Play => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(c.x - 4.0, c.y - 6.5),
                    pos2(c.x - 4.0, c.y + 6.5),
                    pos2(c.x + 7.0, c.y),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        MediaIcon::Pause => {
            p.rect_filled(
                Rect::from_center_size(pos2(c.x - 3.5, c.y), Vec2::new(3.8, 13.0)),
                1.0,
                fg,
            );
            p.rect_filled(
                Rect::from_center_size(pos2(c.x + 3.5, c.y), Vec2::new(3.8, 13.0)),
                1.0,
                fg,
            );
        }
        MediaIcon::Next => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(c.x - 5.5, c.y - 5.5),
                    pos2(c.x - 5.5, c.y + 5.5),
                    pos2(c.x + 3.5, c.y),
                ],
                fg,
                Stroke::NONE,
            ));
            p.line_segment([pos2(c.x + 5.5, c.y - 5.5), pos2(c.x + 5.5, c.y + 5.5)], s);
        }
        MediaIcon::VolDown => {
            draw_speaker(p, c - Vec2::new(3.0, 0.0), fg);
            p.line_segment([pos2(c.x + 3.0, c.y), pos2(c.x + 8.0, c.y)], s);
        }
        MediaIcon::VolUp => {
            draw_speaker(p, c - Vec2::new(3.0, 0.0), fg);
            p.line_segment([pos2(c.x + 3.0, c.y), pos2(c.x + 8.5, c.y)], s);
            p.line_segment([pos2(c.x + 5.75, c.y - 2.75), pos2(c.x + 5.75, c.y + 2.75)], s);
        }
        MediaIcon::Mute => {
            draw_speaker(p, c - Vec2::new(3.0, 0.0), fg);
            p.line_segment([pos2(c.x + 3.0, c.y - 2.8), pos2(c.x + 8.0, c.y + 2.8)], s);
            p.line_segment([pos2(c.x + 8.0, c.y - 2.8), pos2(c.x + 3.0, c.y + 2.8)], s);
        }
    }

    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip));
    resp.on_hover_text(tooltip)
}

fn draw_speaker(p: &egui::Painter, c: Pos2, fg: Color32) {
    p.rect_filled(
        Rect::from_center_size(pos2(c.x - 3.5, c.y), Vec2::new(3.8, 5.0)),
        0.5,
        fg,
    );
    p.add(egui::Shape::convex_polygon(
        vec![
            pos2(c.x - 2.2, c.y - 2.2),
            pos2(c.x + 2.2, c.y - 5.5),
            pos2(c.x + 2.2, c.y + 5.5),
            pos2(c.x - 2.2, c.y + 2.2),
        ],
        fg,
        Stroke::NONE,
    ));
}

pub fn relative_age(ts: u64) -> String {
    let diff = unix_now().saturating_sub(ts);
    if diff < 10 {
        "Just now".to_string()
    } else if diff < 60 {
        format!("{diff}s ago")
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else {
        format!("{}h ago", diff / 3600)
    }
}

pub fn truncate_middle(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars || max_chars < 6 {
        return s.to_string();
    }
    let head_len = (max_chars - 1) * 2 / 3;
    let tail_len = max_chars - 1 - head_len;
    let head: String = s.chars().take(head_len).collect();
    let tail: String = s.chars().skip(count - tail_len).collect();
    format!("{head}…{tail}")
}

pub fn current_os_name() -> &'static str {
    if cfg!(target_os = "linux") {
        "Linux"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Windows"
    }
}

pub fn is_invalid_lan_ip(ip: &str) -> bool {
    let t = ip.trim();
    t.is_empty() || t == "127.0.0.1" || t == "0.0.0.0" || t == "::1"
}
