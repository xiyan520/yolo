//! Calculates material parameters and resolves foregrounds against the rendered surface.
use gpui::Rgba;

use super::glass::{GlassMaterial, GlassParams, GlassScene, Optics};
use super::glass_scene::{channels, color, luminance, mix, surface, Backdrop, Color, Stats};
use super::*;

const TEXT_MIN: f32 = 4.5;
const CONTROL_MIN: f32 = 3.0;
const LIGHT_TINT: u32 = 0xF5FAFA;
const DARK_TINT: u32 = 0x132429;
const LIQUID_DARK_PILL: u32 = 0x1B3E47;
const LIQUID_LIGHT_PILL: u32 = 0xE0F0EC;
const LIQUID_MINT_FOCUS: u32 = 0x8CE3D4;

pub(super) fn contrast(a: Color, b: Color) -> f32 {
    contrast_ratio(luminance(a), luminance(b))
}

fn contrast_ratio(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn rgba(c: Color, a: f32) -> Rgba {
    Rgba {
        r: c[0],
        g: c[1],
        b: c[2],
        a,
    }
}

fn gray(c: Color) -> Color {
    [c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722; 3]
}

fn optical_variants(bg: Color) -> [Color; 2] {
    // Saturation in the lens ranges from the source color to its gray value.
    [bg, gray(bg)]
}

fn worst(bg: &Backdrop, color: Color, fill: Rgba, hover: Rgba) -> f32 {
    let foreground = luminance(color);
    bg.contrast_samples()
        .flat_map(optical_variants)
        .flat_map(|bg| {
            [fill, hover].map(|fill| contrast_ratio(foreground, luminance(surface(bg, fill))))
        })
        .fold(f32::MAX, f32::min)
}

pub(super) fn compute(scene: GlassScene, bg: &Backdrop, params: GlassParams) -> GlassMaterial {
    use crate::config::*;
    let stats = Stats::measure(bg);
    let backdrop = stats.dominant;
    let dark_hint = scene == GlassScene::Scene;
    let (raw_light, raw_dark) = if params.adaptive {
        let clear = rgba([0.0; 3], 0.0);
        (
            worst(bg, color(MIST), clear, clear),
            worst(bg, color(INK), clear, clear),
        )
    } else {
        let neutral = color(if dark_hint { SCENE } else { CANVAS });
        (
            contrast(color(MIST), neutral),
            contrast(color(INK), neutral),
        )
    };
    let dark_surface =
        raw_light > raw_dark || ((raw_light - raw_dark).abs() < 0.25 && scene == GlassScene::Scene);
    let complexity = if params.adaptive {
        (stats.range * 0.44 + stats.texture * 0.38).min(0.65)
    } else {
        0.0
    };
    let saturation = if params.adaptive {
        stats.saturation
    } else {
        0.0
    };
    let (alpha, tint, optics) = match params.mode {
        GLASS_CLEAR => (
            0.16 + complexity * 0.35,
            0.23,
            Optics {
                blur: 0.0,
                refraction: 5.0,
                saturation: 100.0,
            },
        ),
        GLASS_TINTED => (
            0.48 + complexity * 0.44,
            0.44,
            Optics {
                blur: 1.0,
                refraction: 3.0,
                saturation: 90.0,
            },
        ),
        GLASS_FROSTED => (
            0.56 + complexity * 0.40,
            0.16,
            Optics {
                blur: 3.0 + complexity * 4.0,
                refraction: 2.0,
                saturation: 75.0,
            },
        ),
        GLASS_SOLID => (1.0, 0.08, Optics::OFF),
        GLASS_CUSTOM => (params.opacity, params.tint, params.optics),
        _ => (
            0.28 + complexity + params.contrast * 0.12,
            0.27,
            Optics {
                blur: complexity * 5.0,
                refraction: 4.5 - complexity * 3.0,
                saturation: 100.0 - (saturation * 10.0 + complexity * 24.0),
            },
        ),
    };

    let base = color(if dark_surface { DARK_TINT } else { LIGHT_TINT });
    let environmental = mix(gray(backdrop), backdrop, 0.55);
    let env = if params.adaptive { params.env } else { 0.0 };
    let inherited = (env * tint * (1.0 - 0.42 * saturation)).clamp(0.0, 0.52);
    let tint = mix(base, environmental, inherited);
    let edge = rgba(
        color(if dark_surface { GLINT } else { INK }),
        0.13 + params.highlight * 0.12,
    );
    let highlight = rgba(
        color(GLINT),
        if dark_surface {
            params.highlight * 0.53
        } else {
            params.highlight * 0.27
        },
    );
    let alpha = alpha.clamp(0.10, 1.0);
    let text = rgba(color(if dark_surface { MIST } else { INK }), 1.0);
    let fill = rgba(tint, alpha);
    let pill_alpha = if params.mode == GLASS_SOLID {
        0.90
    } else if dark_surface {
        0.44
    } else {
        0.54
    };
    let pill_base = color(if dark_surface {
        LIQUID_DARK_PILL
    } else {
        LIQUID_LIGHT_PILL
    });
    let mut material = GlassMaterial {
        fill,
        fill_hover: rgba(mix(tint, base, 0.35), (alpha + 0.07).min(1.0)),
        edge,
        control_edge: text,
        highlight,
        hover: rgba(channels(text), 0.0),
        text,
        icon: text,
        focus: text,
        pill: rgba(mix(pill_base, environmental, inherited * 0.48), pill_alpha),
        pill_text: rgb(if dark_surface { GLINT } else { INK }),
        pill_focus: rgb(if dark_surface { LIQUID_MINT_FOCUS } else { FOCUS }),
        luminance: stats.mean,
        saturation: stats.saturation,
        local_contrast: stats.range,
        texture: stats.texture,
        text_contrast: 0.0,
        shadow: (params.shadow * (0.23 + stats.mean * 0.16 + complexity * 0.26)).clamp(0.0, 0.4),
        optics: if scene == GlassScene::Scene {
            optics
        } else {
            Optics::OFF
        },
    };
    resolve(&mut material, bg, None, TEXT_MIN + 1.1 * params.contrast);
    material
}

/// Check the actual colors for this frame, including during an interrupted
/// transition. Hold the previous polarity while it remains safely readable.
pub(super) fn resolve(mat: &mut GlassMaterial, bg: &Backdrop, previous: Option<Rgba>, target: f32) {
    let candidate = if luminance(channels(mat.text)) < 0.5 {
        INK
    } else {
        MIST
    };
    let alternative = if candidate == INK { MIST } else { INK };
    let score = |c| worst(bg, c, mat.fill, mat.fill_hover);
    let (primary, alternate) = (color(candidate), color(alternative));
    let mut foreground = if score(alternate) >= target && score(alternate) > score(primary) + 0.65 {
        alternate
    } else {
        primary
    };
    if let Some(previous) = previous {
        let old = channels(previous);
        if score(old) >= TEXT_MIN + 0.15 {
            foreground = old;
        }
    }

    let dark_text = luminance(foreground) < 0.5;
    let neutral = color(if dark_text { LIGHT_TINT } else { DARK_TINT });
    // Find the smallest opacity/tint correction on the path to the neutral
    // fallback. This leaves both normal and hover states legible.
    if score(foreground) < target {
        let mut low = 0.0;
        let mut high = 1.0;
        let corrected =
            |fill: Rgba, t| rgba(mix(channels(fill), neutral, t), fill.a + (1.0 - fill.a) * t);
        for _ in 0..8 {
            let t = (low + high) * 0.5;
            let score = worst(
                bg,
                foreground,
                corrected(mat.fill, t),
                corrected(mat.fill_hover, t),
            );
            if score < target {
                low = t;
            } else {
                high = t;
            }
        }
        mat.fill = corrected(mat.fill, high);
        mat.fill_hover = corrected(mat.fill_hover, high);
    }

    let lifted = if dark_text {
        color(LIGHT_TINT)
    } else {
        color(DARK_TINT)
    };
    let hover = rgba(lifted, 0.12);
    mat.hover = hover;
    // Hovering a tab shifts its background away from the text color.
    mat.text_contrast = worst(bg, foreground, mat.fill, mat.fill_hover);
    mat.text = rgba(foreground, 1.0);
    mat.icon = mat.text;
    mat.focus = [FOCUS, 0xA9C9C4]
        .into_iter()
        .map(color)
        .find(|c| worst(bg, *c, mat.fill, mat.fill_hover) >= CONTROL_MIN)
        .map_or(mat.text, |c| rgba(c, 1.0));
    let mut pill_rgb = channels(mat.pill);
    let ink_c = color(INK);
    let glint_c = color(GLINT);
    let use_ink = contrast(ink_c, pill_rgb) >= contrast(glint_c, pill_rgb);
    let pill_fg = if use_ink { ink_c } else { glint_c };
    if contrast(pill_fg, pill_rgb) < TEXT_MIN {
        let anchor = color(if use_ink {
            LIQUID_LIGHT_PILL
        } else {
            LIQUID_DARK_PILL
        });
        let (mut low, mut high) = (0.0_f32, 1.0_f32);
        for _ in 0..8 {
            let t = (low + high) * 0.5;
            if contrast(pill_fg, mix(pill_rgb, anchor, t)) < TEXT_MIN {
                low = t;
            } else {
                high = t;
            }
        }
        pill_rgb = mix(pill_rgb, anchor, high);
        mat.pill = rgba(pill_rgb, mat.pill.a);
    }
    mat.pill_text = rgba(pill_fg, 1.0);
    mat.pill_focus = [
        if use_ink { FOCUS } else { LIQUID_MINT_FOCUS },
        MIST,
        INK,
    ]
    .into_iter()
    .map(color)
    .find(|c| contrast(*c, pill_rgb) >= CONTROL_MIN)
    .map_or(mat.pill_text, |c| rgba(c, 1.0));
    let neighboring = |color| {
        bg.edge
            .into_iter()
            .map(|bg| contrast(color, bg))
            .fold(f32::MAX, f32::min)
    };
    mat.control_edge = [FOCUS, INK, MIST]
        .into_iter()
        .map(color)
        .find(|c| {
            neighboring(*c) >= CONTROL_MIN && worst(bg, *c, mat.fill, mat.fill_hover) >= CONTROL_MIN
        })
        .map_or(mat.text, |c| rgba(c, 1.0));
}

#[cfg(test)]
#[path = "glass_compute_tests.rs"]
mod tests;
