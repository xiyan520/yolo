//! Liquid-glass design tokens: cool sea-mist canvas / porcelain cards / deep-sea
//! scene / teal-sage focus. All pages and controls share these palette tokens.

/// Page canvas: cool sea-mist backdrop so translucent glass cards & edges pop cleanly.
pub const CANVAS: u32 = 0xE4ECEB;
pub const INK: u32 = 0x162326;
pub const SCENE: u32 = 0x1B353E;
pub const MIST: u32 = 0xE2F0ED;
pub const GLINT: u32 = 0xFFFFFF;
pub const FOCUS: u32 = 0x3C7370;
pub const SOLID: u32 = 0xFAFCFC;
/// Recessed tile / reading slot background inside cards.
pub const TILE_BG: u32 = 0xF1F6F5;
pub const TILE_BORDER: u32 = 0xDCE6E4;

// Page-level semantic tokens.
pub const SIDEBAR: u32 = 0xDCE7E5;
pub const PANEL: u32 = SOLID;
pub const PANEL_ALT: u32 = 0xEAEFED;
pub const PANEL_ELEVATED: u32 = SOLID;
pub const BORDER: u32 = 0xD3DFDD;
pub const BORDER_STRONG: u32 = 0x9CB9B4;
pub const TEXT: u32 = INK;
pub const MUTED: u32 = 0x516463;
pub const DIM: u32 = 0x7D908E;
pub const ACCENT: u32 = FOCUS;
pub const ACCENT_SOFT: u32 = 0xDFF0EC;
pub const ACCENT_HOVER: u32 = 0x518A86;
pub const ON_ACCENT: u32 = GLINT;
pub const SELECTED: u32 = 0xE1EFEA;
pub const HOVER: u32 = 0xE6EEEC;
pub const OK: u32 = 0x2E7D5B;
pub const OK_BG: u32 = 0xE3F2EB;
pub const WARN: u32 = 0x926018;
pub const WARN_BG: u32 = 0xF7EFDA;
pub const DANGER: u32 = 0xAE423A;
pub const DANGER_BG: u32 = 0xF8E5E3;

pub(super) fn parse_hex_color(value: &str, fallback: u32) -> u32 {
    let body = value.trim().trim_start_matches('#');
    if body.len() >= 6 && body.chars().take(6).all(|c| c.is_ascii_hexdigit()) {
        u32::from_str_radix(&body[..6], 16).unwrap_or(fallback) & 0xFFFFFF
    } else {
        fallback & 0xFFFFFF
    }
}

pub(super) fn header_palette(scene: u32, canvas: u32) -> (u32, gpui::Rgba, gpui::Rgba) {
    let mid = super::glass_scene::mix(
        super::glass_scene::color(scene),
        super::glass_scene::color(canvas),
        0.82,
    );
    if super::glass_scene::luminance(mid) < 0.36 {
        (GLINT, gpui::rgba(0xE2_F0_ED_B8), gpui::rgba(0xE2_F0_ED_24))
    } else {
        (INK, gpui::rgb(MUTED).into(), gpui::rgba(0x20_29_29_10))
    }
}

pub(super) fn hero_palette(scene: u32) -> (u32, gpui::Rgba, gpui::Rgba, gpui::Rgba) {
    if super::glass_scene::luminance(super::glass_scene::color(scene)) < 0.40 {
        (
            GLINT,
            gpui::rgba(0xE2_F0_ED_B8),
            gpui::rgba(0x0E_1E_23_66),
            gpui::rgba(0xE2_F0_ED_36),
        )
    } else {
        (
            INK,
            gpui::rgba(0x16_23_26_B8),
            gpui::rgba(0x16_23_26_12),
            gpui::rgba(0x16_23_26_24),
        )
    }
}
