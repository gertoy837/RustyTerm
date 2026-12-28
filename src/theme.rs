use crate::config::AppSettings;
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow,
    Stroke, TextStyle, Vec2, Visuals,
};
use std::sync::{Arc, OnceLock, RwLock};

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_light: bool,
    pub bg_sidebar: Color32,
    pub bg_surface: Color32,
    pub bg_terminal: Color32,
    pub bg_window: Color32,
    pub bg_card: Color32,
    pub bg_card_hover: Color32,
    pub bg_card_selected: Color32,
    pub bg_row_alt: Color32,
    pub border_subtle: Color32,
    pub border_hover: Color32,

    pub bg_modal: Color32,
    pub border_modal: Color32,
    pub bg_input: Color32,
    pub bg_segment_track: Color32,
    pub bg_segment_active: Color32,
    pub bg_btn_subtle: Color32,
    pub text_btn_subtle: Color32,
    pub text_placeholder: Color32,

    pub accent_primary: Color32,
    pub accent_blue: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,

    pub text_primary: Color32,
    pub text_on_accent: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,

    pub term_fg: Color32,
    pub cursor_bg: Color32,
    pub cursor_fg: Color32,
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePresetInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
}

pub const THEME_PRESETS: &[ThemePresetInfo] = &[
    ThemePresetInfo {
        id: "soft_dark",
        label: "Soft Dark",
        description: "Dimmed slate, anti eye-strain",
    },
    ThemePresetInfo {
        id: "midnight",
        label: "Midnight",
        description: "Deep OLED black contrast",
    },
    ThemePresetInfo {
        id: "nord",
        label: "Nord",
        description: "Cool arctic blue-grey",
    },
    ThemePresetInfo {
        id: "dracula",
        label: "Dracula",
        description: "Classic dark purple",
    },
    ThemePresetInfo {
        id: "one_dark",
        label: "One Dark",
        description: "Balanced VS Code dark",
    },
    ThemePresetInfo {
        id: "paper_light",
        label: "Paper Light",
        description: "Clean soft light, zero glare",
    },
    ThemePresetInfo {
        id: "warm_light",
        label: "Warm Light",
        description: "Solarized warm cream tone",
    },
];

pub const ACCENT_SWATCHES: &[(&str, &str)] = &[
    ("Indigo", "#6366F1"),
    ("Blue", "#3B82F6"),
    ("Emerald", "#10B981"),
    ("Violet", "#A855F7"),
    ("Amber", "#F59E0B"),
    ("Rose", "#F43F5E"),
];

pub fn parse_hex_color(hex: &str) -> Option<Color32> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

pub fn contrast_text_for(bg: Color32) -> Color32 {
    let luma = 0.2126 * (bg.r() as f32) + 0.7152 * (bg.g() as f32) + 0.0722 * (bg.b() as f32);
    if luma > 160.0 {
        Color32::from_rgb(15, 23, 42) // #0F172A dark ink
    } else {
        Color32::WHITE
    }
}

