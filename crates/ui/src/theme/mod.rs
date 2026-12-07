pub mod animator;
pub mod templates;
pub mod theme_manager;
use gpui::{ColorExt, Hsla, Rgba, SharedString, hsla_to_rgba, rgb_to_hsla};
use serde::{Deserialize, Serialize};
pub use templates::{
    AppTheme, GtkApps, QtApps, TemplateEngine, TemplatePlugin, TemplatePluginManager,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Theme {
    pub mode: ThemeMode,
    #[serde(skip)]
    pub light_mode_mix: Option<f32>,
    #[serde(default = "default_font_family")]
    pub font_family: String,
    pub background_color: Color,
    pub background_color_alt: Color,
    pub surface_color: Color,
    pub foreground_color: Color,
    pub foreground_color_muted: Color,
    pub accent_color: Color,
    pub red_color: Color,
    pub green_color: Color,
}

fn default_font_family() -> String {
    "Geist".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            mode: ThemeMode::Dark,
            light_mode_mix: None,
            font_family: "Geist".to_string(),
            background_color: Color::from("#000000"),
            background_color_alt: Color::from("#1A1A1A"),
            surface_color: Color::from("#2D2D2D"),
            foreground_color: Color::from("#FFFFFF"),
            foreground_color_muted: Color::from("#AAAAAA"),
            accent_color: Color::from("#007BFF"),
            red_color: Color::from("#FF0000"),
            green_color: Color::from("#00FF00"),
        }
    }
}

impl Theme {
    pub fn light_mix(&self) -> f32 {
        self.light_mode_mix
            .unwrap_or(if self.mode == ThemeMode::Light {
                1.0
            } else {
                0.0
            })
    }

    pub fn with_mode(mut self, dark: bool) -> Self {
        let mode = if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        if self.mode == mode {
            return self;
        }
        self.mode = mode;
        let colors = if dark {
            ["#09090B", "#18181B", "#27272A", "#FAFAFA", "#A1A1AA"]
        } else {
            ["#FAFAFA", "#B8C0CC", "#D0D6DF", "#18181B", "#71717A"]
        };
        self.background_color = Color::from(colors[0]);
        self.background_color_alt = Color::from(colors[1]);
        self.surface_color = Color::from(colors[2]);
        self.foreground_color = Color::from(colors[3]);
        self.foreground_color_muted = Color::from(colors[4]);
        self
    }

    pub fn from_wallpaper(rgb: [u8; 3], dark: bool, font: String) -> Self {
        let color = rgb_to_hsla(Rgba::new(
            rgb[0] as f32 / 255.0,
            rgb[1] as f32 / 255.0,
            rgb[2] as f32 / 255.0,
            1.0,
        ));
        let to_color = |saturation: f32, lightness: f32| {
            let rgba = gpui::hsla_to_rgba(gpui::hsla(
                color.hue.into_positive_degrees() / 360.0,
                saturation,
                lightness,
                1.0,
            ));
            Color::new(format!(
                "#{:02X}{:02X}{:02X}",
                (rgba.red * 255.0).round() as u8,
                (rgba.green * 255.0).round() as u8,
                (rgba.blue * 255.0).round() as u8
            ))
        };
        let mut theme = Self::default().with_mode(dark);
        theme.font_family = font;
        theme.accent_color = to_color(
            color.saturation.clamp(0.4, 0.8),
            if dark { 0.65 } else { 0.4 },
        );
        theme.background_color = to_color(0.12, if dark { 0.055 } else { 0.98 });
        theme.background_color_alt = to_color(0.14, if dark { 0.09 } else { 0.74 });
        theme.surface_color = to_color(0.12, if dark { 0.16 } else { 0.84 });
        theme
    }

    pub fn font_family(&self) -> SharedString {
        if self.font_family.is_empty() {
            SharedString::from("Geist")
        } else {
            SharedString::from(self.font_family.clone())
        }
    }
    pub fn background(&self) -> Hsla {
        self.background_color.to_hsla()
    }

    pub fn background_alt(&self) -> Hsla {
        self.background_color_alt.to_hsla()
    }

    pub fn surface(&self) -> Hsla {
        self.surface_color.to_hsla()
    }

