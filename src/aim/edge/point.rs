use super::*;

/// `YFromTopByPart`, indexed by `part + 5`.
const Y_FROM_TOP: [f32; 11] = [
    1.0, 0.93, 0.8, 0.65, 0.5, 0.36, 0.26, 0.17, 0.11, 0.05, 0.02,
];

pub(super) fn head_units(box_h: f32) -> f32 {
    let adaptive = ((150.0 - box_h) / 105.0).clamp(0.0, 1.0);
    3.3 + 0.9 * adaptive
}

pub(super) fn part_units(part: i32, box_h: f32) -> f32 {
    match part.clamp(-5, 5) {
        4 => head_units(box_h) - 0.3,
        3 => 2.72,
        other => other as f32,
    }
}

/// `AimEngine.ComputeAimPixel`. `pianyi` is `image_size / 2`.
pub fn aim_pixel(
    box_: &YoloPrediction,
    part: i32,
    hfix: i32,
    pianyi: i32,
) -> (f32, f32) {
    let centre_x = ((box_.left + box_.right) as i32) / 2 - pianyi;
    let centre_y = ((box_.top + box_.bottom) as i32) / 2 - pianyi;
    let unit_y = box_.height() / 10.0;
    let unit_x = box_.width() / 10.0;
    let part = part.clamp(-5, 5);
    let hfix = hfix.clamp(-5, 5);
    (
        centre_x as f32 + unit_x * hfix as f32,
        centre_y as f32 - unit_y * part_units(part, box_.height()),
    )
}

/// `AimEngine.ClampAimPixelToBox`.
pub fn clamp_to_box(
    aim: &mut (f32, f32),
    box_: &YoloPrediction,
    pianyi: i32,
) {
    let left = box_.left.min(box_.right);
    let right = box_.left.max(box_.right);
    let top = box_.top.min(box_.bottom);
    let bottom = box_.top.max(box_.bottom);
    let shift = pianyi as f32;
    let mut x = aim.0 + shift;
    let mut y = aim.1 + shift;
    if x < left {
        x = left;
    } else if x > right {
        x = right;
    }
    if y < top {
        y = top;
    } else if y > bottom {
        y = bottom;
    }
    *aim = (x - shift, y - shift);
}

/// `AimEngine.AimPartYFraction`.
pub fn y_fraction(part: i32) -> f32 {
    Y_FROM_TOP[(part.clamp(-5, 5) + 5) as usize]
}

/// The target's edge correction writes absolute image coordinates while the
/// rest of `ProcessFrame` works relative to `pianyi`; this port subtracts
/// `pianyi` so the caller keeps one coordinate contract.
pub fn edge_adjust(
    aim: &mut (f32, f32),
    box_: &YoloPrediction,
    img_size: usize,
    part: i32,
    pianyi: i32,
) {
    let fraction = y_fraction(part);
    let height = box_.height();
    if box_.top <= 1.5 && fraction < 0.5 {
        aim.1 = box_.top + height * 0.08 - pianyi as f32;
    } else if box_.bottom >= img_size as f32 - 1.5 && fraction > 0.5 {
        aim.1 = box_.bottom - height * 0.08 - pianyi as f32;
    }
}

/// Full Edge aim point, relative to the image centre: box-tenths part point,
/// head-box anchor for part 4, then the box clamp / top-bottom correction.
/// Shared by the output path and the overlay dot so they cannot drift.
///
/// The head anchor uses both axes: the body box centre is not the head centre
/// when the target is turned sideways, and using it puts the aim point on the
/// side of the head. `hfix` still applies as the user's horizontal offset.
pub fn aim_point(
    box_: &YoloPrediction,
    part: i32,
    hfix: i32,
    img_size: usize,
    head: Option<(f32, f32)>,
) -> (f32, f32) {
    let pianyi = (img_size / 2) as i32;
    let mut aim = aim_pixel(box_, part, hfix, pianyi);
    if let (4, Some((head_x, head_y))) = (part, head) {
        let unit_x = box_.width() / 10.0;
        let hfix = hfix.clamp(-5, 5) as f32;
        aim = (
            head_x - pianyi as f32 + unit_x * hfix,
            head_y - pianyi as f32,
        );
    } else {
        clamp_to_box(&mut aim, box_, pianyi);
        edge_adjust(&mut aim, box_, img_size, part, pianyi);
    }
    aim
}

/// `AimEngine.IsTargetWithinFov` on the aim pixel, not the box.
pub fn within_fov(aim: (f32, f32), img_size: usize, range_percent: i32) -> bool {
    let range = range_percent.clamp(10, 200) as i64;
    let radius = img_size as i64 * range / 100 / 2;
    let x = aim.0.round_ties_even() as i64;
    let y = aim.1.round_ties_even() as i64;
    // C# truncates `(int)Math.Sqrt(...)`; a squared compare would reject
    // corner points that the original accepts.
    let distance = ((x * x + y * y) as f64).sqrt() as i64;
    distance <= radius
}

/// `AimSettingsFactory.ConvergeRatioOf`, extended to 1..20. Levels 1..10 keep
/// the target slope (0.06..0.87); 11..20 climb to the target `ProcessFrame`
/// ceiling of 0.98, so the aim never moves more than the measured error.
pub fn converge_ratio(level: i32) -> f64 {
    let level = if level <= 0 { 5 } else { level.clamp(1, 20) };
    if level <= 10 {
        0.06 + (level - 1) as f64 * 0.09
    } else {
        0.87 + (level - 10) as f64 * 0.011
    }
}