fn lighten_color(c: Color32, amount: f32) -> Color32 {
    let blend = |ch: u8| -> u8 {
        ((ch as f32) + (255.0 - ch as f32) * amount).clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(blend(c.r()), blend(c.g()), blend(c.b()))
}

pub fn palette_for_preset(preset_id: &str, accent_hex: Option<&str>) -> ThemePalette {
    let mut p = match preset_id {
        "paper_light" => ThemePalette {
            is_light: true,
            bg_sidebar: Color32::from_rgb(241, 245, 249),    // #F1F5F9
            bg_surface: Color32::from_rgb(241, 245, 249),    // #F1F5F9
            bg_terminal: Color32::from_rgb(248, 250, 252),   // #F8FAFC
            bg_window: Color32::from_rgb(248, 250, 252),     // #F8FAFC
            bg_card: Color32::from_rgb(255, 255, 255),       // #FFFFFF
            bg_card_hover: Color32::from_rgb(241, 245, 249), // #F1F5F9
            bg_card_selected: Color32::from_rgb(224, 231, 255), // #E0E7FF
            bg_row_alt: Color32::from_rgb(241, 245, 249),    // #F1F5F9
            border_subtle: Color32::from_rgb(203, 213, 225), // #CBD5E1
            border_hover: Color32::from_rgb(148, 163, 184),  // #94A3B8
            bg_modal: Color32::from_rgb(255, 255, 255),      // #FFFFFF
            border_modal: Color32::from_rgb(203, 213, 225),  // #CBD5E1
            bg_input: Color32::from_rgb(248, 250, 252),      // #F8FAFC
            bg_segment_track: Color32::from_rgb(226, 232, 240), // #E2E8F0
            bg_segment_active: Color32::from_rgb(255, 255, 255), // #FFFFFF
            bg_btn_subtle: Color32::from_rgb(226, 232, 240), // #E2E8F0
            text_btn_subtle: Color32::from_rgb(15, 23, 42),  // #0F172A
            text_placeholder: Color32::from_rgb(148, 163, 184), // #94A3B8
            accent_primary: Color32::from_rgb(79, 70, 229),  // #4F46E5
            accent_blue: Color32::from_rgb(37, 99, 235),     // #2563EB
            accent_soft: Color32::from_rgb(67, 56, 202),     // #4338CA
            success: Color32::from_rgb(22, 163, 74),         // #16A34A
            warning: Color32::from_rgb(217, 119, 6),         // #D97706
            danger: Color32::from_rgb(220, 38, 38),          // #DC2626
            text_primary: Color32::from_rgb(15, 23, 42),     // #0F172A
            text_on_accent: Color32::from_rgb(255, 255, 255), // #FFFFFF
            text_secondary: Color32::from_rgb(71, 85, 105),  // #475569
            text_muted: Color32::from_rgb(100, 116, 139),    // #64748B
            term_fg: Color32::from_rgb(15, 23, 42),          // #0F172A
            cursor_bg: Color32::from_rgb(79, 70, 229),       // #4F46E5
            cursor_fg: Color32::from_rgb(248, 250, 252),     // #F8FAFC
        },
        "warm_light" => ThemePalette {
            is_light: true,
            bg_sidebar: Color32::from_rgb(245, 238, 219),    // #F5EEDB
            bg_surface: Color32::from_rgb(245, 238, 219),    // #F5EEDB
            bg_terminal: Color32::from_rgb(253, 246, 227),   // #FDF6E3
            bg_window: Color32::from_rgb(253, 246, 227),     // #FDF6E3
            bg_card: Color32::from_rgb(255, 251, 240),       // #FFFBF0
            bg_card_hover: Color32::from_rgb(244, 236, 214), // #F4ECD6
            bg_card_selected: Color32::from_rgb(219, 234, 254), // #DBEAFE
            bg_row_alt: Color32::from_rgb(245, 238, 219),    // #F5EEDB
            border_subtle: Color32::from_rgb(226, 217, 194), // #E2D9C2
            border_hover: Color32::from_rgb(189, 178, 150),  // #BDB296
            bg_modal: Color32::from_rgb(255, 251, 240),      // #FFFBF0
            border_modal: Color32::from_rgb(226, 217, 194),  // #E2D9C2
            bg_input: Color32::from_rgb(253, 246, 227),      // #FDF6E3
            bg_segment_track: Color32::from_rgb(238, 229, 206), // #EEE5CE
            bg_segment_active: Color32::from_rgb(255, 251, 240), // #FFFBF0
            bg_btn_subtle: Color32::from_rgb(238, 229, 206), // #EEE5CE
            text_btn_subtle: Color32::from_rgb(30, 41, 59),  // #1E293B
            text_placeholder: Color32::from_rgb(131, 148, 150), // #839496
            accent_primary: Color32::from_rgb(37, 99, 235),  // #2563EB
            accent_blue: Color32::from_rgb(37, 99, 235),     // #2563EB
            accent_soft: Color32::from_rgb(29, 78, 216),     // #1D4ED8
            success: Color32::from_rgb(21, 128, 61),         // #15803D
            warning: Color32::from_rgb(180, 83, 9),          // #B45309
            danger: Color32::from_rgb(220, 38, 38),          // #DC2626
            text_primary: Color32::from_rgb(30, 41, 59),     // #1E293B
            text_on_accent: Color32::from_rgb(255, 255, 255), // #FFFFFF
            text_secondary: Color32::from_rgb(88, 110, 117), // #586E75
            text_muted: Color32::from_rgb(101, 123, 131),    // #657B83
            term_fg: Color32::from_rgb(30, 41, 59),          // #1E293B
            cursor_bg: Color32::from_rgb(37, 99, 235),       // #2563EB
            cursor_fg: Color32::from_rgb(253, 246, 227),     // #FDF6E3
        },
        "midnight" => ThemePalette {
            is_light: false,
            bg_sidebar: Color32::from_rgb(7, 8, 11),
            bg_surface: Color32::from_rgb(7, 8, 11),
            bg_terminal: Color32::from_rgb(0, 0, 0),
            bg_window: Color32::from_rgb(12, 13, 18),
            bg_card: Color32::from_rgb(20, 22, 31),
            bg_card_hover: Color32::from_rgb(28, 31, 43),
            bg_card_selected: Color32::from_rgb(27, 35, 56),
            bg_row_alt: Color32::from_rgb(15, 17, 24),
            border_subtle: Color32::from_rgb(31, 36, 51),
            border_hover: Color32::from_rgb(51, 59, 82),
            bg_modal: Color32::from_rgb(12, 13, 18),
            border_modal: Color32::from_rgb(31, 36, 51),
            bg_input: Color32::from_rgb(20, 22, 31),
            bg_segment_track: Color32::from_rgb(6, 7, 10),
            bg_segment_active: Color32::from_rgb(31, 37, 54),
            bg_btn_subtle: Color32::from_rgb(24, 27, 38),
            text_btn_subtle: Color32::from_rgb(226, 232, 240),
            text_placeholder: Color32::from_rgb(100, 116, 139),
            accent_primary: Color32::from_rgb(99, 102, 241),
            accent_blue: Color32::from_rgb(59, 130, 246),
            accent_soft: Color32::from_rgb(129, 140, 248),
            success: Color32::from_rgb(34, 197, 94),
            warning: Color32::from_rgb(245, 158, 11),
            danger: Color32::from_rgb(239, 68, 68),
            text_primary: Color32::from_rgb(226, 232, 240),
            text_on_accent: Color32::from_rgb(248, 250, 252),
            text_secondary: Color32::from_rgb(148, 163, 184),
            text_muted: Color32::from_rgb(100, 116, 139),
            term_fg: Color32::from_rgb(226, 232, 240),
            cursor_bg: Color32::from_rgb(99, 102, 241),
            cursor_fg: Color32::from_rgb(0, 0, 0),
        },
        "nord" => ThemePalette {
            is_light: false,
            bg_sidebar: Color32::from_rgb(36, 41, 51),
            bg_surface: Color32::from_rgb(36, 41, 51),
            bg_terminal: Color32::from_rgb(46, 52, 64),
            bg_window: Color32::from_rgb(43, 48, 60),
            bg_card: Color32::from_rgb(59, 66, 82),
            bg_card_hover: Color32::from_rgb(67, 76, 94),
            bg_card_selected: Color32::from_rgb(62, 77, 99),
            bg_row_alt: Color32::from_rgb(49, 55, 68),
            border_subtle: Color32::from_rgb(76, 86, 106),
            border_hover: Color32::from_rgb(94, 107, 130),
            bg_modal: Color32::from_rgb(43, 48, 60),
            border_modal: Color32::from_rgb(76, 86, 106),
            bg_input: Color32::from_rgb(59, 66, 82),
            bg_segment_track: Color32::from_rgb(31, 36, 45),
            bg_segment_active: Color32::from_rgb(76, 86, 106),
            bg_btn_subtle: Color32::from_rgb(59, 66, 82),
            text_btn_subtle: Color32::from_rgb(236, 239, 244),
            text_placeholder: Color32::from_rgb(136, 150, 174),
            accent_primary: Color32::from_rgb(136, 192, 208),
            accent_blue: Color32::from_rgb(129, 161, 193),
            accent_soft: Color32::from_rgb(163, 208, 222),
            success: Color32::from_rgb(163, 190, 140),
            warning: Color32::from_rgb(235, 203, 139),
            danger: Color32::from_rgb(191, 97, 106),
            text_primary: Color32::from_rgb(236, 239, 244),
            text_on_accent: Color32::from_rgb(245, 248, 252),
            text_secondary: Color32::from_rgb(216, 222, 233),
            text_muted: Color32::from_rgb(136, 150, 174),
            term_fg: Color32::from_rgb(236, 239, 244),
            cursor_bg: Color32::from_rgb(136, 192, 208),
            cursor_fg: Color32::from_rgb(46, 52, 64),
        },
        "dracula" => ThemePalette {
            is_light: false,
            bg_sidebar: Color32::from_rgb(33, 34, 44),
            bg_surface: Color32::from_rgb(33, 34, 44),
            bg_terminal: Color32::from_rgb(40, 42, 54),
            bg_window: Color32::from_rgb(37, 39, 51),
            bg_card: Color32::from_rgb(52, 55, 70),
            bg_card_hover: Color32::from_rgb(62, 66, 84),
            bg_card_selected: Color32::from_rgb(68, 71, 90),
            bg_row_alt: Color32::from_rgb(44, 46, 59),
            border_subtle: Color32::from_rgb(68, 71, 90),
            border_hover: Color32::from_rgb(98, 114, 164),
            bg_modal: Color32::from_rgb(37, 39, 51),
            border_modal: Color32::from_rgb(68, 71, 90),
            bg_input: Color32::from_rgb(52, 55, 70),
            bg_segment_track: Color32::from_rgb(28, 29, 38),
            bg_segment_active: Color32::from_rgb(68, 71, 90),
            bg_btn_subtle: Color32::from_rgb(52, 55, 70),
            text_btn_subtle: Color32::from_rgb(248, 248, 242),
            text_placeholder: Color32::from_rgb(112, 126, 173),
            accent_primary: Color32::from_rgb(189, 147, 249),
            accent_blue: Color32::from_rgb(139, 233, 253),
            accent_soft: Color32::from_rgb(209, 177, 255),
            success: Color32::from_rgb(80, 250, 123),
            warning: Color32::from_rgb(241, 250, 140),
            danger: Color32::from_rgb(255, 85, 85),
            text_primary: Color32::from_rgb(248, 248, 242),
            text_on_accent: Color32::from_rgb(255, 255, 255),
            text_secondary: Color32::from_rgb(182, 189, 220),
            text_muted: Color32::from_rgb(112, 126, 173),
            term_fg: Color32::from_rgb(248, 248, 242),
            cursor_bg: Color32::from_rgb(189, 147, 249),
            cursor_fg: Color32::from_rgb(40, 42, 54),
        },
        "one_dark" => ThemePalette {
            is_light: false,
            bg_sidebar: Color32::from_rgb(33, 37, 43),
            bg_surface: Color32::from_rgb(33, 37, 43),
            bg_terminal: Color32::from_rgb(40, 44, 52),
            bg_window: Color32::from_rgb(38, 42, 50),
            bg_card: Color32::from_rgb(47, 52, 63),
            bg_card_hover: Color32::from_rgb(56, 62, 74),
            bg_card_selected: Color32::from_rgb(50, 61, 79),
            bg_row_alt: Color32::from_rgb(43, 48, 58),
            border_subtle: Color32::from_rgb(59, 64, 72),
            border_hover: Color32::from_rgb(82, 88, 102),
            bg_modal: Color32::from_rgb(38, 42, 50),
            border_modal: Color32::from_rgb(59, 64, 72),
            bg_input: Color32::from_rgb(47, 52, 63),
            bg_segment_track: Color32::from_rgb(28, 31, 36),
            bg_segment_active: Color32::from_rgb(56, 63, 77),
            bg_btn_subtle: Color32::from_rgb(47, 52, 63),
            text_btn_subtle: Color32::from_rgb(209, 215, 224),
            text_placeholder: Color32::from_rgb(92, 99, 112),
            accent_primary: Color32::from_rgb(97, 175, 239),
            accent_blue: Color32::from_rgb(97, 175, 239),
            accent_soft: Color32::from_rgb(138, 198, 245),
            success: Color32::from_rgb(152, 195, 121),
            warning: Color32::from_rgb(229, 192, 123),
            danger: Color32::from_rgb(224, 108, 117),
            text_primary: Color32::from_rgb(203, 209, 219),
            text_on_accent: Color32::from_rgb(245, 248, 252),
            text_secondary: Color32::from_rgb(138, 146, 160),
            text_muted: Color32::from_rgb(92, 99, 112),
            term_fg: Color32::from_rgb(203, 209, 219),
            cursor_bg: Color32::from_rgb(97, 175, 239),
            cursor_fg: Color32::from_rgb(40, 44, 52),
        },
        _ => ThemePalette {
            // Soft Dark Dimmed (default)
            is_light: false,
            bg_sidebar: Color32::from_rgb(23, 26, 35),
            bg_surface: Color32::from_rgb(23, 26, 35),
            bg_terminal: Color32::from_rgb(27, 30, 40),
            bg_window: Color32::from_rgb(30, 34, 45),
            bg_card: Color32::from_rgb(37, 42, 56),
            bg_card_hover: Color32::from_rgb(44, 50, 67),
            bg_card_selected: Color32::from_rgb(43, 52, 77),
            bg_row_alt: Color32::from_rgb(32, 36, 49),
            border_subtle: Color32::from_rgb(47, 54, 72),
            border_hover: Color32::from_rgb(70, 80, 107),
            bg_modal: Color32::from_rgb(30, 34, 45),
            border_modal: Color32::from_rgb(47, 54, 72),
            bg_input: Color32::from_rgb(37, 42, 56),
            bg_segment_track: Color32::from_rgb(21, 24, 33),
            bg_segment_active: Color32::from_rgb(47, 55, 77),
            bg_btn_subtle: Color32::from_rgb(41, 47, 63),
            text_btn_subtle: Color32::from_rgb(201, 209, 217),
            text_placeholder: Color32::from_rgb(99, 110, 123),
            accent_primary: Color32::from_rgb(107, 122, 255),
            accent_blue: Color32::from_rgb(88, 166, 255),
            accent_soft: Color32::from_rgb(143, 160, 255),
            success: Color32::from_rgb(63, 185, 80),
            warning: Color32::from_rgb(210, 153, 34),
            danger: Color32::from_rgb(248, 81, 73),
            text_primary: Color32::from_rgb(201, 209, 217),
            text_on_accent: Color32::from_rgb(240, 244, 248),
            text_secondary: Color32::from_rgb(139, 148, 158),
            text_muted: Color32::from_rgb(99, 110, 123),
            term_fg: Color32::from_rgb(201, 209, 217),
            cursor_bg: Color32::from_rgb(124, 140, 255),
            cursor_fg: Color32::from_rgb(27, 30, 40),
        },
    };

    if let Some(hex) = accent_hex {
        if let Some(custom) = parse_hex_color(hex) {
            p.accent_primary = custom;
            p.accent_soft = if p.is_light {
                custom
            } else {
                lighten_color(custom, 0.28)
            };
            p.cursor_bg = custom;
        }
    }
    p.text_on_accent = contrast_text_for(p.accent_primary);

    p
}

static ACTIVE_PALETTE: OnceLock<RwLock<ThemePalette>> = OnceLock::new();

fn palette_lock() -> &'static RwLock<ThemePalette> {
    ACTIVE_PALETTE.get_or_init(|| RwLock::new(palette_for_preset("soft_dark", None)))
}

