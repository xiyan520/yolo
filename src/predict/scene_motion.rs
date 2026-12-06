use super::YoloPrediction;

const MAX_SIDE: usize = 160;
const SEARCH: i32 = 16;
const PATCH: i32 = 3;
const SEARCH_SIDE: usize = (2 * SEARCH + 1) as usize;
const PATCH_PIXELS: u16 = ((2 * PATCH + 1) * (2 * PATCH + 1)) as u16;

/// Image shift of the background between consecutive model-sized frames.
#[derive(Default)]
pub(crate) struct SceneMotion {
    previous: Vec<u8>,
    current: Vec<u8>,
    previous_boxes: Vec<YoloPrediction>,
    size: usize,
}

impl SceneMotion {
    pub(crate) fn observe(
        &mut self,
        bgra: &[u8],
        size: usize,
        boxes: &[YoloPrediction],
        continuous: bool,
    ) -> Option<(f32, f32)> {
        let stride = size.div_ceil(MAX_SIDE).max(1);
        let side = size / stride;
        let mut shift = None;
        if side >= 2 * (SEARCH + PATCH + 8) as usize {
            self.current.resize(side * side, 0);
            for (y, row) in self.current.chunks_exact_mut(side).enumerate() {
                let first = &bgra[y * stride * size * 4..][..size * 4];
                let last = &bgra[(y * stride + stride - 1) * size * 4..][..size * 4];
                for (x, pixel) in row.iter_mut().enumerate() {
                    let left = x * stride * 4;
                    let right = (x * stride + stride - 1) * 4;
                    // Average the cell corners before subsampling. Single-pixel
                    // sampling aliases odd-pixel shifts into a different texture.
                    *pixel = cell_luma([
                        luma(first, left),
                        luma(first, right),
                        luma(last, left),
                        luma(last, right),
                    ]);
                }
            }
            if continuous && self.size == size && self.previous.len() == self.current.len() {
                shift = background_shift(
                    &self.previous,
                    &self.current,
                    side,
                    stride,
                    &self.previous_boxes,
                    boxes,
                );
            }
            std::mem::swap(&mut self.previous, &mut self.current);
            self.previous_boxes.clear();
            self.previous_boxes.extend_from_slice(boxes);
        }
        self.size = size;
        shift
    }
}

/// 四个角像素的加权亮度平均。
///
/// `luma` 的单像素权重和为 6，最亮 1530，四个角相加最亮 6120；`/16` 之后
/// 是 382，直接 `as u8` 会在亮部回绕成暗块（纯白 255 反而变成 126），
/// 让匹配在强光场景里看到一层假的对比结构。这里饱和到 255：宁可亮部
/// 一片平（匹配失败 ⇒ 不做位移补偿），也不要回绕出假纹理。
fn cell_luma(quarters: [u16; 4]) -> u8 {
    let sum: u32 = quarters.iter().map(|value| u32::from(*value)).sum();
    ((sum / 16) as u16).min(255) as u8
}

fn luma(row: &[u8], byte: usize) -> u16 {
    u16::from(row[byte]) + 2 * u16::from(row[byte + 1]) + u16::from(row[byte + 2])
}

fn background_shift(
    previous: &[u8],
    current: &[u8],
    side: usize,
    stride: usize,
    previous_boxes: &[YoloPrediction],
    current_boxes: &[YoloPrediction],
) -> Option<(f32, f32)> {
    if previous == current {
        return Some((0.0, 0.0));
    }
    let mut votes = [(0.0, 0.0, 0u8); 24];
    let mut count = 0;
    let margin = SEARCH + PATCH + 1;
    let extent = side as i32 - 1 - 2 * margin;
    for row in 0..5 {
        let y = margin + (row * 2 + 1) * extent / 10;
        for column in 0..5 {
            // A reticle can stay fixed at the centre while the scene pans.
            if row == 2 && column == 2 {
                continue;
            }
            let x = margin + (column * 2 + 1) * extent / 10;
            let scale = stride as f32;
            if intersects_target(previous_boxes, x as f32 * scale, y as f32 * scale, scale) {
                continue;
            }
            if let Some((dx, dy)) = match_patch(previous, current, side, x, y) {
                if intersects_target(
                    current_boxes, (x as f32 + dx) * scale, (y as f32 + dy) * scale, scale,
                ) {
                    continue;
                }
                let quadrant = 2 * u32::from(row >= 2) + u32::from(column >= 2);
                votes[count] = (dx, dy, 1 << quadrant);
                count += 1;
            }
        }
    }

    // A patch match can follow a foreground object or a fixed HUD. Only a
    // majority supported across the frame can translate the track history.
    let votes = &votes[..count];
    let mut strongest = (0, 0.0, 0.0);
    for &(x, y, _) in votes {
        let (mut support, mut sum_x, mut sum_y, mut regions) = (0, 0.0, 0.0, 0u8);
        for &(dx, dy, region) in votes {
            if (dx - x).abs().max((dy - y).abs()) <= 1.25 {
                support += 1;
                sum_x += dx;
                sum_y += dy;
                regions |= region;
            }
        }
        if support > strongest.0 && regions.count_ones() >= 2 {
            strongest = (support, sum_x, sum_y);
        }
    }
    let (support, x, y) = strongest;
    if support < 3 || support * 2 <= count {
        return None;
    }
    let scale = stride as f32 / support as f32;
    Some((x * scale, y * scale))
}

fn intersects_target(boxes: &[YoloPrediction], x: f32, y: f32, scale: f32) -> bool {
    let margin = (PATCH + 2) as f32 * scale;
    boxes.iter().any(|bbox| {
        x + margin >= bbox.left && x - margin <= bbox.right
            && y + margin >= bbox.top && y - margin <= bbox.bottom
    })
}

