use super::*;

pub(super) fn damp_aim(error: f32, deadzone: f32) -> f32 {
    // 半个像素用于软化死区边缘，到两倍死区时恢复全速。
    ((error - deadzone) / deadzone.max(0.5)).clamp(0.0, 1.0)
}

pub(super) fn clamp_step(value: f32, limit: i32) -> f32 {
    if limit <= 0 {
        value
    } else {
        value.clamp(-(limit as f32), limit as f32)
    }
}

/// Pixel delta from the aim point to the capture centre.
pub(super) fn delta_to_point(point: (f32, f32), img_size: usize) -> (f32, f32) {
    let centre = img_size as f32 * 0.5;
    (point.0 - centre, point.1 - centre)
}

/// 是否保留这个检测框：所有类别统一按 `置信度` × 短边折扣。
///
/// 远处目标在 320 输入里只有十几像素，分数天然比近处低。阈值按短边连续
/// 折扣（≥64px 1.0，24–64 0.70–1.0，12–24 0.55–0.70，<12 0.55），先把
/// 候选交给跟踪器；轨道确认（弱检测/极小框多等）和类别开关负责挡掉
/// 一帧闪过的误检。头部类别不再单独放宽——头框特判删掉后那只会放进
/// 更多弱头框，让锁定在它们之间跳。
pub(super) fn keep_prediction(p: &YoloPrediction, confidence: f32, img_size: usize) -> bool {
    let short = p.width().min(p.height()).max(0.0);
    let size = img_size as f32;
    let (width, height) = (p.width().max(0.0), p.height().max(0.0));
    // 场景误检常见形态：极宽/极扁、小于最小人体尺寸、或整屏未贴边的巨框。
    // 真实贴脸目标会被画面边缘裁切，所以“完全在画面内的大框”不可能是人。
    let inside = p.left > 1.0 && p.right < size - 1.5 && p.top > 1.0 && p.bottom < size - 1.5;
    let plausible = height >= 6.0
        && width <= height * 2.5
        && !(width >= size * 0.9 && height >= size * 0.9 && inside);
    plausible && p.score >= confidence * super::helpers::confidence_scale(short)
}

/// Does this head box belong to that body box?
///
/// A head is only accepted when it really can be that body's head: horizontally
/// inside the body box, vertically at or above its upper part, and visibly smaller
/// than the body. The upper limit allows the head to stick out above the body box:
/// at 20 m+ the body box often covers only the visible upper body and the head
/// detection sits above its top edge. Without that allowance the head box is
/// dropped, the aim point falls back to the part offset, and the shot lands on the
/// chest. `select_target` and `head_of` share this rule so a head box is never
/// swallowed as a candidate without also being usable as an aim point.
pub(super) fn head_belongs_to(head: &YoloPrediction, body: &YoloPrediction) -> bool {
    let (hx, hy) = head.center();
    let body_height = body.height().max(1.0);
    let body_width = body.width().max(1.0);
    let head_height = head.height().max(1.0);
    let margin_x = body_width * 0.15;
    hx >= body.left - margin_x
        && hx <= body.right + margin_x
        && hy >= body.top - head_height
        && hy <= body.top + body_height * 0.6
        && head_height <= body_height * 0.6
        && head.width().max(1.0) <= body_width * 0.9
}


/// 把瞄准点收进采集窗口。贴脸时检测框会伸出画面，部位偏移算出来的点可能落在
/// 窗口外——那个位置根本不可见，但**不能因此不瞄**：贴墙/贴脸的目标会突然完全
/// 失去吸附。收到最近的可见点，既保留吸附又不会算出荒谬角度。
pub(super) fn clamp_to_capture(point: (f32, f32), img_size: usize) -> (f32, f32) {
    let max = (img_size as f32 - 1.0).max(0.0);
    (point.0.clamp(0.0, max), point.1.clamp(0.0, max))
}

/// 跟随控制器：把「这一帧的瞄准点」平滑地拉向目标的部位点。
///
pub(super) fn follow_point(
    rt: &mut Runtime,
    raw: (f32, f32),
    box_short: f32,
    img_size: usize,
    moving: bool,
    dt_ms: f32,
) -> (f32, f32) {
    let (dx, dy) = delta_to_point(raw, img_size);
    let approach = (dx.hypot(dy) / (0.75 * box_short.max(12.0))).min(1.0);
    let close_alpha = 1.0 - (-dt_ms / 12.0).exp();
    let alpha = if moving {
        1.0
    } else {
        close_alpha + (1.0 - close_alpha) * approach
    };
    let point = rt.follow_point.map_or(raw, |previous| {
        // 准星已经越到瞄准点的另一侧时，继续按旧位置做阻尼会让准星先
        // 多走一段再回头（静止靶拉枪的卡顿/回摆）。这一轴直接贴到新的
        // 量测，让修正当帧反向。
        //
        // 另一个同源情况：目标已经贴近准星（raw 进入近带），而滤波点
        // 还停在更外侧。此时再平滑会把准星继续往外推，造成最后一小段
        // 冲过头；同样贴到量测。正常接近（滤波点在准星与 raw 之间）
        // 仍走原来的阻尼。
        let (previous_dx, previous_dy) = delta_to_point(previous, img_size);
        let near_band = (0.25 * box_short).clamp(6.0, 24.0);
        let snap_x = dx * previous_dx <= 0.0
            || (dx.abs() <= near_band && previous_dx.abs() > dx.abs());
        let snap_y = dy * previous_dy <= 0.0
            || (dy.abs() <= near_band && previous_dy.abs() > dy.abs());
        (
            if snap_x {
                raw.0
            } else {
                previous.0 + (raw.0 - previous.0) * alpha
            },
            if snap_y {
                raw.1
            } else {
                previous.1 + (raw.1 - previous.1) * alpha
            },
        )
    });
    rt.follow_point = Some(point);
    point
}