/// `AimEngine.ScoreTarget`, in image pixels relative to the crosshair.
///
/// The target clamps `ComputeAimPixel` into the detection box before scoring
/// (`AimEngine.cs:663-664`). Integer centre truncation and `hfix` can put the
/// point a fraction outside the box; the target always scores the clamped
/// point, so mirror that instead of scoring the raw one.
pub(super) fn score_target(
    box_: &YoloPrediction,
    part: i32,
    hfix: i32,
    pianyi: i32,
) -> f64 {
    let mut aim = aim_pixel(box_, part, hfix, pianyi);
    clamp_to_box(&mut aim, box_, pianyi);
    let (x, y) = aim;
    let (x, y) = (x.round_ties_even() as f64, y.round_ties_even() as f64);
    let mut score = x * x + y * y;
    if y > 0.0 {
        score += y * 6.0;
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bbox(left: f32, top: f32, right: f32, bottom: f32) -> YoloPrediction {
        YoloPrediction {
            label: 0,
            score: 0.9,
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn converge_levels_match_the_decompiled_range() {
        assert!((converge_ratio(1) - 0.06).abs() < 1e-9);
        assert!((converge_ratio(5) - 0.42).abs() < 1e-9);
        assert!((converge_ratio(10) - 0.87).abs() < 1e-9);
        assert!((converge_ratio(15) - 0.925).abs() < 1e-9);
        assert!((converge_ratio(20) - 0.98).abs() < 1e-9);
        assert!((converge_ratio(99) - 0.98).abs() < 1e-9);
        assert!((converge_ratio(0) - 0.42).abs() < 1e-9);
    }

    #[test]
    fn aim_point_uses_box_tenths_and_the_part_table() {
        let box_ = bbox(140.0, 100.0, 180.0, 200.0);
        let (x, y) = aim_pixel(&box_, 0, 0, 160);
        assert_eq!(x, 0.0);
        assert_eq!(y, -10.0); // centre 150 - pianyi 160
        let (_, y4) = aim_pixel(&box_, 4, 0, 160);
        assert!(y4 < y);
        let (x2, _) = aim_pixel(&box_, 0, 5, 160);
        assert_eq!(x2, 20.0); // 40 px box width / 10 * 5
    }

    #[test]
    fn the_shared_aim_point_anchors_the_head_and_clamps_the_body() {
        let box_ = bbox(140.0, 100.0, 180.0, 200.0);
        let (x, y) = aim_point(&box_, 4, 0, 320, Some((160.0, 10.0)));
        assert_eq!(x, 0.0);
        assert_eq!(y, 10.0 - 160.0);
        // 头框横向也接管；水平偏移仍按框宽/10 叠加。
        let (off_x, _) = aim_point(&box_, 4, 1, 320, Some((160.0, 10.0)));
        assert_eq!(off_x, 4.0);
        let body = aim_point(&box_, 4, 0, 320, None);
        assert!(body.1 >= -60.0 && body.1 <= 40.0);
        assert!(body.1 < aim_point(&box_, 0, 0, 320, None).1);
    }

    #[test]
    fn the_box_clamp_keeps_relative_coordinates() {
        let box_ = bbox(140.0, 100.0, 180.0, 200.0);
        let mut aim = (100.0, -100.0);
        clamp_to_box(&mut aim, &box_, 160);
        assert_eq!(aim, (20.0, -60.0));
    }

    #[test]
    fn target_score_clamps_the_aim_point_into_the_box() {
        // 奇数宽度让中心截断后 hfix=-5 把 x 推到框左缘外 0.5 px；
        // 目标 ScoreTarget 会先 ClampAimPixelToBox 再算分。
        let box_ = bbox(0.0, 100.0, 39.0, 200.0);
        let raw = aim_pixel(&box_, 0, -5, 160);
        let mut clamped = raw;
        clamp_to_box(&mut clamped, &box_, 160);
        assert_ne!(raw, clamped);
        let (x, y) = clamped;
        let (x, y) = (x.round_ties_even() as f64, y.round_ties_even() as f64);
        let expected = x * x + y * y + if y > 0.0 { y * 6.0 } else { 0.0 };
        assert_eq!(score_target(&box_, 0, -5, 160), expected);
    }

    #[test]
    fn fov_radius_is_half_of_image_times_percent() {
        let img = 320;
        assert!(within_fov((0.0, 79.0), img, 50));
        assert!(!within_fov((0.0, 81.0), img, 50));
        assert!(within_fov((80.0, 9.0), img, 50));
        assert!(within_fov((0.0, 159.0), img, 100));
    }

    #[test]
    fn edge_adjust_tracks_the_top_and_bottom_box_edges() {
        let top = bbox(150.0, 0.0, 170.0, 40.0);
        let mut aim = (0.0, -160.0);
        edge_adjust(&mut aim, &top, 320, 0, 160);
        assert!((aim.1 - (3.2 - 160.0)).abs() < 1e-4);
        let bottom = bbox(150.0, 280.0, 170.0, 319.0);
        let mut aim = (0.0, 160.0);
        edge_adjust(&mut aim, &bottom, 320, 5, 160);
        assert!(aim.1 > 0.0);
    }
}
