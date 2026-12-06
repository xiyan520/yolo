//! WCAG color math, known-backdrop samples and token derivation.

use gpui::Rgba;

use super::*;
use super::glass::{GlassMaterial, GlassParams, GlassScene};

// ----- color math -------------------------------------------------------------

fn linear(channel: f32) -> f32 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(color: u32) -> f32 {
    let r = linear(((color >> 16) & 0xFF) as f32 / 255.0);
    let g = linear(((color >> 8) & 0xFF) as f32 / 255.0);
    let b = linear((color & 0xFF) as f32 / 255.0);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast(a: u32, b: u32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let channel = |shift: u32| {
        let x = ((a >> shift) & 0xFF) as f32;
        let y = ((b >> shift) & 0xFF) as f32;
        ((x + (y - x) * t) as u32).min(255) << shift
    };
    channel(16) | channel(8) | channel(0)
}

fn gray(color: u32) -> u32 {
    let value = (((color >> 16) & 0xFF) + ((color >> 8) & 0xFF) + (color & 0xFF)) / 3;
    (value << 16) | (value << 8) | value
}

fn saturation(color: u32) -> f32 {
    let channels = [
        ((color >> 16) & 0xFF) as f32,
        ((color >> 8) & 0xFF) as f32,
        (color & 0xFF) as f32,
    ];
    let max = channels[0].max(channels[1]).max(channels[2]);
    let min = channels[0].min(channels[1]).min(channels[2]);
    if max <= 0.0 {
        0.0
    } else {
        (max - min) / max
    }
}

fn composite(bg: u32, tint: u32, alpha: f32) -> u32 {
    mix(bg, tint, alpha)
}

fn rgba_of(color: u32, alpha: f32) -> Rgba {
    Rgba {
        r: ((color >> 16) & 0xFF) as f32 / 255.0,
        g: ((color >> 8) & 0xFF) as f32 / 255.0,
        b: (color & 0xFF) as f32 / 255.0,
        a: alpha.clamp(0.0, 1.0),
    }
}

fn average_rgb(a: u32, b: u32) -> u32 {
    mix(a, b, 0.5)
}

// ----- backdrop descriptors ---------------------------------------------------

/// Four low-resolution samples of the surface the glass actually covers.
/// Scene: the nav capsule spans y = 12..72 of the 120 px scene gradient.
fn samples(scene: GlassScene) -> ([u32; 4], f32) {
    match scene {
        GlassScene::Scene => {
            let at = |t: f32| mix(SCENE, PAPER, t);
            ([at(0.10), at(0.30), at(0.50), at(0.60)], 0.45)
        }
        GlassScene::Paper => ([PAPER, SOLID, PANEL_ALT, HOVER], 0.12),
        GlassScene::Panel => ([SOLID, PANEL_ALT, HOVER, 0xFFFFFF], 0.05),
    }
}

/// Text color with the best worst-case WCAG contrast over all samples.
fn best_text(samples: [u32; 4], tint: u32, alpha: f32) -> (u32, f32) {
    let mut best = (INK, 0.0);
    for candidate in [INK, MIST] {
        let mut worst = f32::MAX;
        for bg in samples {
            worst = worst.min(contrast(candidate, composite(bg, tint, alpha)));
        }
        if worst > best.1 {
            best = (candidate, worst);
        }
    }
    best
}

fn min_contrast(samples: [u32; 4], tint: u32, alpha: f32, color: u32) -> f32 {
    samples
        .iter()
        .map(|bg| contrast(color, composite(*bg, tint, alpha)))
        .fold(f32::MAX, f32::min)
}

pub(super) fn compute(scene: GlassScene, params: &GlassParams) -> GlassMaterial {
    let (samples, texture) = samples(scene);
    let lum = samples.iter().map(|c| luminance(*c)).sum::<f32>() / 4.0;
    let sat = samples.iter().map(|c| saturation(*c)).sum::<f32>() / 4.0;
    let local = samples
        .iter()
        .map(|c| luminance(*c))
        .fold((0.0f32, 1.0f32), |(hi, lo), l| (hi.max(l), lo.min(l)));
    let local = local.0 - local.1;
    let dominant = average_rgb(
        average_rgb(samples[0], samples[1]),
        average_rgb(samples[2], samples[3]),
    );

    // Mixed backgrounds use the darkest/brightest split, not the average alone.
    let light_text = lum < 0.42;
    let (mut alpha, concentration) = match params.mode {
        crate::config::GLASS_CLEAR => (if light_text { 0.08 } else { 0.52 }, 0.12),
        crate::config::GLASS_TINTED => (if light_text { 0.34 } else { 0.80 }, 0.45),
        crate::config::GLASS_FROSTED => (if light_text { 0.52 } else { 0.92 }, 0.08),
        crate::config::GLASS_SOLID => (0.97, 0.04),
        crate::config::GLASS_CUSTOM => (params.opacity, params.tint),
        _ => (
            if light_text {
                0.16 + local * 0.55 + texture * 0.22 + params.contrast * 0.10
            } else {
                0.72 + texture * 0.10 + params.contrast * 0.06
            },
            0.10 + params.env * 0.30,
        ),
    };

    let base_tint = if light_text {
        mix(0x1B_26_28, dominant, params.env * 0.22)
    } else {
        mix(0xF8_F7_F2, dominant, params.env * 0.18)
    };
    // Tint concentration is capped: never paint the dominant color at full strength.
    let mut tint = mix(gray(base_tint), base_tint, concentration.clamp(0.0, 0.5));

    let target = 4.5 + params.contrast * 1.5;
    let (mut text_rgb, mut text_contrast) = best_text(samples, tint, alpha);
    let mut guard = 0;
    while text_contrast < target && alpha < 0.985 && guard < 16 {
        alpha = (alpha + 0.035).min(0.985);
        (text_rgb, text_contrast) = best_text(samples, tint, alpha);
        guard += 1;
    }
    // Last-resort solid fallback keeps the component readable.
    if text_contrast < 4.5 {
        alpha = 0.985;
        tint = if luminance(tint) > 0.5 { SOLID } else { 0x1B_26_28 };
        (text_rgb, text_contrast) = best_text(samples, tint, alpha);
    }

    let dark_text = luminance(text_rgb) < 0.5;
    let edge = if dark_text {
        rgba_of(INK, 0.14 + params.highlight * 0.06)
    } else {
        rgba_of(GLINT, 0.22 + params.highlight * 0.22)
    };
    let highlight = rgba_of(GLINT, 0.20 + params.highlight * 0.30);
    let focus_rgb = if min_contrast(samples, tint, alpha, FOCUS) >= 3.0 {
        FOCUS
    } else if min_contrast(samples, tint, alpha, 0xA9_C9_C4) >= 3.0 {
        0xA9_C9_C4
    } else {
        text_rgb
    };
    let shadow = (0.06 + params.shadow * 0.24 + (1.0 - lum) * 0.10 + local * 0.08)
        .clamp(0.0, 0.5);

    GlassMaterial {
        fill: rgba_of(tint, alpha),
        fill_hover: rgba_of(mix(tint, text_rgb, 0.06), (alpha + 0.05).min(0.985)),
        edge,
        highlight,
        hover: rgba_of(text_rgb, if dark_text { 0.06 } else { 0.10 }),
        text: rgba_of(text_rgb, 1.0),
        icon: rgba_of(text_rgb, 0.86),
        focus: rgba_of(focus_rgb, 1.0),
        pill: rgba_of(mix(SOLID, dominant, 0.08), 0.90),
        pill_text: INK,
        luminance: lum,
        saturation: sat,
        text_contrast,
        shadow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> GlassParams {
        GlassParams::from_config(&Config::default())
    }

    #[test]
    fn contrast_meets_wcag_for_every_scene() {
        for scene in GlassScene::ALL {
            let material = compute(scene, &params());
            assert!(
                material.text_contrast >= 4.5,
                "{scene:?} contrast {}",
                material.text_contrast
            );
        }
    }

    #[test]
    fn every_mode_keeps_body_contrast() {
        let mut params = params();
        for mode in [
            crate::config::GLASS_AUTO,
            crate::config::GLASS_CLEAR,
            crate::config::GLASS_TINTED,
            crate::config::GLASS_FROSTED,
            crate::config::GLASS_SOLID,
            crate::config::GLASS_CUSTOM,
        ] {
            params.mode = mode;
            for scene in GlassScene::ALL {
                let material = compute(scene, &params);
                assert!(
                    material.text_contrast >= 4.5,
                    "mode {mode} {scene:?} contrast {}",
                    material.text_contrast
                );
            }
        }
    }

    #[test]
    fn custom_low_opacity_still_escalates_for_readability() {
        let mut params = params();
        params.mode = crate::config::GLASS_CUSTOM;
        params.opacity = 0.10;
        for scene in GlassScene::ALL {
            let material = compute(scene, &params);
            assert!(material.text_contrast >= 4.5);
        }
    }

    #[test]
    fn scene_uses_light_text_and_paper_uses_ink() {
        let scene = compute(GlassScene::Scene, &params());
        let paper = compute(GlassScene::Paper, &params());
        assert!(luminance_of(scene.text) > 0.5);
        assert!(luminance_of(paper.text) < 0.5);
    }

    fn luminance_of(color: Rgba) -> f32 {
        0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
    }
}