#[inline]
pub fn current() -> ThemePalette {
    *palette_lock()
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn apply_settings_theme(ctx: &egui::Context, settings: &AppSettings) {
    let p = palette_for_preset(&settings.theme_preset, settings.accent_hex.as_deref());
    if let Ok(mut guard) = palette_lock().write() {
        *guard = p;
    }
    apply_theme(ctx);
}

// Live theme token accessors
#[inline]
pub fn is_light() -> bool { current().is_light }
#[inline]
pub fn bg_sidebar() -> Color32 { current().bg_sidebar }
#[inline]
pub fn bg_surface() -> Color32 { current().bg_surface }
#[inline]
pub fn bg_terminal() -> Color32 { current().bg_terminal }
#[inline]
pub fn bg_window() -> Color32 { current().bg_window }
#[inline]
pub fn bg_card() -> Color32 { current().bg_card }
#[inline]
pub fn bg_card_hover() -> Color32 { current().bg_card_hover }
#[inline]
pub fn bg_card_selected() -> Color32 { current().bg_card_selected }
#[inline]
pub fn border_subtle() -> Color32 { current().border_subtle }
#[inline]
pub fn bg_modal() -> Color32 { current().bg_modal }
#[inline]
pub fn border_modal() -> Color32 { current().border_modal }
#[inline]
pub fn bg_input() -> Color32 { current().bg_input }
#[inline]
pub fn bg_segment_track() -> Color32 { current().bg_segment_track }
#[inline]
pub fn bg_segment_active() -> Color32 { current().bg_segment_active }
#[inline]
pub fn bg_btn_subtle() -> Color32 { current().bg_btn_subtle }
#[inline]
pub fn text_btn_subtle() -> Color32 { current().text_btn_subtle }
#[inline]
pub fn text_placeholder() -> Color32 { current().text_placeholder }
#[inline]
pub fn accent_primary() -> Color32 { current().accent_primary }
#[inline]
pub fn accent_blue() -> Color32 { current().accent_blue }
#[inline]
pub fn accent_soft() -> Color32 { current().accent_soft }
#[inline]
pub fn success() -> Color32 { current().success }
#[inline]
pub fn warning() -> Color32 { current().warning }
#[inline]
pub fn danger() -> Color32 { current().danger }
#[inline]
pub fn text_primary() -> Color32 { current().text_primary }
#[inline]
pub fn text_on_accent() -> Color32 { current().text_on_accent }
#[inline]
pub fn text_secondary() -> Color32 { current().text_secondary }
#[inline]
pub fn text_muted() -> Color32 { current().text_muted }

/// Loads crisp native system fonts (Windows Segoe UI / Cascadia Mono, with Linux & macOS fallbacks)
/// plus Phosphor vector icons, with automatic fallback to egui's built-in fonts.
pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let ui_candidates = [
        // Windows
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\segoeuib.ttf",
        // macOS
        "/System/Library/Fonts/SFNS.ttf",
        "/System/Library/Fonts/Helvetica.ttc",
        // Linux
        "/usr/share/fonts/truetype/inter/Inter-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
    ];
    for path in ui_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("system_ui".to_owned(), Arc::new(FontData::from_owned(bytes)));
            if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
                family.insert(0, "system_ui".to_owned());
            }
            break;
        }
    }

    let mono_candidates = [
        // Windows
        r"C:\Windows\Fonts\CascadiaMono.ttf",
        r"C:\Windows\Fonts\CascadiaCode.ttf",
        r"C:\Windows\Fonts\consola.ttf",
        // macOS
        "/System/Library/Fonts/SFNSMono.ttf",
        "/System/Library/Fonts/Menlo.ttc",
        // Linux
        "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
    ];
    for path in mono_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "system_mono".to_owned(),
                Arc::new(FontData::from_owned(bytes)),
            );
            if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
                family.insert(0, "system_mono".to_owned());
            }
            break;
        }
    }

    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);

    ctx.set_fonts(fonts);
}

