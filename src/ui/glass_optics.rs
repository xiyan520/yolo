//! Rasterizes only the app-owned scene band and the navigation lens.
use std::sync::Arc;

use gpui::{canvas, point, Corners, PathBuilder, Pixels, RenderImage, Rgba};
use image::{Frame, RgbaImage};

use super::*;

use super::glass::Optics;
use super::glass_scene::{mix, scene_pixel_with, Color, Region, BAND_HEIGHT};

#[derive(Default)]
pub(super) struct SceneImages {
    band: Option<((Region, (u32, u32)), Arc<RenderImage>)>,
    lens: Option<((Region, [u8; 3], (u32, u32)), Arc<RenderImage>)>,
    liquid_dome: Option<Arc<RenderImage>>,
}

impl SceneImages {
    pub fn liquid_dome(&mut self) -> Arc<RenderImage> {
        if let Some(image) = &self.liquid_dome {
            return image.clone();
        }
        // Smooth optical curvature reflection + bottom caustic bounce in premultiplied BGRA.
        let (w, h) = (192u32, 44u32);
        let image = RgbaImage::from_fn(w, h, |x, y| {
            let nx = (x as f32 + 0.5) / w as f32 * 2.0 - 1.0;
            let ny = (y as f32 + 0.5) / h as f32;
            let center_falloff = (1.0 - nx * nx * 0.45).max(0.0);
            let top_arc = (1.0 - ny / 0.48).max(0.0).powf(2.1) * center_falloff;
            let bottom_caustic = ((ny - 0.68) / 0.32).max(0.0).powf(2.0) * (1.0 - nx * nx * 0.3).max(0.0);
            let alpha_f = (top_arc * 0.22 + bottom_caustic * 0.11).clamp(0.0, 0.28);
            let a = (alpha_f * 255.0).round() as u8;
            let r = (alpha_f * (top_arc * 245.0 + bottom_caustic * 155.0) / (top_arc + bottom_caustic + 1e-4)).clamp(0.0, 255.0).round() as u8;
            let g = (alpha_f * (top_arc * 255.0 + bottom_caustic * 238.0) / (top_arc + bottom_caustic + 1e-4)).clamp(0.0, 255.0).round() as u8;
            let b = (alpha_f * (top_arc * 252.0 + bottom_caustic * 230.0) / (top_arc + bottom_caustic + 1e-4)).clamp(0.0, 255.0).round() as u8;
            image::Rgba([b, g, r, a])
        });
        let rendered = Arc::new(RenderImage::new([Frame::new(image)]));
        self.liquid_dome = Some(rendered.clone());
        rendered
    }
    fn band(&mut self, region: Region, colors: (u32, u32), window: &mut Window) -> Arc<RenderImage> {
        let key = (region, colors);
        if let Some((old, image)) = &self.band {
            if *old == key {
                return image.clone();
            }
        }
        if let Some((_, image)) = self.band.take() {
            let _ = window.drop_image(image);
        }
        let image = raster(region, |x, y| scene_pixel_with(region.viewport_width, x, y, colors.0, colors.1));
        self.band = Some((key, image.clone()));
        image
    }

    pub fn lens(
        &mut self,
        region: Region,
        optics: Optics,
        colors: (u32, u32),
        window: &mut Window,
    ) -> Arc<RenderImage> {
        let key = (region, optics.cache_key(), colors);
        if let Some((old, image)) = &self.lens {
            if *old == key {
                return image.clone();
            }
        }
        self.clear_lens(window);
        let image = raster(region, |x, y| refracted_pixel(region, key.1, colors, x, y));
        self.lens = Some((key, image.clone()));
        image
    }

    pub fn clear_lens(&mut self, window: &mut Window) {
        if let Some((_, image)) = self.lens.take() {
            let _ = window.drop_image(image);
        }
    }
}

fn raster(region: Region, mut sample: impl FnMut(f32, f32) -> Color) -> Arc<RenderImage> {
    let width = region.w.clamp(1.0, 1536.0) as u32;
    let height = region.h.clamp(1.0, BAND_HEIGHT) as u32;
    let dx = region.w / width as f32;
    let dy = region.h / height as f32;
    let image = RgbaImage::from_fn(width, height, |x, y| {
        let [r, g, b] = sample(
            region.x + (x as f32 + 0.5) * dx,
            region.y + (y as f32 + 0.5) * dy,
        );
        // Subtle 2x2 ordered Bayer dither eliminates 8-bit gradient banding.
        let dither = match ((x & 1) << 1) | (y & 1) {
            0 => -0.375 / 255.0,
            1 => 0.125 / 255.0,
            2 => 0.375 / 255.0,
            _ => -0.125 / 255.0,
        };
        let byte = |channel: f32| (255.0 * (channel + dither).clamp(0.0, 1.0)).round() as u8;
        // GPUI's sprite atlas consumes BGRA pixels on Windows.
        image::Rgba([byte(b), byte(g), byte(r), 255])
    });
    Arc::new(RenderImage::new([Frame::new(image)]))
}

