use super::*;
use rand::Rng;

/// ive-rs `最大步长`：单帧输出向量超过上限时按比例缩短；`0` = 不限。
pub fn limit_step(x: i32, y: i32, limit: i32) -> (i32, i32) {
    let limit = f64::from(limit.clamp(0, 400));
    let magnitude = (f64::from(x) * f64::from(x) + f64::from(y) * f64::from(y)).sqrt();
    if limit <= 0.0 || magnitude <= limit || magnitude <= f64::EPSILON {
        return (x, y);
    }
    let scale = limit / magnitude;
    (
        (f64::from(x) * scale).round_ties_even() as i32,
        (f64::from(y) * scale).round_ties_even() as i32,
    )
}

/// `ShapeXyPath` 的单帧位移上限。目标非宽通道固定 30、宽通道 120；ive-rs 的
/// `拉枪档位` 1..10 保持 30，11..20 线性升到 90（目标 `ShapeMove` 自己的向量
/// 上限），让高挡位在大幅拉枪时真正变快，而不只是把收敛比从 0.87 挪到 0.98。
pub fn pull_cap(level: i32) -> f64 {
    let level = if level <= 0 { 5 } else { level.clamp(1, 20) };
    if level <= 10 {
        30.0
    } else {
        30.0 + (level - 10) as f64 * 6.0
    }
}

/// `AimSettings.Humanize*`——原版 `MouseHumanizer` 的可调参数。
///
/// 默认值与 ive-rs 之前写死的常数一致（σ 20%、过冲 3%、上限 160px、抖动 0），
/// 所以不调就不会改变手感。
#[derive(Clone, Copy, Debug)]
pub struct HumanizeTuning {
    /// `HumanizeJitterTenthPx` 的十分之一像素量级；`0` 关闭。
    pub jitter_tenth_px: i32,
    /// `HumanizeTimingSigmaPct`：对数正态速度系数的 σ（0..40 → 0..0.4）。
    pub sigma_pct: i32,
    /// `HumanizeOvershootPct`：每帧触发一次 1~4% 过冲的概率（0..20）。
    pub overshoot_pct: i32,
    /// `HumanizeMaxStepPx`：形状阶段单帧向量上限；`0` = 不限。
    pub max_step_px: i32,
}

impl Default for HumanizeTuning {
    fn default() -> Self {
        Self { jitter_tenth_px: 0, sigma_pct: 20, overshoot_pct: 3, max_step_px: 160 }
    }
}

/// `AimEngine.ShapeMove` minus the KM/HID queue: dual-axis damping, vector
/// cap, optional `ShapeXyPath`, `MouseHumanizer`, then the 0.35 step floor.
pub fn shape_move(
    state: &mut EdgeState,
    mx: f64,
    my: f64,
    err_x: f64,
    err_y: f64,
    tuning: HumanizeTuning,
    curve: bool,
    humanize: bool,
    level: i32,
) -> (i32, i32) {
    let mut mx = mx;
    let mut my = my;
    if mx.abs() < 1e-6 && my.abs() < 1e-6 {
        return (0, 0);
    }
    if mx.abs() > 1e-6 && my.abs() > 1e-6 {
        my *= 0.92;
    }
    let mag = (mx * mx + my * my).sqrt();
    if mag > 90.0 {
        let scale = 90.0 / mag;
        mx *= scale;
        my *= scale;
    }
    if curve {
        shape_path(state, &mut mx, &mut my, err_x, err_y, level);
    }
    if humanize {
        humanizer(state, &mut mx, &mut my, err_x, err_y, tuning);
    }
    let mut out_x = mx.round_ties_even() as i32;
    let mut out_y = my.round_ties_even() as i32;
    if out_x == 0 && mx.abs() >= 0.35 {
        out_x = if mx > 0.0 { 1 } else { -1 };
    }
    if out_y == 0 && my.abs() >= 0.35 {
        out_y = if my > 0.0 { 1 } else { -1 };
    }
    (out_x, out_y)
}