pub fn apply_theme(ctx: &egui::Context) {
    let p = current();
    let mut visuals = if p.is_light {
        Visuals::light()
    } else {
        Visuals::dark()
    };

    visuals.window_fill = p.bg_modal;
    visuals.panel_fill = p.bg_window;
    visuals.faint_bg_color = p.bg_row_alt;
    visuals.extreme_bg_color = p.bg_input;
    visuals.override_text_color = Some(p.text_primary);

    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.window_stroke = Stroke::new(1.0_f32, p.border_subtle);
    let shadow_alpha = if p.is_light { 34 } else { 110 };
    let popup_alpha = if p.is_light { 28 } else { 100 };
    visuals.window_shadow = Shadow {
        offset: [0, 10],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(shadow_alpha),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 6],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(popup_alpha),
    };

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(
        p.accent_primary.r(),
        p.accent_primary.g(),
        p.accent_primary.b(),
        if p.is_light { 46 } else { 72 },
    );
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent_primary);

    visuals.widgets.noninteractive.bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_secondary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = p.bg_card;
    visuals.widgets.inactive.weak_bg_fill = p.bg_card;
    visuals.widgets.inactive.bg_stroke = if p.is_light {
        Stroke::new(1.0_f32, p.border_subtle)
    } else {
        Stroke::NONE
    };
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    let hover_fg = if p.is_light {
        p.text_primary
    } else {
        p.text_on_accent
    };
    visuals.widgets.hovered.bg_fill = p.bg_card_hover;
    visuals.widgets.hovered.weak_bg_fill = p.bg_card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_hover);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, hover_fg);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = p.bg_card_selected;
    visuals.widgets.active.weak_bg_fill = p.bg_card_selected;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent_primary);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, hover_fg);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.widgets.open.bg_fill = p.bg_card_selected;
    visuals.widgets.open.weak_bg_fill = p.bg_card_selected;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(6);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.text_styles.insert(TextStyle::Body, FontId::proportional(14.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(13.5));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(21.0));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(15.0));

    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    style.spacing.interact_size.y = 32.0;
    style.spacing.window_margin = Margin::same(16);
    style.spacing.menu_margin = Margin::same(6);
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.bar_inner_margin = 3.0;
    ctx.set_style(style);
}