/// Round to the nearest count and carry the signed rounding error to the next
/// frame. Apply the step ceiling to the emitted counts as well.
pub(super) fn apply_carry(
    carry: &mut (f32, f32),
    mx: f32,
    my: f32,
    limit: i32,
) -> (i32, i32) {
    let total_x = carry.0 + clamp_step(mx, limit);
    let total_y = carry.1 + clamp_step(my, limit);
    let out_x = if mx == 0.0 { 0.0 } else { clamp_step(total_x.round(), limit) };
    let out_y = if my == 0.0 { 0.0 } else { clamp_step(total_y.round(), limit) };
    *carry = (total_x - out_x, total_y - out_y);
    (out_x as i32, out_y as i32)
}

mod gain;

pub(crate) use gain::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_steps_accumulate_and_respect_the_limit() {
        let mut carry = (0.0, 0.0);
        let steps: Vec<_> = (0..4)
            .map(|_| apply_carry(&mut carry, 0.375, -0.375, 0))
            .collect();
        assert_eq!(steps, [(0, 0), (1, -1), (0, 0), (1, -1)]);
        let (x, y) = apply_carry(&mut carry, -125.0, 80.0, 40);
        assert_eq!((x, y), (-40, 40));
        assert_eq!(carry, (-0.5, 0.5));
        let (x, y) = apply_carry(&mut carry, 125.0, -80.0, 40);
        assert_eq!((x, y), (40, -40));
    }

    #[test]
    fn first_fractional_count_is_emitted_without_waiting_for_a_second_frame() {
        let mut carry = (0.0, 0.0);
        assert_eq!(apply_carry(&mut carry, -0.6, 0.6, 0), (-1, 1));
        assert!((carry.0 - 0.4).abs() < 1e-6);
        assert!((carry.1 + 0.4).abs() < 1e-6);
        assert_eq!(apply_carry(&mut (-0.5, 0.5), 0.0, 0.0, 0), (0, 0));
    }

    #[test]
    fn crossing_the_crosshair_snaps_instead_of_carrying_through() {
        let mut rt = Runtime::from_config(&Config::default());
        // 上一帧的跟随点在准星右侧 30px，新量测已经到左侧 20px。
        rt.follow_point = Some((190.0, 160.0));
        let point = follow_point(&mut rt, (140.0, 160.0), 48.0, 320, false, 8.0);
        assert_eq!(point, (140.0, 160.0));
    }

    #[test]
    fn non_crossing_static_approach_still_uses_the_damping() {
        let mut rt = Runtime::from_config(&Config::default());
        // 滤波点在 30px、raw 在 20px：仍在阻尼带内，点应落在两者之间。
        rt.follow_point = Some((190.0, 160.0));
        let point = follow_point(&mut rt, (180.0, 160.0), 48.0, 320, false, 8.0);
        assert!(point.0 > 180.0 && point.0 < 190.0, "point {point:?}");
    }

    #[test]
    fn near_target_does_not_keep_the_stale_far_filtered_point() {
        let mut rt = Runtime::from_config(&Config::default());
        // raw 已经到 6px，滤波点还停在 30px：不贴回去就会在最后一小段冲过头。
        rt.follow_point = Some((190.0, 160.0));
        let point = follow_point(&mut rt, (166.0, 160.0), 48.0, 320, false, 8.0);
        assert_eq!(point.0, 166.0);
    }

    fn static_flick_errors(response: f32) -> Vec<f32> {
        let cfg = Config { aim_deadzone: 2, speed_x: 1740, ..Config::default() };
        let mut rt = Runtime::from_config(&cfg);
        let (crosshair, img, box_short, dt) = (160.0f32, 320usize, 48.0f32, 8.0f32);
        let (target, mut camera) = (260.0f32, 0.0f32);
        let mut errors = Vec::new();
        for _ in 0..12 {
            let raw = (target - camera, crosshair);
            let point = follow_point(&mut rt, raw, box_short, img, false, dt);
            let (out, _) = screen_delta(
                &cfg,
                img,
                img,
                AimCorrection {
                    delta: delta_to_point(point, img),
                    moving: false,
                },
            );
            let (step, _) = apply_carry(&mut rt.move_carry, out, 0.0, 0);
            camera += step as f32 * response;
            errors.push(target - camera - crosshair);
        }
        errors
    }

    #[test]
    fn static_flick_settles_without_a_stutter() {
        for response in [0.8, 1.0] {
            let errors = static_flick_errors(response);
            let crossings = errors
                .windows(2)
                .filter(|pair| pair[0] * pair[1] < 0.0)
                .count();
            assert!(crossings <= 1, "response {response}: {errors:?}");
            assert!(
                errors.last().is_some_and(|error| error.abs() <= 2.0),
                "response {response}: {errors:?}"
            );
        }
    }
}