fn match_patch(
    previous: &[u8],
    current: &[u8],
    side: usize,
    x: i32,
    y: i32,
) -> Option<(f32, f32)> {
    let mut reference = [0u8; PATCH_PIXELS as usize];
    let mut smallest = u8::MAX;
    let mut largest = u8::MIN;
    let mut next = 0;
    for py in y - PATCH..=y + PATCH {
        let start = py as usize * side + (x - PATCH) as usize;
        for &pixel in &previous[start..start + (2 * PATCH + 1) as usize] {
            smallest = smallest.min(pixel);
            largest = largest.max(pixel);
            reference[next] = pixel;
            next += 1;
        }
    }
    if largest - smallest < 18 {
        return None;
    }

    let mut scores = [0u16; SEARCH_SIDE * SEARCH_SIDE];
    let (mut best, mut best_index) = (u16::MAX, 0);
    for (i, score) in scores.iter_mut().enumerate() {
        let left = x + (i % SEARCH_SIDE) as i32 - SEARCH - PATCH;
        let top = y + (i / SEARCH_SIDE) as i32 - SEARCH - PATCH;
        let mut cost = 0u16;
        for (py, row) in reference.chunks_exact((2 * PATCH + 1) as usize).enumerate() {
            let start = (top as usize + py) * side + left as usize;
            for (&a, &b) in row.iter().zip(&current[start..start + row.len()]) {
                cost += u16::from(a.abs_diff(b));
            }
        }
        *score = cost;
        if cost < best {
            best = cost;
            best_index = i;
        }
    }
    let bx = best_index % SEARCH_SIDE;
    let by = best_index / SEARCH_SIDE;
    if best > PATCH_PIXELS * 21 || bx == 0 || by == 0
        || bx == SEARCH_SIDE - 1 || by == SEARCH_SIDE - 1
    {
        return None;
    }
    let alternative = scores.iter().enumerate().filter_map(|(i, &cost)| {
        let far = (i % SEARCH_SIDE).abs_diff(bx).max((i / SEARCH_SIDE).abs_diff(by)) > 1;
        far.then_some(cost)
    }).min()?;
    if u32::from(alternative) * 10 <= u32::from(best) * 11 + u32::from(PATCH_PIXELS) * 4 {
        return None;
    }
    let x_offset = refine(scores[best_index - 1], best, scores[best_index + 1]);
    let y_offset = refine(scores[best_index - SEARCH_SIDE], best, scores[best_index + SEARCH_SIDE]);
    Some((bx as f32 - SEARCH as f32 + x_offset, by as f32 - SEARCH as f32 + y_offset))
}

fn refine(left: u16, peak: u16, right: u16) -> f32 {
    let (left, peak, right) = (f32::from(left), f32::from(peak), f32::from(right));
    let curvature = (left + right - 2.0 * peak).max(1.0);
    ((left - right) / (2.0 * curvature)).clamp(-0.5, 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: usize = 160;

    fn fixture(dx: i32, dy: i32) -> Vec<u8> {
        let mut image = vec![255; SIZE * SIZE * 4];
        for y in 0..SIZE {
            for x in 0..SIZE {
                let x0 = (x as i32 - dx) as u32;
                let y0 = (y as i32 - dy) as u32;
                let code = x0.wrapping_mul(0x956f_3ba7) ^ y0.wrapping_mul(0x6c8e_9cf5);
                let value = (code.wrapping_mul(0x7feb_352d) >> 24) as u8;
                let index = (y * SIZE + x) * 4;
                image[index..index + 3].fill(value);
            }
        }
        image
    }

    #[test]
    fn bright_cells_saturate_instead_of_wrapping() {
        // 纯白 BGRA：luma = 255 + 2*255 + 3*255 = 1530，四角 6120。
        assert_eq!(cell_luma([1530, 1530, 1530, 1530]), 255);
        // 旧实现 (6120/16) as u8 = 126：亮部被当成暗块。
        assert_ne!(cell_luma([1530, 1530, 1530, 1530]), 126);
        assert_eq!(cell_luma([0, 0, 0, 0]), 0);
        assert_eq!(cell_luma([255, 255, 255, 255]), 63);
        // 单调：越亮越亮，不能回绕。
        let ramp: Vec<u8> = (0..=1530u16).step_by(102).map(|v| cell_luma([v; 4])).collect();
        assert!(ramp.windows(2).all(|pair| pair[0] <= pair[1]), "{ramp:?}");
    }

    #[test]
    fn estimates_shift_even_when_foreground_changes() {
        let mut scene = SceneMotion::default();
        let first = fixture(0, 0);
        let mut second = fixture(7, -5);
        // Keep the reticle texture stationary while the scene shifts.
        for y in 52..108 {
            let from = (y * SIZE + 52) * 4;
            let to = (y * SIZE + 108) * 4;
            second[from..to].copy_from_slice(&first[from..to]);
        }
        assert_eq!(scene.observe(&first, SIZE, &[], false), None);
        let (x, y) = scene.observe(&second, SIZE, &[], true).unwrap();
        assert!((x - 7.0).abs() < 0.3 && (y + 5.0).abs() < 0.3, "{x}, {y}");
    }

    #[test]
    fn rejects_a_flat_scene_change_and_skips_discontinuous_frames() {
        let mut scene = SceneMotion::default();
        let first = vec![10; SIZE * SIZE * 4];
        let second = vec![50; SIZE * SIZE * 4];
        assert_eq!(scene.observe(&first, SIZE, &[], false), None);
        assert_eq!(scene.observe(&second, SIZE, &[], true), None);
        assert_eq!(scene.observe(&fixture(4, 3), SIZE, &[], false), None);
    }
}