#[inline]
pub fn vt_color_to_egui_with_palette(
    p: &ThemePalette,
    color: vt100::Color,
    is_fg: bool,
    bold: bool,
) -> Color32 {
    match color {
        vt100::Color::Default => {
            if is_fg {
                p.term_fg
            } else {
                p.bg_terminal
            }
        }
        vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
        vt100::Color::Idx(idx) => {
            let effective = if is_fg && bold && idx < 8 {
                idx + 8
            } else {
                idx
            };
            ansi_256_color(effective, p.is_light)
        }
    }
}

/// Soft pastel / One Dark Soft 16-color ANSI palette for dark mode,
/// and high-contrast readable ink palette for light mode, plus full 256-color support.
fn ansi_256_color(idx: u8, is_light: bool) -> Color32 {
    const ANSI16_DARK: [(u8, u8, u8); 16] = [
        (45, 51, 67),    // 0 Black (Dimmed Slate)
        (224, 108, 117), // 1 Red (One Dark Soft Rose)
        (143, 190, 122), // 2 Green (Soft Sage)
        (216, 180, 118), // 3 Yellow (Warm Sand)
        (110, 168, 229), // 4 Blue (Soft Sky Blue)
        (189, 147, 216), // 5 Magenta (Soft Lavender)
        (110, 189, 194), // 6 Cyan (Muted Teal)
        (195, 203, 214), // 7 White (Soft Off-White)
        (95, 105, 125),  // 8 Bright Black (Muted Slate)
        (235, 130, 138), // 9 Bright Red
        (164, 209, 144), // 10 Bright Green
        (230, 198, 138), // 11 Bright Yellow
        (134, 186, 242), // 12 Bright Blue
        (206, 168, 232), // 13 Bright Magenta
        (132, 207, 212), // 14 Bright Cyan
        (216, 223, 232), // 15 Bright White (Soft, non-glaring)
    ];

    const ANSI16_LIGHT: [(u8, u8, u8); 16] = [
        (15, 23, 42),    // 0 Black (Deep Slate Ink)
        (220, 38, 38),   // 1 Red (Crisp Crimson)
        (21, 128, 61),   // 2 Green (Deep Forest)
        (180, 83, 9),    // 3 Yellow (Rich Ochre)
        (29, 78, 216),   // 4 Blue (Royal Blue)
        (126, 34, 206),  // 5 Magenta (Deep Purple)
        (14, 116, 144),  // 6 Cyan (Deep Teal)
        (51, 65, 85),    // 7 White -> Readable Slate on light bg
        (100, 116, 139), // 8 Bright Black (Muted Slate)
        (185, 28, 28),   // 9 Bright Red
        (22, 163, 74),   // 10 Bright Green
        (202, 138, 4),   // 11 Bright Yellow
        (37, 99, 235),   // 12 Bright Blue
        (147, 51, 234),  // 13 Bright Magenta
        (8, 145, 178),   // 14 Bright Cyan
        (15, 23, 42),    // 15 Bright White -> Sharp Dark Ink on light bg
    ];

    if idx < 16 {
        let (r, g, b) = if is_light {
            ANSI16_LIGHT[idx as usize]
        } else {
            ANSI16_DARK[idx as usize]
        };
        return Color32::from_rgb(r, g, b);
    }
    if idx < 232 {
        let n = idx - 16;
        let r = n / 36;
        let g = (n % 36) / 6;
        let b = n % 6;
        let scale = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
        return Color32::from_rgb(scale(r), scale(g), scale(b));
    }
    let gray = 8 + (idx - 232) * 10;
    Color32::from_rgb(gray, gray, gray)
}
