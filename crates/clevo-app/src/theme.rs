use rune::Color;
use rune::tok::{Family, TextStyle};

const fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color { r, g, b, a: 1.0 }
}

const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color { r, g, b, a }
}

const UI_FONT: Family = Family::Named("Microsoft YaHei UI, Segoe UI");

pub const FONT_CARD_TITLE: TextStyle = TextStyle::new(14.0, 600.0).family(UI_FONT);
pub const FONT_BODY: TextStyle = TextStyle::new(13.0, 400.0).family(UI_FONT);
pub const FONT_CAPTION: TextStyle = TextStyle::new(12.0, 400.0).family(UI_FONT);
pub const FONT_MONO_VAL: TextStyle = TextStyle::new(12.0, 600.0)
    .family(UI_FONT)
    .features("tnum");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AccentPalette {
    pub name: &'static str,
    pub light: Color,
    pub dark: Color,
}

pub const ACCENTS: [AccentPalette; 6] = [
    AccentPalette {
        name: "钴蓝",
        light: rgb(0.11, 0.39, 0.88),
        dark: rgb(0.42, 0.65, 1.0),
    },
    AccentPalette {
        name: "青碧",
        light: rgb(0.05, 0.56, 0.52),
        dark: rgb(0.28, 0.80, 0.75),
    },
    AccentPalette {
        name: "靛紫",
        light: rgb(0.42, 0.28, 0.86),
        dark: rgb(0.67, 0.56, 1.0),
    },
    AccentPalette {
        name: "琥珀",
        light: rgb(0.80, 0.43, 0.04),
        dark: rgb(0.96, 0.65, 0.22),
    },
    AccentPalette {
        name: "森绿",
        light: rgb(0.13, 0.54, 0.27),
        dark: rgb(0.36, 0.82, 0.52),
    },
    AccentPalette {
        name: "珊瑚",
        light: rgb(0.82, 0.23, 0.32),
        dark: rgb(0.98, 0.48, 0.54),
    },
];

#[derive(Debug, Clone, Copy)]
pub struct AppTheme {
    pub dark: bool,
    pub bg: Color,
    pub surface: Color,
    pub surface_elevated: Color,
    pub surface_alt: Color,
    pub glass_top: Color,
    pub glass_bottom: Color,
    pub specular_border: Color,
    pub border: Color,
    pub border_strong: Color,
    pub hover_tint: Color,
    pub text: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub danger: Color,
    pub warning: Color,
    pub success: Color,
}

impl AppTheme {
    pub fn build_glass(dark: bool, accent_idx: usize, glass: bool, transparency: f32) -> Self {
        let pal = ACCENTS[accent_idx.min(ACCENTS.len() - 1)];
        let accent = if dark { pal.dark } else { pal.light };
        let tr = transparency.clamp(0.0, 0.90);
        // At tr = 0.70 (default), bg_a = 0.30, surface_a = 0.42, elevated_a = 0.51
        let bg_a = (1.0 - tr).clamp(0.06, 0.96);
        let surface_a = (0.94 - tr * 0.74).clamp(0.16, 0.96);
        let elevated_a = (0.96 - tr * 0.64).clamp(0.24, 0.98);
        let alt_a = (0.90 - tr * 0.72).clamp(0.14, 0.92);
        if dark {
            Self {
                dark: true,
                bg: if glass {
                    rgba(0.002, 0.003, 0.006, bg_a)
                } else {
                    rgb(0.002, 0.003, 0.006)
                },
                surface: if glass {
                    rgba(0.005, 0.007, 0.012, surface_a)
                } else {
                    rgb(0.005, 0.007, 0.012)
                },
                surface_elevated: if glass {
                    rgba(0.009, 0.012, 0.020, elevated_a)
                } else {
                    rgb(0.009, 0.012, 0.020)
                },
                surface_alt: if glass {
                    rgba(0.016, 0.021, 0.034, alt_a)
                } else {
                    rgb(0.016, 0.021, 0.034)
                },
                glass_top: rgba(
                    0.014,
                    0.018,
                    0.030,
                    if glass {
                        (elevated_a * 0.96).clamp(0.28, 0.94)
                    } else {
                        0.96
                    },
                ),
                glass_bottom: rgba(
                    0.006,
                    0.008,
                    0.014,
                    if glass {
                        (elevated_a * 0.90).clamp(0.22, 0.92)
                    } else {
                        0.94
                    },
                ),
                specular_border: rgba(1.0, 1.0, 1.0, if glass { 0.12 } else { 0.09 }),
                border: rgba(1.0, 1.0, 1.0, if glass { 0.09 } else { 0.07 }),
                border_strong: rgba(1.0, 1.0, 1.0, 0.20),
                hover_tint: rgba(1.0, 1.0, 1.0, 0.055),
                text: rgb(0.95, 0.96, 0.99),
                text_muted: rgb(0.62, 0.68, 0.78),
                accent,
                accent_soft: accent.alpha(if glass { 0.24 } else { 0.20 }),
                danger: rgb(0.98, 0.44, 0.46),
                warning: rgb(0.98, 0.68, 0.26),
                success: rgb(0.28, 0.84, 0.48),
            }
        } else {
            Self {
                dark: false,
                bg: if glass {
                    rgba(0.90, 0.93, 0.98, bg_a)
                } else {
                    rgb(0.945, 0.953, 0.970)
                },
                surface: if glass {
                    rgba(1.0, 1.0, 1.0, surface_a)
                } else {
                    rgb(1.0, 1.0, 1.0)
                },
                surface_elevated: if glass {
                    rgba(1.0, 1.0, 1.0, elevated_a)
                } else {
                    rgb(1.0, 1.0, 1.0)
                },
                surface_alt: if glass {
                    rgba(0.86, 0.90, 0.97, alt_a)
                } else {
                    rgb(0.918, 0.931, 0.956)
                },
                glass_top: rgba(1.0, 1.0, 1.0, if glass { (0.96 - tr * 0.34).clamp(0.45, 0.96) } else { 0.98 }),
                glass_bottom: rgba(0.94, 0.96, 1.0, if glass { elevated_a * 0.85 } else { 0.94 }),
                specular_border: rgba(1.0, 1.0, 1.0, if glass { 0.78 } else { 0.65 }),
                border: rgba(0.06, 0.09, 0.18, if glass { 0.09 } else { 0.11 }),
                border_strong: rgba(0.06, 0.09, 0.18, 0.18),
                hover_tint: rgba(0.04, 0.08, 0.18, 0.05),
                text: rgb(0.06, 0.08, 0.12),
                text_muted: rgb(0.28, 0.33, 0.43),
                accent,
                accent_soft: accent.alpha(if glass { 0.16 } else { 0.12 }),
                danger: rgb(0.84, 0.18, 0.20),
                warning: rgb(0.84, 0.50, 0.05),
                success: rgb(0.10, 0.58, 0.32),
            }
        }
    }
}
