use crate::config::ThemeMode;
use egui::{Color32, Margin, Rounding, Stroke, Style, Visuals};
use windows::core::w;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub canvas: Color32,
    pub surface: Color32,
    pub surface_recessed: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub ink_primary: Color32,
    pub ink_secondary: Color32,
    pub ink_button_on_accent: Color32,
    pub ink_button_on_core: Color32,
    pub core_primary: Color32,
    pub core_primary_hover: Color32,
    pub status_active: Color32,
    pub status_paused: Color32,
    pub accent_anchor: Color32,
    pub accent_anchor_soft: Color32,
    pub error: Color32,
    pub error_soft: Color32,
}

pub fn windows_uses_dark_theme() -> bool {
    let mut value: u32 = 1;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let res = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut std::ffi::c_void),
            Some(&mut size),
        )
    };
    res.is_ok() && value == 0
}

pub fn resolved_theme_mode(mode: ThemeMode) -> ThemeMode {
    match mode {
        ThemeMode::Light => ThemeMode::Light,
        ThemeMode::Dark => ThemeMode::Dark,
        ThemeMode::System => {
            if windows_uses_dark_theme() {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            }
        }
    }
}

impl ThemePalette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match resolved_theme_mode(mode) {
            ThemeMode::Light => Self {
                canvas: Color32::from_rgb(241, 244, 248),
                surface: Color32::from_rgb(255, 255, 255),
                surface_recessed: Color32::from_rgb(234, 234, 234),
                border: Color32::from_rgb(226, 226, 226),
                border_strong: Color32::from_rgb(194, 194, 194),
                ink_primary: Color32::from_rgb(27, 27, 27),
                ink_secondary: Color32::from_rgb(93, 93, 93),
                ink_button_on_accent: Color32::from_rgb(255, 255, 255),
                ink_button_on_core: Color32::from_rgb(255, 255, 255),
                core_primary: Color32::from_rgb(36, 36, 36),
                core_primary_hover: Color32::from_rgb(56, 56, 56),
                status_active: Color32::from_rgb(15, 123, 15),
                status_paused: Color32::from_rgb(97, 97, 97),
                accent_anchor: Color32::from_rgb(0, 103, 192),
                accent_anchor_soft: Color32::from_rgb(235, 244, 252),
                error: Color32::from_rgb(196, 43, 28),
                error_soft: Color32::from_rgb(253, 231, 233),
            },
            ThemeMode::Dark | ThemeMode::System => Self {
                canvas: Color32::from_rgb(32, 32, 32),
                surface: Color32::from_rgb(43, 43, 43),
                surface_recessed: Color32::from_rgb(26, 26, 26),
                border: Color32::from_rgb(58, 58, 58),
                border_strong: Color32::from_rgb(86, 86, 86),
                ink_primary: Color32::from_rgb(243, 243, 243),
                ink_secondary: Color32::from_rgb(181, 181, 181),
                ink_button_on_accent: Color32::from_rgb(20, 20, 20),
                ink_button_on_core: Color32::from_rgb(24, 24, 24),
                core_primary: Color32::from_rgb(230, 230, 230),
                core_primary_hover: Color32::from_rgb(208, 208, 208),
                status_active: Color32::from_rgb(108, 203, 95),
                status_paused: Color32::from_rgb(160, 160, 160),
                accent_anchor: Color32::from_rgb(96, 205, 255),
                accent_anchor_soft: Color32::from_rgb(26, 52, 71),
                error: Color32::from_rgb(255, 153, 164),
                error_soft: Color32::from_rgb(68, 39, 38),
            },
        }
    }
}

