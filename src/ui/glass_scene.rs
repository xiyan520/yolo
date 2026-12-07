//! The app-owned background shared by the scene band, analysis and optical layer.
use super::*;

use super::glass::GlassScene;

pub(super) const BAND_HEIGHT: f32 = 148.0;
pub(super) const NAV_HEIGHT: f32 = 60.0;
pub(super) const GRID: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Region {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub viewport_width: f32,
}

impl Region {
    pub fn measured(bounds: Bounds<gpui::Pixels>, width: gpui::Pixels) -> Self {
        let quantize = |value: gpui::Pixels| f32::from(value).round();
        Self {
            x: quantize(bounds.origin.x),
            y: quantize(bounds.origin.y),
            w: quantize(bounds.size.width).max(1.0),
            h: quantize(bounds.size.height).max(1.0),
            viewport_width: quantize(width).max(1.0),
        }
    }

    pub fn initial(scene: GlassScene, width: f32) -> Self {
        let w = (width - 32.0).clamp(1.0, 1120.0);
        Self {
            x: (width - w) * 0.5,
            y: if scene == GlassScene::Scene {
                12.0
            } else {
                BAND_HEIGHT
            },
            w,
            h: NAV_HEIGHT,
            viewport_width: width,
        }
    }

    pub fn capsule_point(self, u: f32, v: f32) -> (f32, f32) {
        let y = (v - 0.5) * self.h;
        let radius = 0.5 * self.h.min(self.w);
        let dy = y.clamp(-radius, radius);
        let extent = (self.w * 0.5 - radius) + (radius * radius - dy * dy).sqrt();
        (
            self.x + self.w * 0.5 + (2.0 * u - 1.0) * extent,
            self.y + self.h * v,
        )
    }
}

pub(super) type Color = [f32; 3];

pub(super) fn color(hex: u32) -> Color {
    [16, 8, 0].map(|shift| ((hex >> shift) & 255) as f32 / 255.0)
}

pub(super) fn mix(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

pub(super) fn channels(rgba: gpui::Rgba) -> Color {
    [rgba.r, rgba.g, rgba.b]
}

pub(super) fn surface(bg: Color, rgba: gpui::Rgba) -> Color {
    mix(bg, channels(rgba), rgba.a)
}

fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(v: f32) -> f32 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

fn mix_linear(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| to_srgb(to_linear(a[i]) + (to_linear(b[i]) - to_linear(a[i])) * t))
}

#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn scene_pixel(width: f32, x: f32, y: f32) -> Color {
    scene_pixel_with(width, x, y, SCENE, CANVAS)
}