    pub fn foreground(&self) -> Hsla {
        self.foreground_color.to_hsla()
    }

    pub fn foreground_muted(&self) -> Hsla {
        self.foreground_color_muted.to_hsla()
    }

    pub fn accent(&self) -> Hsla {
        self.accent_color.to_hsla()
    }

    pub fn red(&self) -> Hsla {
        self.red_color.to_hsla()
    }

    pub fn green(&self) -> Hsla {
        self.green_color.to_hsla()
    }

    pub fn yellow(&self) -> Hsla {
        parse_hex_to_hsla("#E5A93C")
    }

    pub fn on_accent(&self) -> Hsla {
        fn luminance(color: Hsla) -> f32 {
            let color = hsla_to_rgba(color);
            let linear = |channel: f32| {
                if channel <= 0.04045 {
                    channel / 12.92
                } else {
                    ((channel + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(color.red) + 0.7152 * linear(color.green) + 0.0722 * linear(color.blue)
        }
        let accent = luminance(self.accent());
        let foreground = self.foreground();
        let background = self.background();
        let contrast = |color| {
            let value = luminance(color);
            (accent.max(value) + 0.05) / (accent.min(value) + 0.05)
        };
        let mut text = if contrast(background) > contrast(foreground) {
            background
        } else {
            foreground
        };
        text.alpha = 1.0;
        text
    }

    pub fn primary(&self) -> Hsla {
        self.accent()
    }

    pub fn on_primary(&self) -> Hsla {
        self.on_accent()
    }

    pub fn primary_container(&self) -> Hsla {
        tint(
            self.surface(),
            self.primary(),
            if self.mode == ThemeMode::Light {
                0.28
            } else {
                0.22
            },
        )
    }

    pub fn on_primary_container(&self) -> Hsla {
        if self.mode == ThemeMode::Light {
            tint(self.primary(), parse_hex_to_hsla("#000000"), 0.35)
        } else {
            tint(self.primary(), parse_hex_to_hsla("#FFFFFF"), 0.35)
        }
    }

    pub fn secondary(&self) -> Hsla {
        tint(self.primary(), self.foreground_muted(), 0.5)
    }

    pub fn secondary_container(&self) -> Hsla {
        tint(self.surface(), self.secondary(), 0.2)
    }

    pub fn on_secondary_container(&self) -> Hsla {
        self.foreground()
    }

    pub fn surface_container_lowest(&self) -> Hsla {
        tint(self.surface(), self.background(), 0.6)
    }

    pub fn surface_container_low(&self) -> Hsla {
        tint(self.surface(), self.background(), 0.3)
    }

    pub fn surface_container(&self) -> Hsla {
        self.surface()
    }

    pub fn surface_container_high(&self) -> Hsla {
        tint(
            self.surface(),
            self.foreground(),
            if self.mode == ThemeMode::Light {
                0.04
            } else {
                0.07
            },
        )
    }

    pub fn surface_container_highest(&self) -> Hsla {
        tint(
            self.surface(),
            self.foreground(),
            if self.mode == ThemeMode::Light {
                0.08
            } else {
                0.14
            },
        )
    }

    pub fn outline(&self) -> Hsla {
        tint(
            self.surface(),
            self.foreground_muted(),
            if self.mode == ThemeMode::Light {
                0.45
            } else {
                0.35
            },
        )
    }

    pub fn outline_variant(&self) -> Hsla {
        tint(
            self.surface(),
            self.foreground_muted(),
            if self.mode == ThemeMode::Light {
                0.20
            } else {
                0.15
            },
        )
    }

    pub fn on_surface_variant(&self) -> Hsla {
        self.foreground_muted()
    }

    pub fn hover_layer(&self, base: Hsla) -> Hsla {
        tint(base, self.foreground(), 0.08)
    }

    pub fn pressed_layer(&self, base: Hsla) -> Hsla {
        tint(base, self.foreground(), 0.14)
    }

    pub fn primary_hover(&self) -> Hsla {
        tint(self.primary(), self.on_primary(), 0.08)
    }

    pub fn primary_pressed(&self) -> Hsla {
        tint(self.primary(), self.on_primary(), 0.14)
    }
}

pub fn sync_gpui_component_theme(theme: &Theme, cx: &mut gpui::App) {
    if cx.try_global::<gpui_component::Theme>().is_none() {
        return;
    }

    let target_mode = match theme.mode {
        ThemeMode::Dark => gpui_component::ThemeMode::Dark,
        ThemeMode::Light => gpui_component::ThemeMode::Light,
    };
    if gpui_component::Theme::global(cx).mode != target_mode {
        gpui_component::Theme::change(target_mode, None, cx);
    }

    let bg = theme.surface_container_low();
    let surface = theme.surface_container();
    let surface_hi = theme.surface_container_high();
    let surface_top = theme.surface_container_highest();
    let fg = opaque(theme.foreground());
    let fg_muted = opaque(theme.foreground_muted());
    let primary = theme.primary();
    let primary_fg = theme.on_primary();
    let primary_hover = theme.primary_hover();
    let primary_active = theme.primary_pressed();
    let border = theme.outline_variant();
    let danger = theme.red();
    let success = theme.green();
    let warning = theme.yellow();
    let font = theme.font_family();

    gpui_component::Theme::update(cx, |gc| {
        gc.font_family = font;
        gc.radius = gpui::px(SHAPE_SM);
        gc.radius_lg = gpui::px(SHAPE_MD);

        let c = &mut gc.colors;
        c.background = bg;
        c.foreground = fg;
        c.muted = surface;
        c.muted_foreground = fg_muted;
        c.border = border;
        c.input = border;
        c.ring = primary;
        c.caret = primary;
        c.selection = primary.opacity(0.25);

        c.primary = primary;
        c.primary_hover = primary_hover;
        c.primary_active = primary_active;
        c.primary_foreground = primary_fg;
        c.button_primary = primary;
        c.button_primary_hover = primary_hover;
        c.button_primary_active = primary_active;
        c.button_primary_foreground = primary_fg;

        c.button = surface_hi;
        c.button_hover = surface_top;
        c.button_active = surface_top;
        c.button_foreground = fg;

        c.secondary = surface_hi;
        c.secondary_hover = surface_top;
        c.secondary_active = surface_top;
        c.secondary_foreground = fg;
        c.button_secondary = surface_hi;
        c.button_secondary_hover = surface_top;
        c.button_secondary_active = surface_top;
        c.button_secondary_foreground = fg;

        c.accent = theme.primary_container();
        c.accent_foreground = theme.on_primary_container();

        c.popover = surface;
        c.popover_foreground = fg;
        c.list = surface;
        c.list_hover = surface_hi;
        c.list_active = theme.primary_container();
        c.list_active_border = primary;
        c.list_even = bg;
        c.list_head = bg;

        c.danger = danger;
        c.danger_hover = tint(danger, fg, 0.08);
        c.danger_active = tint(danger, fg, 0.14);
        c.danger_foreground = fg;
        c.button_danger = c.danger;
        c.button_danger_hover = c.danger_hover;
        c.button_danger_active = c.danger_active;
        c.button_danger_foreground = c.danger_foreground;

        c.success = success;
        c.success_hover = tint(success, fg, 0.08);
        c.success_active = tint(success, fg, 0.14);
        c.success_foreground = bg;
        c.button_success = c.success;
        c.button_success_hover = c.success_hover;
        c.button_success_active = c.success_active;
        c.button_success_foreground = c.success_foreground;

        c.warning = warning;
        c.warning_hover = tint(warning, fg, 0.08);
        c.warning_active = tint(warning, fg, 0.14);
        c.warning_foreground = bg;

        c.switch = surface_top;
        c.switch_thumb = fg;
        c.slider_bar = primary;
        c.slider_thumb = fg;
        c.progress_bar = primary;
        c.overlay = theme.background().opacity(0.6);
        c.scrollbar = gpui::transparent_black();
        c.scrollbar_thumb = fg_muted.opacity(0.35);
        c.scrollbar_thumb_hover = fg_muted.opacity(0.6);
    });
}

pub const SHAPE_XS: f32 = 4.0;
pub const SHAPE_SM: f32 = 8.0;
pub const SHAPE_MD: f32 = 12.0;
pub const SHAPE_LG: f32 = 16.0;
pub const SHAPE_XL: f32 = 28.0;
pub const SHAPE_FULL: f32 = 9999.0;

pub fn opaque(mut color: Hsla) -> Hsla {
    color.alpha = 1.0;
    color
}

pub fn tint(base: Hsla, color: Hsla, amount: f32) -> Hsla {
    let base = gpui::hsla_to_rgba(base);
    let color = gpui::hsla_to_rgba(color);
    let amount = (amount * color.alpha).clamp(0.0, 1.0);
    gpui::rgb_to_hsla(gpui::Rgba::new(
        base.red + (color.red - base.red) * amount,
        base.green + (color.green - base.green) * amount,
        base.blue + (color.blue - base.blue) * amount,
        1.0,
    ))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Color {
    pub hex: String,
}

impl Color {
    pub fn new(hex: impl Into<String>) -> Self {
        Self { hex: hex.into() }
    }

    pub fn to_hsla(&self) -> Hsla {
        parse_hex_to_hsla(&self.hex)
    }
}

impl From<&str> for Color {
    fn from(s: &str) -> Self {
        Color::new(s)
    }
}

impl From<String> for Color {
    fn from(s: String) -> Self {
        Color::new(s)
    }
}

pub fn parse_hex_to_hsla(hex: &str) -> Hsla {
    let hex = hex.trim_start_matches('#');
    let (r, g, b, a) = match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).unwrap_or(0);
            let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).unwrap_or(0);
            let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).unwrap_or(0);
            (r, g, b, 255)
        }
        4 => {
            let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).unwrap_or(0);
            let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).unwrap_or(0);
            let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).unwrap_or(0);
            let a = u8::from_str_radix(&hex[3..4].repeat(2), 16).unwrap_or(255);
            (r, g, b, a)
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
            let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
            let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
            (r, g, b, 255)
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
            let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
            let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
            let a = u8::from_str_radix(&hex[6..8], 16).unwrap_or(255);
            (r, g, b, a)
        }
        _ => (0, 0, 0, 255),
    };

    rgb_to_hsla(Rgba::new(
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        a as f32 / 255.0,
    ))
}