pub(super) fn displacement(region: Region, x: f32, y: f32, strength: f32) -> (f32, f32) {
    let radius = region.w.min(region.h) * 0.5;
    let cx = x - (region.x + region.w * 0.5);
    let cy = y - (region.y + region.h * 0.5);
    let spine = (region.w * 0.5 - radius).max(0.0);
    let nx = cx - cx.clamp(-spine, spine);
    let distance = nx.hypot(cy);
    if distance <= 0.01 {
        return (0.0, 0.0);
    }
    let edge_width = (radius * 0.42).clamp(1.0, 13.0);
    let edge = ((distance - radius + edge_width) / edge_width).clamp(0.0, 1.0);
    let offset = strength.min(radius * 0.32) * edge * edge;
    (-nx / distance * offset, -cy / distance * offset)
}

fn refracted_pixel(
    region: Region,
    [refraction, blur, saturation]: [u8; 3],
    (scene_hex, canvas_hex): (u32, u32),
    x: f32,
    y: f32,
) -> Color {
    let (dx, dy) = displacement(region, x, y, f32::from(refraction));
    let (x, y) = (x + dx, y + dy);
    let scene = |x, y| scene_pixel_with(region.viewport_width, x, y, scene_hex, canvas_hex);
    let pixel = scene(x, y);
    let pixel = if blur == 0 {
        pixel
    } else {
        let blur = f32::from(blur);
        let neighbors = mix(
            mix(scene(x - blur, y), scene(x + blur, y), 0.5),
            mix(scene(x, y - blur), scene(x, y + blur), 0.5),
            0.5,
        );
        mix(pixel, neighbors, 0.65)
    };
    let gray = pixel[0] * 0.2126 + pixel[1] * 0.7152 + pixel[2] * 0.0722;
    mix([gray; 3], pixel, f32::from(saturation) / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::glass_scene::scene_pixel;

    #[test]
    fn lens_bends_toward_the_center_only_near_rounded_edges() {
        let region = Region::initial(super::super::glass::GlassScene::Scene, 1000.0);
        let center = region.x + region.w * 0.5;
        let middle = region.y + region.h * 0.5;
        assert_eq!(displacement(region, center, middle, 6.0), (0.0, 0.0));
        assert_eq!(displacement(region, center, region.y, 6.0), (0.0, 6.0));
        assert_eq!(displacement(region, region.x, middle, 6.0), (6.0, 0.0));
        assert_ne!(
            refracted_pixel(region, [6, 0, 100], (SCENE, CANVAS), center, region.y),
            scene_pixel(region.viewport_width, center, region.y)
        );
        assert_eq!(
            refracted_pixel(region, [0, 0, 100], (SCENE, CANVAS), center, middle),
            scene_pixel(region.viewport_width, center, middle)
        );
    }
}

pub(super) fn paint_glint(bounds: Bounds<Pixels>, tint: Rgba, window: &mut Window) {
    if tint.a <= 0.0 {
        return;
    }
    let radius = bounds.size.height.min(bounds.size.width) / 2.0 - px(1.0);
    if radius <= px(0.0) {
        return;
    }
    let left = bounds.origin.x + radius + px(1.0);
    let right = bounds.origin.x + bounds.size.width - radius - px(1.0);
    let center = bounds.origin.y + bounds.size.height / 2.0;
    let mut path = PathBuilder::stroke(px(1.25));
    let arc = |cx, angle: f32| point(cx + radius * angle.cos(), center + radius * angle.sin());
    let pi = std::f32::consts::PI;
    path.move_to(arc(left, 1.05 * pi));
    for step in 1..=10 {
        path.line_to(arc(left, (1.05 + 0.45 * step as f32 / 10.0) * pi));
    }
    path.line_to(arc(right, 1.5 * pi));
    for step in 1..=8 {
        path.line_to(arc(right, (1.5 + 0.42 * step as f32 / 8.0) * pi));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, tint);
    }

    // Subtle bottom inner rim so the floating capsule feels thicker at the base.
    let mut bottom_rim = PathBuilder::stroke(px(1.0));
    bottom_rim.move_to(arc(left, 0.50 * pi));
    bottom_rim.line_to(arc(right, 0.50 * pi));
    if let Ok(path) = bottom_rim.build() {
        window.paint_path(
            path,
            Rgba {
                a: (tint.a * 0.35).min(0.2),
                ..tint
            },
        );
    }
}

impl IveApp {
    pub(super) fn scene_band(&self) -> impl IntoElement {
        let images = self.glass_images.clone();
        let colors = (self.scene_color(), self.canvas_color());
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let region = Region::measured(bounds, window.viewport_size().width);
                let band = images.borrow_mut().band(region, colors, window);
                let _ = window.paint_image(bounds, Corners::default(), band, 0, false);
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(BAND_HEIGHT))
    }
}
