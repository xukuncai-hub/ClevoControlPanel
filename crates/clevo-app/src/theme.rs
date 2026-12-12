use rune::Color;
use rune::tok::{Family, TextStyle};

const fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color { r, g, b, a: 1.0 }
}

const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color { r, g, b, a }
}

const UI_FONT: Family = Family::Named("Microsoft YaHei UI, Segoe UI");

pub const FONT_TEMP_XL: TextStyle = TextStyle::new(34.0, 700.0)
    .family(UI_FONT)
    .features("tnum");
#[allow(dead_code)]
pub const FONT_GAUGE_VAL: TextStyle = TextStyle::new(24.0, 700.0)
    .family(UI_FONT)
    .features("tnum");
#[allow(dead_code)]
pub const FONT_GAUGE_SM: TextStyle = TextStyle::new(16.0, 700.0)
    .family(UI_FONT)
    .features("tnum");
pub const FONT_MODE_TITLE: TextStyle = TextStyle::new(15.0, 600.0).family(UI_FONT);
pub const FONT_CARD_TITLE: TextStyle = TextStyle::new(14.0, 600.0).family(UI_FONT);
pub const FONT_BODY: TextStyle = TextStyle::new(13.0, 400.0).family(UI_FONT);
pub const FONT_CAPTION: TextStyle = TextStyle::new(12.0, 400.0).family(UI_FONT);
pub const FONT_MICRO: TextStyle = TextStyle::new(11.0, 600.0)
    .family(UI_FONT)
    .features("tnum");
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
    // All Rune Color values are LINEAR RGB (IEC 61966-2-1 decoded from sRGB hex).
    AccentPalette {
        name: "钴蓝",
        // sRGB #0066E6 (5.19:1 on white) / #4DA3FF (6.35:1 on obsidian)
        light: rgb(0.0000, 0.1329, 0.7913),
        dark: rgb(0.0742, 0.3663, 1.0000),
    },
    AccentPalette {
        name: "青碧",
        // sRGB #04827B (4.68:1 on white) / #2ED6C8 (9.18:1 on obsidian)
        light: rgb(0.0012, 0.2232, 0.1981),
        dark: rgb(0.0273, 0.6724, 0.5776),
    },
    AccentPalette {
        name: "靛紫",
        // sRGB #5B42D6 (6.57:1 on white) / #9A85FF (5.69:1 on obsidian)
        light: rgb(0.1046, 0.0545, 0.6724),
        dark: rgb(0.3231, 0.2346, 1.0000),
    },
    AccentPalette {
        name: "琥珀",
        // sRGB #B05A00 (4.87:1 on white) / #F5A524 (8.17:1 on obsidian)
        light: rgb(0.4342, 0.1022, 0.0000),
        dark: rgb(0.9131, 0.3763, 0.0176),
    },
    AccentPalette {
        name: "森绿",
        // sRGB #148547 (4.69:1 on white) / #34D374 (8.50:1 on obsidian)
        light: rgb(0.0070, 0.2346, 0.0630),
        dark: rgb(0.0343, 0.6514, 0.1746),
    },
    AccentPalette {
        name: "珊瑚",
        // sRGB #D63352 (4.71:1 on white) / #FF647C (5.85:1 on obsidian)
        light: rgb(0.6724, 0.0331, 0.0844),
        dark: rgb(1.0000, 0.1274, 0.2016),
    },
];

#[derive(Debug, Clone, Copy)]
pub struct AppTheme {
    pub dark: bool,
    #[allow(dead_code)]
    pub bg: Color,
    #[allow(dead_code)]
    pub bg_bottom: Color,
    #[allow(dead_code)]
    pub surface: Color,
    #[allow(dead_code)]
    pub surface_elevated: Color,
    pub surface_alt: Color,
    pub glass_top: Color,
    pub glass_bottom: Color,
    #[allow(dead_code)]
    pub specular_border: Color,
    pub rim_top: Color,
    pub rim_bottom: Color,
    pub border: Color,
    #[allow(dead_code)]
    pub border_strong: Color,
    pub hover_tint: Color,
    pub text: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub danger: Color,
    pub warning: Color,
    pub success: Color,
    // Mode-specific semantic accents (Quiet / Eco / Balanced / Performance)
    #[allow(dead_code)]
    pub mode_quiet: Color,
    #[allow(dead_code)]
    pub mode_eco: Color,
    #[allow(dead_code)]
    pub mode_balance: Color,
    #[allow(dead_code)]
    pub mode_perf: Color,
    // Hardware instrument & machined turbine tokens (100% opaque / crisp linear RGB)
    #[allow(dead_code)]
    pub gauge_track: Color,
    #[allow(dead_code)]
    pub gauge_inner_bg: Color,
    #[allow(dead_code)]
    pub blade_fill: Color,
    #[allow(dead_code)]
    pub blade_edge: Color,
    #[allow(dead_code)]
    pub hub_fill: Color,
    #[allow(dead_code)]
    pub fan_shroud: Color,
}

