//! Native, per-component material tokens.
use gpui::{hsla, point, BoxShadow, ContentMask, Corners, Pixels, Rgba};

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum GlassScene {
    Scene,
    Paper,
    Panel,
    Dialog,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct GlassParams {
    pub mode: i32,
    pub adaptive: bool,
    pub env: f32,
    pub contrast: f32,
    pub opacity: f32,
    pub tint: f32,
    pub highlight: f32,
    pub shadow: f32,
    pub transition_ms: f32,
    pub optics: Optics,
}

impl GlassParams {
    pub fn from_config(cfg: &Config) -> Self {
        let percent = |value: i32| value.clamp(0, 100) as f32 / 100.0;
        Self {
            mode: cfg
                .glass_mode
                .clamp(crate::config::GLASS_AUTO, crate::config::GLASS_CUSTOM),
            adaptive: cfg.glass_adaptive,
            env: percent(cfg.glass_env),
            contrast: percent(cfg.glass_contrast),
            opacity: percent(cfg.glass_opacity.clamp(10, 100)),
            tint: percent(cfg.glass_tint),
            highlight: percent(cfg.glass_highlight),
            shadow: percent(cfg.glass_shadow),
            transition_ms: cfg.glass_transition.clamp(180, 420) as f32,
            optics: Optics {
                blur: cfg.glass_blur.clamp(0, 6) as f32,
                refraction: cfg.glass_refraction.clamp(0, 6) as f32,
                saturation: cfg.glass_saturation.clamp(50, 100) as f32,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Optics {
    pub blur: f32,
    pub refraction: f32,
    pub saturation: f32,
}

impl Optics {
    pub const OFF: Self = Self {
        blur: 0.0,
        refraction: 0.0,
        saturation: 100.0,
    };

    pub fn cache_key(self) -> [u8; 3] {
        [
            self.refraction.round() as u8,
            self.blur.round() as u8,
            (self.saturation / 5.0).round() as u8 * 5,
        ]
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let mix = |x: f32, y: f32| x + (y - x) * t;
        Self {
            blur: mix(self.blur, other.blur),
            refraction: mix(self.refraction, other.refraction),
            saturation: mix(self.saturation, other.saturation),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct GlassMaterial {
    pub fill: Rgba,
    pub fill_hover: Rgba,
    pub edge: Rgba,
    pub control_edge: Rgba,
    pub highlight: Rgba,
    pub hover: Rgba,
    pub text: Rgba,
    pub icon: Rgba,
    pub focus: Rgba,
    pub pill: Rgba,
    pub pill_text: Rgba,
    pub pill_focus: Rgba,
    pub luminance: f32,
    pub saturation: f32,
    pub local_contrast: f32,
    pub texture: f32,
    pub text_contrast: f32,
    pub shadow: f32,
    pub optics: Optics,
}

impl GlassMaterial {
    pub fn appearance_between(from: Self, to: Self, t: f32) -> Self {
        let mix = |a: Rgba, b: Rgba| Rgba {
            r: a.r + (b.r - a.r) * t,
            g: a.g + (b.g - a.g) * t,
            b: a.b + (b.b - a.b) * t,
            a: a.a + (b.a - a.a) * t,
        };
        Self {
            fill: mix(from.fill, to.fill),
            fill_hover: mix(from.fill_hover, to.fill_hover),
            edge: mix(from.edge, to.edge),
            highlight: mix(from.highlight, to.highlight),
            pill: mix(from.pill, to.pill),
            shadow: from.shadow + (to.shadow - from.shadow) * t,
            optics: from.optics.lerp(to.optics, t),
            ..to
        }
    }

    fn shadows(&self) -> [BoxShadow; 2] {
        let alpha = self.shadow.clamp(0.0, 0.5);
        [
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

    /// Clip out the glass interior so an exterior shadow does not dim its backdrop.
    pub fn paint_shadow(&self, bounds: Bounds<Pixels>, radius: Pixels, window: &mut Window) {
        if self.shadow <= 0.0 {
            return;
        }
        let outer = bounds.dilate(px(24.0));
        let rect =
            |left, top, right, bottom| Bounds::from_corners(point(left, top), point(right, bottom));
        let strips = [
            rect(outer.left(), outer.top(), outer.right(), bounds.top()),
            rect(outer.left(), bounds.bottom(), outer.right(), outer.bottom()),
            rect(outer.left(), bounds.top(), bounds.left(), bounds.bottom()),
            rect(bounds.right(), bounds.top(), outer.right(), bounds.bottom()),
        ];
        let shadows = self.shadows();
        for strip in strips {
            window.with_content_mask(Some(ContentMask { bounds: strip }), |window| {
                window.paint_shadows(bounds, Corners::all(radius), &shadows);
            });
        }
    }
}