/// `AimEngine.ShapeXyPath`: arc curvature, vertical lag, small angle noise,
/// and a final guard that never emits movement opposite to the error.
fn shape_path(
    state: &mut EdgeState,
    mx: &mut f64,
    my: &mut f64,
    err_x: f64,
    err_y: f64,
    level: i32,
) {
    if mx.abs() < 1e-6 || my.abs() < 1e-6 {
        state.path_active = false;
        state.path_y_lagged = *my;
        return;
    }
    if !state.path_active {
        state.path_active = true;
        state.path_arc_sign = if rand::random::<bool>() { 1.0 } else { -1.0 };
        state.path_y_lagged = *my;
    }
    let err = (err_x * err_x + err_y * err_y).sqrt();
    let mut mag = (*mx * *mx + *my * *my).sqrt();
    let limit = pull_cap(level);
    let mut cap = (err * 1.0).clamp(5.0, limit);
    if err > 80.0 {
        cap = (cap * 1.2).min(limit);
    }
    if err < 40.0 {
        cap *= 0.55 + 0.45 * (err / 40.0);
    }
    if mag > cap && mag > 1e-6 {
        let scale = cap / mag;
        *mx *= scale;
        *my *= scale;
        mag = cap;
    }
    let curvature = 0.06 * (err / 70.0).min(1.0);
    if mag > 1e-6 && curvature > 1e-6 {
        let perp_x = -*my / mag;
        let perp_y = *mx / mag;
        let arc = mag * curvature * state.path_arc_sign;
        *mx += perp_x * arc;
        *my += perp_y * arc;
    }
    state.path_y_lagged = state.path_y_lagged * 0.16 + *my * 0.84;
    *my = state.path_y_lagged;
    let mut rng = rand::thread_rng();
    state.path_angle_noise =
        state.path_angle_noise * 0.86 + (rng.gen::<f64>() * 2.0 - 1.0) * 0.008;
    let angle = state.path_angle_noise.clamp(-0.04, 0.04);
    if angle.abs() > 1e-6 {
        let (sin, cos) = angle.sin_cos();
        let x = *mx * cos - *my * sin;
        let y = *mx * sin + *my * cos;
        *mx = x;
        *my = y;
    }
    if *mx * err_x + *my * err_y < 0.0 {
        *mx = if err_x.abs() > 1.0 {
            (mx.abs().min(1.0)).copysign(err_x)
        } else {
            0.0
        };
        *my = if err_y.abs() > 1.0 {
            (my.abs().min(1.0)).copysign(err_y)
        } else {
            0.0
        };
    }
}

/// `AimEngine.MouseHumanizer.Apply`, with the decompiled defaults (timing
/// sigma 20%, 3% overshoot, no pause frames). `jitter_px` is converted to the
/// original tenth-pixel unit and capped at 2 px like the original.
fn humanizer(
    state: &mut EdgeState,
    mx: &mut f64,
    my: &mut f64,
    err_x: f64,
    err_y: f64,
    tuning: HumanizeTuning,
) {
    let err = (err_x * err_x + err_y * err_y).sqrt();
    if err <= 0.001 {
        return;
    }
    let mut rng = rand::thread_rng();
    if state.pause_left > 0 && err < 4.0 {
        state.pause_left -= 1;
        *mx = 0.0;
        *my = 0.0;
        return;
    }
    let sigma = f64::from(tuning.sigma_pct.clamp(0, 40)) / 100.0;
    if sigma > 0.0 {
        let factor = (gaussian(&mut rng) * sigma).exp().clamp(0.7, 1.35);
        *mx *= factor;
        *my *= factor;
    }
    let mag = (*mx * *mx + *my * *my).sqrt();
    if state.overshoot_left > 0 {
        *mx *= 0.55;
        *my *= 0.55;
        state.overshoot_left -= 1;
    } else if mag > 1e-6
        && err > 120.0
        && rng.gen::<f64>() < f64::from(tuning.overshoot_pct.clamp(0, 20)) / 100.0
    {
        let factor = 1.01 + rng.gen::<f64>() * 0.03;
        *mx *= factor;
        *my *= factor;
        state.overshoot_left = 1;
    }
    let cap = f64::from(tuning.max_step_px.clamp(0, 200));
    let mag = (*mx * *mx + *my * *my).sqrt();
    if cap > 0.0 && mag > cap {
        let scale = cap / mag;
        *mx *= scale;
        *my *= scale;
    }
    let tenths = (tuning.jitter_tenth_px.max(0) * 10).clamp(0, 20);
    if tenths > 0 && err < 14.0 {
        let amp = tenths as f64 / 10.0;
        *mx += (rng.gen::<f64>() * 2.0 - 1.0) * amp;
        *my += (rng.gen::<f64>() * 2.0 - 1.0) * amp;
    }
}

