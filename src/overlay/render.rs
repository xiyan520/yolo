use super::*;

use super::window::{dash_visible, glyph};

impl Overlay {
    /// `circles` are `(radius, rgb)` pairs drawn around the centre, matching the
    /// two `Cv2.Circle` calls in the original loop (green = key-1 range, blue =
    /// sniper range, both 2 px wide).
    /// `aim` is the point the engine is currently pulling the crosshair onto, in
    /// overlay (capture) pixels — the original draws the same green dot with
    /// `Cv2.Circle(val, aim_x, aim_y, 4, Green, -1)`.
    pub fn render(
        &mut self,
        boxes: &[OverlayBox],
        style: &OverlayStyle,
        circles: &[(f64, u32)],
        aim: Option<(f64, f64)>,
    ) {
        self.begin_frame();
        let alpha = (style.opacity.clamp(0.0, 1.0) * 255.0) as u8;
        let (cx, cy) = (self.width as f64 * 0.5, self.height as f64 * 0.5);
        for (radius, color) in circles {
            self.draw_circle(cx, cy, *radius, *color, 2, alpha);
        }
        if let Some((ax, ay)) = aim {
            self.draw_dot(ax, ay, 4.0, 0x00ff00, alpha);
        }
        for item in boxes {
            let color = if item.is_target {
                style.target_color
            } else {
                style.normal_color
            };
            self.draw_box(item, color, style.thickness, style.dash, alpha);
            if item.show_distance && item.distance > 0.0 {
                let label = format!("{}m", item.distance as i64);
                let scale = 2;
                let x = item.left as i32;
                let y = item.top as i32 - 5 * scale - 6;
                self.draw_text(x, y, &label, scale, color, alpha);
            }
        }
        self.push();
    }

    pub(super) fn begin_frame(&mut self) {
        let len = (self.width as usize) * (self.height as usize);
        unsafe {
            std::ptr::write_bytes(self.pixels, 0, len);
        }
    }

    pub(super) fn push(&self) {
        unsafe {
            let dst = POINT { x: 0, y: 0 };
            let size = SIZE {
                cx: self.width,
                cy: self.height,
            };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let result = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&dst),
                Some(&size),
                Some(self.mem_dc),
                Some(&src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            if result.is_err() {
                // Losing the surface (e.g. display change) is not fatal; the
                // next frame will recreate it.
            }
        }
    }

    #[inline]
    fn put(&mut self, x: i32, y: i32, rgb: u32, alpha: u8) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height || alpha == 0 {
            return;
        }
        let a = alpha as u32;
        let r = (rgb >> 16) & 0xFF;
        let g = (rgb >> 8) & 0xFF;
        let b = rgb & 0xFF;
        // Layered windows with AC_SRC_ALPHA expect premultiplied colours.
        let value =
            ((a << 24) | ((r * a / 255) << 16) | ((g * a / 255) << 8) | (b * a / 255)) as u32;
        unsafe {
            let index = (y as usize) * (self.width as usize) + (x as usize);
            *self.pixels.add(index) = value;
        }
    }

    fn draw_box(&mut self, item: &OverlayBox, rgb: u32, thickness: i32, dash: i32, alpha: u8) {
        let thickness = thickness.clamp(1, 8);
        let left = item.left.round() as i32;
        let top = item.top.round() as i32;
        let width = item.width.round().max(1.0) as i32;
        let height = item.height.round().max(1.0) as i32;
        let right = left + width;
        let bottom = top + height;

        for t in 0..thickness {
            // Horizontal edges
            for x in left..right {
                if dash_visible(dash, x - left) {
                    self.put(x, top + t, rgb, alpha);
                    self.put(x, bottom - 1 - t, rgb, alpha);
                }
            }
            // Vertical edges
            for y in top..bottom {
                if dash_visible(dash, y - top) {
                    self.put(left + t, y, rgb, alpha);
                    self.put(right - 1 - t, y, rgb, alpha);
                }
            }
        }
    }

    /// Midpoint circle outline with a square brush, mirroring OpenCV's 8-way
    /// thickness-2 circle closely enough for an overlay.
    /// Filled disc, used for the aim point marker.
    fn draw_dot(&mut self, cx: f64, cy: f64, radius: f64, rgb: u32, alpha: u8) {
        let r = radius.max(1.0) as i32;
        let (cx, cy) = (cx.round() as i32, cy.round() as i32);
        for y in -r..=r {
            for x in -r..=r {
                if x * x + y * y <= r * r {
                    self.put(cx + x, cy + y, rgb, alpha);
                }
            }
        }
    }

    fn draw_circle(&mut self, cx: f64, cy: f64, radius: f64, rgb: u32, thickness: i32, alpha: u8) {
        if radius < 1.0 {
            return;
        }
        let r = radius as i32;
        let (cx, cy) = (cx.round() as i32, cy.round() as i32);
        let half = (thickness.max(1) - 1) / 2;
        let mut x = r;
        let mut y = 0;
        let mut err = 1 - r;
        while x >= y {
            for (px, py) in [
                (cx + x, cy + y),
                (cx + y, cy + x),
                (cx - y, cy + x),
                (cx - x, cy + y),
                (cx - x, cy - y),
                (cx - y, cy - x),
                (cx + y, cy - x),
                (cx + x, cy - y),
            ] {
                for ox in -half..=half {
                    for oy in -half..=half {
                        self.put(px + ox, py + oy, rgb, alpha);
                    }
                }
            }
            y += 1;
            if err < 0 {
                err += 2 * y + 1;
            } else {
                x -= 1;
                err += 2 * (y - x) + 1;
            }
        }
    }

    fn draw_text(&mut self, x: i32, y: i32, text: &str, scale: i32, rgb: u32, alpha: u8) {
        let scale = scale.max(1);
        let mut cursor = x;
        for ch in text.chars() {
            let glyph = glyph(ch);
            for (row, bits) in glyph.iter().enumerate() {
                for col in 0..3 {
                    if bits & (1 << (2 - col)) == 0 {
                        continue;
                    }
                    for dy in 0..scale {
                        for dx in 0..scale {
                            self.put(
                                cursor + col * scale + dx,
                                y + row as i32 * scale + dy,
                                rgb,
                                alpha,
                            );
                        }
                    }
                }
            }
            cursor += 4 * scale;
        }
    }
}