pub(super) fn scene_pixel_with(
    width: f32,
    x: f32,
    y: f32,
    scene_hex: u32,
    canvas_hex: u32,
) -> Color {
    let top_col = color(scene_hex);
    let bot_col = color(canvas_hex);
    if y >= BAND_HEIGHT {
        return bot_col;
    }
    let t = (y / BAND_HEIGHT).clamp(0.0, 1.0);
    // Quintic C² smootherstep + linear-light blend avoids muddy mid-tones and step seams.
    let blend = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let mut base = mix_linear(top_col, bot_col, blend);
    if y < 0.0 || x < 0.0 || x > width {
        return base;
    }
    let fade = (1.0 - t).powf(1.65);

    let left_glow = {
        let dx = (x - width * 0.20) / (width.max(320.0) * 0.28);
        let dy = (y - 24.0) / 64.0;
        (-(dx * dx + dy * dy)).exp() * 0.24 * fade
    };
    let right_glow = {
        let dx = (x - (width - 240.0)) / 240.0;
        let dy = (y - 18.0) / 60.0;
        (-(dx * dx + dy * dy)).exp() * 0.26 * fade
    };
    let left_tint = mix(color(FOCUS), top_col, 0.35);
    let right_tint = mix(color(MIST), bot_col, 0.25);
    base = mix_linear(base, left_tint, left_glow);
    base = mix_linear(base, right_tint, right_glow);

    let distance = (x - (width - 260.0)).hypot(y - 18.0);
    let stroke = [240.0, 170.0, 102.0]
        .into_iter()
        .map(|radius| (1.0 - (distance - radius).abs() / 1.5).max(0.0))
        .fold(0.0_f32, f32::max);
    mix_linear(base, color(GLINT), stroke * 0.10 * fade)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Backdrop {
    pub body: [Color; GRID * GRID],
    pub edge: [Color; GRID * 4],
    uniform: bool,
}

impl Backdrop {
    pub fn sample(scene: GlassScene, region: Region, parent_fill: gpui::Rgba) -> Self {
        Self::sample_with(scene, region, parent_fill, (SCENE, CANVAS))
    }

    pub fn sample_with(
        scene: GlassScene,
        region: Region,
        parent_fill: gpui::Rgba,
        (scene_hex, canvas_hex): (u32, u32),
    ) -> Self {
        let region = if scene == GlassScene::Scene {
            // Include the source halo of the displaced/blurred lens.
            Region {
                x: region.x - 12.0,
                y: region.y - 12.0,
                w: region.w + 24.0,
                h: region.h + 24.0,
                ..region
            }
        } else {
            region
        };
        Self::from_region(region, |x, y| {
            let bg = scene_pixel_with(region.viewport_width, x, y, scene_hex, canvas_hex);
            match scene {
                GlassScene::Scene | GlassScene::Paper => bg,
                GlassScene::Panel => surface(bg, parent_fill),
                GlassScene::Dialog => color(SOLID),
            }
        })
    }

    pub fn from_region(region: Region, sample: impl Fn(f32, f32) -> Color) -> Self {
        let step = (GRID - 1) as f32;
        let body = std::array::from_fn(|i| {
            let (x, y) = region.capsule_point((i % GRID) as f32 / step, (i / GRID) as f32 / step);
            sample(x, y)
        });
        let edge = std::array::from_fn(|i| {
            let offset = (i % GRID) as f32 / step;
            let (u, v) = match i / GRID {
                0 => (offset, 0.0),
                1 => (offset, 1.0),
                2 => (0.0, offset),
                _ => (1.0, offset),
            };
            sample(region.x + region.w * u, region.y + region.h * v)
        });
        let uniform = body.iter().chain(&edge).all(|color| *color == body[0]);
        Self {
            body,
            edge,
            uniform,
        }
    }

    pub fn for_each(&self) -> impl Iterator<Item = Color> + '_ {
        self.body.iter().chain(&self.edge).copied()
    }

    pub fn contrast_samples(&self) -> impl Iterator<Item = Color> + '_ {
        self.for_each()
            .take(if self.uniform { 1 } else { GRID * (GRID + 4) })
    }
}

pub(super) fn luminance(color: Color) -> f32 {
    let linear = |channel: f32| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color[0]) + 0.7152 * linear(color[1]) + 0.0722 * linear(color[2])
}

fn span(c: Color) -> f32 {
    c.into_iter().fold(0.0, f32::max) - c.into_iter().fold(1.0, f32::min)
}

pub(super) struct Stats {
    pub mean: f32,
    pub range: f32,
    pub saturation: f32,
    pub texture: f32,
    pub dominant: Color,
}

impl Stats {
    pub fn measure(bg: &Backdrop) -> Self {
        // Keep the strongest color cluster. An average of unrelated hues
        // neutralizes exactly the environment color the material should inherit.
        let mut clusters = [([0.0; 3], 0_usize); 64];
        let mut total = 0.0;
        let mut saturation = 0.0;
        let mut lo = 1.0_f32;
        let mut hi = 0.0_f32;
        for c in bg.for_each() {
            let l = luminance(c);
            lo = lo.min(l);
            hi = hi.max(l);
            total += l;
            saturation += span(c) / c.into_iter().fold(0.0_f32, f32::max).max(0.01);
            let [r, g, b] = c.map(|value| (value * 3.99) as usize);
            let (sum, count) = &mut clusters[16 * r + 4 * g + b];
            for i in 0..3 {
                sum[i] += c[i];
            }
            *count += 1;
        }
        let (dominant, count) = clusters
            .into_iter()
            .max_by_key(|(_, count)| *count)
            .unwrap();
        let mut texture = 0.0;
        for (i, c) in bg.body.iter().copied().enumerate() {
            // A smooth gradient has low second differences even when its total
            // contrast is high. Alternating texture produces stronger changes.
            if i % GRID + 2 < GRID {
                texture += span_delta(c, bg.body[i + 1], bg.body[i + 2]);
            }
            if i / GRID + 2 < GRID {
                texture += span_delta(c, bg.body[i + GRID], bg.body[i + GRID * 2]);
            }
        }
        let n = (bg.body.len() + bg.edge.len()) as f32;
        Self {
            mean: total / n,
            range: hi - lo,
            saturation: saturation / n,
            texture: (texture / (GRID * (GRID - 2) * 2) as f32).clamp(0.0, 1.0),
            dominant: dominant.map(|channel| channel / count as f32),
        }
    }
}

fn span_delta(a: Color, b: Color, c: Color) -> f32 {
    (0..3)
        .map(|i| (a[i] - 2.0 * b[i] + c[i]).abs())
        .sum::<f32>()
        / 3.0
}