impl AppTheme {
    pub fn build_glass(dark: bool, accent_idx: usize, _glass: bool, _transparency: f32) -> Self {
        let pal = ACCENTS[accent_idx.min(ACCENTS.len() - 1)];
        let accent = if dark { pal.dark } else { pal.light };
        if dark {
            Self {
                dark: true,
                // Calm obsidian hierarchy (100% opaque solid surfaces, soft restful borders):
                // bg #0D1017 -> #090C11 | surface #12161F | cards #1A202D -> #151A25 | pill tracks #222938
                bg: rgb(0.0040, 0.0052, 0.0086),
                bg_bottom: rgb(0.0027, 0.0037, 0.0056),
                surface: rgb(0.0060, 0.0080, 0.0137),
                surface_elevated: rgb(0.0116, 0.0160, 0.0296),
                surface_alt: rgb(0.0160, 0.0222, 0.0395),
                glass_top: rgb(0.0103, 0.0144, 0.0262),
                glass_bottom: rgb(0.0075, 0.0103, 0.0185),
                specular_border: rgba(0.88, 0.94, 1.0, 0.062),
                rim_top: rgba(0.88, 0.94, 1.0, 0.078),
                rim_bottom: rgba(0.80, 0.88, 1.0, 0.016),
                border: rgba(0.85, 0.92, 1.0, 0.042),
                border_strong: rgba(0.88, 0.94, 1.0, 0.115),
                hover_tint: rgba(0.90, 0.95, 1.0, 0.032),
                // sRGB #F3F6FB primary ink / #94A0B6 secondary ink (6.3:1 on obsidian cards)
                text: rgb(0.8963, 0.9216, 0.9647),
                text_muted: rgb(0.2961, 0.3515, 0.4678),
                accent,
                accent_soft: accent.alpha(0.18),
                // sRGB #FF5C6C danger / #FB923C warning / #34D374 success
                danger: rgb(1.0000, 0.1070, 0.1500),
                warning: rgb(0.9647, 0.2874, 0.0452),
                success: rgb(0.0343, 0.6514, 0.1746),
                // Mode semantics: #38CCF0 cyan / #34D87B emerald / #56A6FF cobalt / #FF7438 coral
                mode_quiet: rgb(0.0395, 0.6038, 0.8714),
                mode_eco: rgb(0.0343, 0.6867, 0.1981),
                mode_balance: rgb(0.0931, 0.3813, 1.0000),
                mode_perf: rgb(1.0000, 0.1746, 0.0395),
                // Gauges & machined titanium turbine blades (#101520 cavity / #8898B3 blade / #BAC7DD edge / #E4EBF6 hub)
                gauge_track: rgba(0.85, 0.92, 1.0, 0.085),
                gauge_inner_bg: rgb(0.0052, 0.0075, 0.0144),
                blade_fill: rgb(0.2462, 0.3140, 0.4508),
                blade_edge: rgb(0.4910, 0.5711, 0.7231),
                hub_fill: rgb(0.7758, 0.8308, 0.9216),
                fan_shroud: rgba(0.88, 0.94, 1.0, 0.12),
            }
        } else {
            Self {
                dark: false,
                // Calm porcelain alabaster hierarchy (100% opaque solid surfaces, soft restful borders):
                // bg #F1F4F9 -> #E8EDF5 | surface #F6F8FC | cards #FFFFFF -> #FCFDFE | pill tracks #E6EBF3
                bg: rgb(0.8796, 0.9047, 0.9473),
                bg_bottom: rgb(0.8070, 0.8469, 0.9131),
                surface: rgb(0.9216, 0.9387, 0.9734),
                surface_elevated: rgb(1.0000, 1.0000, 1.0000),
                surface_alt: rgb(0.7913, 0.8308, 0.8963),
                glass_top: rgb(1.0000, 1.0000, 1.0000),
                glass_bottom: rgb(0.9734, 0.9823, 0.9965),
                specular_border: rgba(0.02, 0.04, 0.10, 0.12),
                // Gentle top-lit hairlines for airy, restful card separation without visual noise
                rim_top: rgba(0.02, 0.04, 0.10, 0.075),
                rim_bottom: rgba(0.015, 0.03, 0.08, 0.145),
                border: rgba(0.018, 0.035, 0.085, 0.125),
                border_strong: rgba(0.015, 0.03, 0.08, 0.24),
                hover_tint: rgba(0.015, 0.035, 0.09, 0.065),
                // sRGB #141822 obsidian ink (17.7:1 on white) / #5B6577 slate ink (5.9:1 on white)
                text: rgb(0.0070, 0.0091, 0.0160),
                text_muted: rgb(0.1046, 0.1301, 0.1845),
                accent,
                accent_soft: accent.alpha(0.15),
                // sRGB #DC2626 danger / #D95204 warning / #129A52 success
                danger: rgb(0.7157, 0.0194, 0.0194),
                warning: rgb(0.6939, 0.0844, 0.0012),
                success: rgb(0.0060, 0.3231, 0.0844),
                // Mode semantics: #027E9F cyan / #12854B emerald / #0B63E5 cobalt / #D0420A coral
                mode_quiet: rgb(0.0006, 0.2086, 0.3467),
                mode_eco: rgb(0.0060, 0.2346, 0.0704),
                mode_balance: rgb(0.0033, 0.1248, 0.7835),
                mode_perf: rgb(0.6308, 0.0545, 0.0030),
                // Gauges & anodized slate turbine blades (#F2F5FA well / #4F5E78 blade / #7384A1 edge / #232B3B hub)
                gauge_track: rgba(0.02, 0.04, 0.10, 0.10),
                gauge_inner_bg: rgb(0.8879, 0.9131, 0.9560),
                blade_fill: rgb(0.0782, 0.1119, 0.1878),
                blade_edge: rgb(0.1714, 0.2307, 0.3564),
                hub_fill: rgb(0.0168, 0.0242, 0.0437),
                fan_shroud: rgba(0.02, 0.04, 0.10, 0.14),
            }
        }
    }
}