fn gaussian(rng: &mut impl Rng) -> f64 {
    let u = 1.0 - rng.gen::<f64>();
    let v = rng.gen::<f64>();
    (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn humanize_tuning_is_honoured() {
        // 全部关掉：不加抖动、不过冲、不封顶，输出就是缩放后的 counts。
        let off = HumanizeTuning { jitter_tenth_px: 0, sigma_pct: 0, overshoot_pct: 0, max_step_px: 0 };
        let mut state = EdgeState::default();
        assert_eq!(shape_move(&mut state, 40.0, 0.0, 40.0, 0.0, off, false, true, 5), (40, 0));

        // 上限 10 px：40 → 10。
        let capped = HumanizeTuning { max_step_px: 10, ..off };
        let mut state = EdgeState::default();
        let (x, y) = shape_move(&mut state, 40.0, 0.0, 40.0, 0.0, capped, false, true, 5);
        assert_eq!((x, y), (10, 0));

        // 默认值必须复现改动前写死的常数：σ20% / 3% / 160px。
        assert_eq!(HumanizeTuning::default().sigma_pct, 20);
        assert_eq!(HumanizeTuning::default().overshoot_pct, 3);
        assert_eq!(HumanizeTuning::default().max_step_px, 160);
    }

    #[test]
    fn shaping_damps_the_minor_axis_and_caps_the_vector() {
        let mut state = EdgeState::default();
        let (x, y) = shape_move(&mut state, 100.0, 100.0, 0.0, 0.0, HumanizeTuning::default(), false, false, 5);
        assert!(x.abs() <= 90 && y.abs() <= 90);
        assert!(y.abs() < x.abs());
    }

    #[test]
    fn the_shape_step_floor_is_point_three_five() {
        let mut state = EdgeState::default();
        assert_eq!(shape_move(&mut state, 0.4, -0.4, 0.0, 0.0, HumanizeTuning::default(), false, false, 5), (1, -1));
        assert_eq!(shape_move(&mut state, 0.2, -0.2, 0.0, 0.0, HumanizeTuning::default(), false, false, 5), (0, 0));
    }

    #[test]
    fn high_gears_raise_the_long_flick_cap() {
        assert_eq!(pull_cap(1), 30.0);
        assert_eq!(pull_cap(10), 30.0);
        assert_eq!(pull_cap(15), 60.0);
        assert_eq!(pull_cap(20), 90.0);
        let step = |level| {
            let mut state = EdgeState::default();
            shape_move(&mut state, 100.0, 100.0, 100.0, 100.0, HumanizeTuning::default(), true, false, level)
        };
        let (slow, _) = step(5);
        let (fast, _) = step(20);
        assert!(fast.abs() > slow.abs() * 2, "slow {slow} fast {fast}");
    }

    #[test]
    fn max_step_scales_the_vector_without_changing_direction() {
        assert_eq!(limit_step(0, 10, 0), (0, 10));
        assert_eq!(limit_step(0, 10, 4), (0, 4));
        assert_eq!(limit_step(6, 8, 5), (3, 4));
        assert_eq!(limit_step(3, 4, 10), (3, 4));
    }
}
