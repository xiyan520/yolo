//! Adaptive glass material.
//!
//! GPUI 0.2 has no composited-backdrop sampling, backdrop blur or shader
//! refraction. This module therefore uses Level-2 context awareness: the scene
//! band (known deep-sea gradient), paper and panel surfaces are the real
//! backdrops of the glass components, so their known colors/geometry are
//! analysed. Nothing here pretends to read arbitrary pixels.

use gpui::{hsla, point, BoxShadow, Rgba};

use super::*;

/// The known backdrop a glass surface actually covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GlassScene {
    /// Floating nav capsule over the deep-sea band (dark, mixed gradient).
    Scene,
    /// Settings cards over the paper page.
    Paper,
    /// Buttons / inputs sitting on a light card.
    Panel,
}

impl GlassScene {
    pub(super) const ALL: [Self; 3] = [Self::Scene, Self::Paper, Self::Panel];

    pub(super) fn index(self) -> usize {
        match self {
            Self::Scene => 0,
            Self::Paper => 1,
            Self::Panel => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct GlassParams {
    pub mode: i32,
    /// 0..1 user intensities.
    pub env: f32,
    pub contrast: f32,
    pub opacity: f32,
    pub tint: f32,
    pub highlight: f32,
    pub shadow: f32,
    pub transition_ms: f32,
}

impl GlassParams {
    pub(super) fn from_config(cfg: &Config) -> Self {
        let ratio = |value: i32, min: i32, max: i32| {
            ((value.clamp(min, max) - min) as f32 / (max - min) as f32).clamp(0.0, 1.0)
        };
        Self {
            mode: cfg.glass_mode.clamp(crate::config::GLASS_AUTO, crate::config::GLASS_CUSTOM),
            env: ratio(cfg.glass_env, 0, 100),
            contrast: ratio(cfg.glass_contrast, 0, 100),
            opacity: ratio(cfg.glass_opacity, 10, 100),
            tint: ratio(cfg.glass_tint, 0, 100),
            highlight: ratio(cfg.glass_highlight, 0, 100),
            shadow: ratio(cfg.glass_shadow, 0, 100),
            transition_ms: cfg.glass_transition.clamp(180, 420) as f32,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct GlassMaterial {
    pub fill: Rgba,
    pub fill_hover: Rgba,
    pub edge: Rgba,
    pub highlight: Rgba,
    pub hover: Rgba,
    pub text: Rgba,
    pub icon: Rgba,
    pub focus: Rgba,
    pub pill: Rgba,
    pub pill_text: u32,
    pub luminance: f32,
    pub saturation: f32,
    pub text_contrast: f32,
    pub shadow: f32,
}

impl GlassMaterial {
    pub(super) fn placeholder() -> Self {
        Self {
            fill: rgba(0xFF_FF_FF_00),
            fill_hover: rgba(0xFF_FF_FF_00),
            edge: rgba(0x20_29_29_00),
            highlight: rgba(0xFF_FF_FF_00),
            hover: rgba(0xFF_FF_FF_00),
            text: rgb(TEXT),
            icon: rgb(MUTED),
            focus: rgb(FOCUS),
            pill: rgba(0xEF_F5_F2_DB),
            pill_text: INK,
            luminance: 1.0,
            saturation: 0.0,
            text_contrast: 7.0,
            shadow: 0.1,
        }
    }

    /// 180–420 ms token interpolation; colors and alphas lerp together.
    pub(super) fn lerp(a: Self, b: Self, t: f32) -> Self {
        let mix = |x: f32, y: f32| x + (y - x) * t;
        Self {
            fill: lerp_rgba(a.fill, b.fill, t),
            fill_hover: lerp_rgba(a.fill_hover, b.fill_hover, t),
            edge: lerp_rgba(a.edge, b.edge, t),
            highlight: lerp_rgba(a.highlight, b.highlight, t),
            hover: lerp_rgba(a.hover, b.hover, t),
            text: lerp_rgba(a.text, b.text, t),
            icon: lerp_rgba(a.icon, b.icon, t),
            focus: lerp_rgba(a.focus, b.focus, t),
            pill: lerp_rgba(a.pill, b.pill, t),
            pill_text: if t < 0.5 { a.pill_text } else { b.pill_text },
            luminance: mix(a.luminance, b.luminance),
            saturation: mix(a.saturation, b.saturation),
            text_contrast: mix(a.text_contrast, b.text_contrast),
            shadow: mix(a.shadow, b.shadow),
        }
    }

    pub(super) fn shadows(&self) -> Vec<BoxShadow> {
        let alpha = self.shadow.clamp(0.0, 0.5);
        vec![
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, alpha),
                offset: point(px(0.0), px(4.0)),
                blur_radius: px(10.0),
                spread_radius: px(-2.0),
            },
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, alpha * 0.7),
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(3.0),
                spread_radius: px(0.0),
            },
        ]
    }
}

fn lerp_rgba(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let mix = |x: f32, y: f32| x + (y - x) * t;
    Rgba {
        r: mix(a.r, b.r),
        g: mix(a.g, b.g),
        b: mix(a.b, b.b),
        a: mix(a.a, b.a),
    }
}