impl gpui::Global for Theme {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_mode_is_independent_of_the_selected_palette() {
        let theme = Theme {
            accent_color: Color::from("#B23388"),
            ..Theme::default()
        };
        let light = theme.clone().with_mode(false);
        assert_eq!(light.mode, ThemeMode::Light);
        assert_eq!(light.accent_color, theme.accent_color);
        assert_ne!(light.background_color, theme.background_color);
        let dark = light.with_mode(true);
        assert_eq!(dark.mode, ThemeMode::Dark);
        assert_eq!(dark.accent_color, theme.accent_color);
    }

    #[test]
    fn dynamic_palette_changes_with_wallpaper_and_respects_mode() {
        let warm = Theme::from_wallpaper([210, 70, 40], true, "Geist".into());
        let cool = Theme::from_wallpaper([40, 70, 210], true, "Geist".into());
        let light = Theme::from_wallpaper([210, 70, 40], false, "Geist".into());
        assert_ne!(warm.accent_color, cool.accent_color);
        assert_eq!(warm.mode, ThemeMode::Dark);
        assert_eq!(light.mode, ThemeMode::Light);
        assert!(warm.background().lightness < warm.foreground().lightness);
        assert!(light.background().lightness > light.foreground().lightness);
    }

    #[test]
    fn light_mode_surfaces_have_distinct_contrast() {
        let default_light = Theme::default().with_mode(false);
        assert_eq!(default_light.mode, ThemeMode::Light);
        assert!(default_light.background().lightness > default_light.surface().lightness);
        assert!(default_light.surface().lightness > default_light.background_alt().lightness);
        assert!(
            default_light.background().lightness - default_light.background_alt().lightness >= 0.15
        );

        let dynamic_light = Theme::from_wallpaper([100, 180, 120], false, "Geist".into());
        assert_eq!(dynamic_light.mode, ThemeMode::Light);
        assert!(dynamic_light.background().lightness > dynamic_light.surface().lightness);
        assert!(dynamic_light.surface().lightness > dynamic_light.background_alt().lightness);
        assert!(
            dynamic_light.background().lightness - dynamic_light.background_alt().lightness >= 0.15
        );
    }
}
