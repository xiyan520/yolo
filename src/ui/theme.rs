//! Liquid-glass design tokens: paper / ink / deep-sea scene / salt mist /
//! glint / sage focus. The legacy constant names are kept as aliases so every
//! page picks up the light palette without touching its layout code.
//!
//! GPUI is a native renderer with no SVG displacement filter, so surfaces are
//! built from translucent fills, 1 px glint edges and a gradient scene band —
//! the documented degradation of the reference's refraction effect.

use gpui::{linear_gradient, rgba, Background};

pub const PAPER: u32 = 0xF3F2ED;
/// Page canvas: slightly deeper than paper so translucent glass keeps an edge.
pub const CANVAS: u32 = 0xE9E6DE;
pub const INK: u32 = 0x202929;
pub const SCENE: u32 = 0x25414A;
pub const MIST: u32 = 0xE4EFEB;
pub const GLINT: u32 = 0xFFFFFF;
pub const FOCUS: u32 = 0x557B79;
pub const SOLID: u32 = 0xFCFCFA;

// Page-level aliases (previously the dark theme).
pub const BG: u32 = PAPER;
pub const SIDEBAR: u32 = MIST;
pub const PANEL: u32 = SOLID;
pub const PANEL_ALT: u32 = 0xF0EFE9;
pub const PANEL_ELEVATED: u32 = SOLID;
pub const BORDER: u32 = 0xDDDCD4;
pub const BORDER_STRONG: u32 = 0xB9C8C4;
pub const TEXT: u32 = INK;
pub const MUTED: u32 = 0x5E6B68;
pub const DIM: u32 = 0x8A9491;
pub const ACCENT: u32 = FOCUS;
pub const ACCENT_SOFT: u32 = 0xE4EFEB;
pub const ACCENT_HOVER: u32 = 0x6B918E;
pub const ON_ACCENT: u32 = GLINT;
pub const SELECTED: u32 = 0xE4EFEB;
pub const HOVER: u32 = 0xECEBE5;
pub const OK: u32 = 0x3F7D62;
pub const OK_BG: u32 = 0xE6F2EC;
pub const WARN: u32 = 0x8A611C;
pub const WARN_BG: u32 = 0xF6EEDA;
pub const DANGER: u32 = 0xA4473F;
pub const DANGER_BG: u32 = 0xF7E6E3;

/// Deep-sea scene fading into the page canvas; sits behind the floating nav.
pub fn scene_backdrop() -> Background {
    linear_gradient(
        180.0,
        gpui::linear_color_stop(rgba((SCENE << 8) | 0xFF), 0.0),
        gpui::linear_color_stop(rgba((CANVAS << 8) | 0xFF), 1.0),
    )
}