pub fn install_windows_fonts(ctx: &egui::Context) {
    let Some(root) = std::env::var_os("WINDIR") else {
        return;
    };
    let path = std::path::PathBuf::from(root)
        .join("Fonts")
        .join("segoeui.ttf");
    if let Ok(data) = std::fs::read(&path) {
        let mut fonts = egui::FontDefinitions::default();
        fonts
            .font_data
            .insert("Segoe UI".into(), egui::FontData::from_owned(data));
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "Segoe UI".into());
        if let Some(icon_dir) = path.parent() {
            if let Ok(data) = std::fs::read(icon_dir.join("segmdl2.ttf")) {
                fonts
                    .font_data
                    .insert("Windows icons".into(), egui::FontData::from_owned(data));
                fonts
                    .families
                    .entry(egui::FontFamily::Proportional)
                    .or_default()
                    .insert(1, "Windows icons".into());
            }
        }
        ctx.set_fonts(fonts);
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) -> ThemePalette {
    let resolved = resolved_theme_mode(mode);
    let p = ThemePalette::for_mode(resolved);
    let cache_id = egui::Id::new("pinflow_applied_theme");
    let already_applied = ctx
        .data_mut(|d| d.get_temp::<ThemeMode>(cache_id))
        .is_some_and(|prev| prev == resolved);
    if already_applied {
        return p;
    }

    let mut visuals = match resolved {
        ThemeMode::Light | ThemeMode::System => Visuals::light(),
        ThemeMode::Dark => Visuals::dark(),
    };

    let r_sm = Rounding::same(5.0);
    let r_md = Rounding::same(8.0);

    visuals.panel_fill = p.canvas;
    visuals.window_fill = p.surface;
    visuals.extreme_bg_color = p.surface_recessed;
    visuals.faint_bg_color = p.surface_recessed;
    visuals.override_text_color = Some(p.ink_primary);
    visuals.selection.bg_fill = p.accent_anchor_soft;
    visuals.selection.stroke = Stroke::new(1.5_f32, p.accent_anchor);

    visuals.widgets.noninteractive.bg_fill = p.surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.ink_primary);
    visuals.widgets.noninteractive.rounding = r_md;

    visuals.widgets.inactive.bg_fill = p.border_strong;
    visuals.widgets.inactive.weak_bg_fill = p.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.ink_primary);
    visuals.widgets.inactive.rounding = r_sm;

    visuals.widgets.hovered.bg_fill = p.surface_recessed;
    visuals.widgets.hovered.weak_bg_fill = p.surface_recessed;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.ink_primary);
    visuals.widgets.hovered.rounding = r_sm;

    visuals.widgets.active.bg_fill = p.accent_anchor_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_anchor_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, p.accent_anchor);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.ink_primary);
    visuals.widgets.active.rounding = r_sm;

    visuals.window_rounding = r_md;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);

    let mut style = Style { visuals, ..Default::default() };
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.window_margin = Margin::same(16.0);
    let mut scroll = egui::style::ScrollStyle::solid();
    scroll.floating = false;
    scroll.bar_width = 9.0;
    scroll.handle_min_length = 28.0;
    scroll.bar_inner_margin = 4.0;
    scroll.bar_outer_margin = 3.0;
    style.spacing.scroll = scroll;
    ctx.set_style(style);
    ctx.data_mut(|d| d.insert_temp(cache_id, resolved));

    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relative_luminance(c: Color32) -> f64 {
        let channel = |v: u8| -> f64 {
            let s = (v as f64) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    fn contrast_ratio(a: Color32, b: Color32) -> f64 {
        let l1 = relative_luminance(a);
        let l2 = relative_luminance(b);
        let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn both_themes_meet_wcag_aa_contrast() {
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let p = ThemePalette::for_mode(mode);
            assert!(contrast_ratio(p.ink_primary, p.canvas) >= 4.5);
            assert!(contrast_ratio(p.ink_primary, p.surface) >= 4.5);
            assert!(contrast_ratio(p.ink_primary, p.surface_recessed) >= 4.5);
            assert!(contrast_ratio(p.ink_secondary, p.canvas) >= 4.5);
            assert!(contrast_ratio(p.ink_secondary, p.surface) >= 4.5);
            assert!(contrast_ratio(p.ink_button_on_core, p.core_primary) >= 4.5);
            assert!(contrast_ratio(p.ink_button_on_accent, p.accent_anchor) >= 4.5);
            assert!(contrast_ratio(p.accent_anchor, p.surface) >= 4.5);
            assert!(contrast_ratio(p.status_active, p.surface) >= 4.5);
            assert!(contrast_ratio(p.error, p.surface) >= 4.5);
            assert!(contrast_ratio(p.error, p.error_soft) >= 4.5);
        }
    }
}
