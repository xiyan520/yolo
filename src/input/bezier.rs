//! Port of `NebulaForgeX.Core.Aim.BezierEasing`.
//!
//! `AimCommandExecutor` 在 `KmBezierEnabled`（目标默认 true）时把每条 Move
//! 拆成 3..16 个样条子步，每条子步再按 `KmnetMs` 分配时间。这里复刻轨迹与
//! 分段；后端没有时长接口，所以由 `Input::move_aim_bezier` 按子步时间睡到
//! 绝对截止点来还原节奏（总时长取当前帧间隔，上限 20 ms）。
//! 目标默认值：强度 15、模式 4（随机）。

use rand::Rng;

pub(super) const DEFAULT_STRENGTH: i32 = 15;
pub(super) const DEFAULT_MODE: i32 = 4;

const BEZIER_SPEED_MULTIPLIER: f64 = 0.85;

#[derive(Clone, Copy)]
struct Profile {
    curve: i32,
    amp: f64,
    step_delta: i32,
    strength_mul: f64,
}

#[derive(Default)]
pub(super) struct BezierState {
    profile: Option<Profile>,
    holds_left: i32,
}

impl BezierState {
    fn next_profile(&mut self, rng: &mut impl Rng) -> Profile {
        if self.holds_left > 0 {
            self.holds_left -= 1;
            if let Some(profile) = self.profile {
                return profile;
            }
        }
        let profile = Profile {
            curve: 1 + rng.gen_range(0..3),
            amp: 0.7 + rng.gen::<f64>() * 0.75,
            step_delta: rng.gen_range(-2..=2),
            strength_mul: 0.85 + rng.gen::<f64>() * 0.3,
        };
        self.profile = Some(profile);
        self.holds_left = rng.gen_range(1..5) - 1;
        profile
    }

    /// `BezierEasing.BuildSteps`: returns `(dx, dy, ms)` sub-steps whose sum is
    /// exactly the requested move.
    pub(super) fn build_steps(
        &mut self,
        dx: i32,
        dy: i32,
        strength: i32,
        total_ms: i32,
        mode: i32,
    ) -> Vec<(i32, i32, i32)> {
        if dx == 0 && dy == 0 {
            return Vec::new();
        }
        let mut rng = rand::thread_rng();
        let total_ms = total_ms.max(1);
        let mut strength = clamp_strength(strength);
        if strength <= 2 {
            return vec![(dx, dy, total_ms)];
        }
        let mut mode = clamp_mode(mode);
        let mut step_delta = 0;
        let mut amp = 1.0;
        if mode == 4 {
            let profile = self.next_profile(&mut rng);
            mode = profile.curve;
            step_delta = profile.step_delta;
            amp = profile.amp;
            strength = clamp_strength((strength as f64 * profile.strength_mul).round() as i32);
        }
        if strength <= 2 {
            return vec![(dx, dy, total_ms)];
        }
        let steps = (compute_step_count(dx.abs(), dy.abs(), strength) + step_delta).clamp(2, 16);
        let timed = steps.max((total_ms as f64 / BEZIER_SPEED_MULTIPLIER).round() as i32);
        let (x1, y1, x2, y2) = control_points(dx, dy, strength, mode, amp, &mut rng);
        let mut points: Vec<(i32, i32)> = Vec::with_capacity(steps as usize);
        let (mut last_x, mut last_y) = (0i32, 0i32);
        for i in 1..=steps {
            let t = ease_in_out_cubic(i as f64 / steps as f64);
            let (x, y) = cubic(t, x1, y1, x2, y2, dx as f64, dy as f64);
            let (x, y) = (x.round() as i32, y.round() as i32);
            let (sx, sy) = (x - last_x, y - last_y);
            last_x = x;
            last_y = y;
            if sx != 0 || sy != 0 {
                points.push((sx, sy));
            }
        }
        if points.is_empty() {
            return vec![(dx, dy, timed)];
        }
        // Rounding can leave a remainder; add it to the last sub-step.
        let (sum_x, sum_y) = points
            .iter()
            .fold((0, 0), |(x, y), (sx, sy)| (x + sx, y + sy));
        if let Some(last) = points.last_mut() {
            last.0 += dx - sum_x;
            last.1 += dy - sum_y;
        }
        let distances: Vec<f64> = points
            .iter()
            .map(|(x, y)| (((x * x + y * y) as f64).sqrt()).max(0.5))
            .collect();
        let total_distance: f64 = distances.iter().sum();
        let count = points.len();
        let mut times = vec![0i32; count];
        let mut remaining = timed;
        for (index, distance) in distances.iter().enumerate() {
            let time = if index + 1 == count {
                remaining.max(1)
            } else {
                let share = (distance / total_distance * timed as f64).round() as i32;
                let share = share.max(1);
                let gaps = (count - 1 - index) as i32;
                share.min((remaining - gaps).max(1))
            };
            times[index] = time;
            remaining -= time;
        }
        points
            .into_iter()
            .zip(times)
            .map(|((x, y), ms)| (x, y, ms))
            .collect()
    }
}

fn clamp_strength(strength: i32) -> i32 {
    strength.clamp(0, 100)
}

fn clamp_mode(mode: i32) -> i32 {
    if (0..=4).contains(&mode) {
        mode
    } else {
        0
    }
}

/// `BezierEasing.ComputeStepCount`.
fn compute_step_count(abs_dx: i32, abs_dy: i32, strength: i32) -> i32 {
    let magnitude = ((abs_dx * abs_dx + abs_dy * abs_dy) as f64).sqrt();
    if magnitude <= 2.0 || strength <= 2 {
        return 1;
    }
    if magnitude <= 8.0 {
        return 2;
    }
    if magnitude <= 24.0 {
        return 3;
    }
    let strength = clamp_strength(strength);
    let diagonal = if abs_dx > 0 && abs_dy > 0 { 2 } else { 0 };
    (3 + ((magnitude - 24.0) / 12.0) as i32 + strength / 40 + diagonal).clamp(3, 16)
}

fn control_points(
    dx: i32,
    dy: i32,
    strength: i32,
    mode: i32,
    amp_multiplier: f64,
    rng: &mut impl Rng,
) -> (f64, f64, f64, f64) {
    let magnitude = ((dx * dx + dy * dy) as f64).sqrt();
    if magnitude < 1e-6 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let mut mode = clamp_mode(mode);
    let strength = clamp_strength(strength);
    let dir_x = dx as f64 / magnitude;
    let dir_y = -(dy as f64) / magnitude;
    if mode == 0 {
        mode = if magnitude < 24.0 { 1 } else { 2 };
    }
    let ratio = strength as f64 / 100.0;
    let factor = match mode {
        1 => 0.04 + ratio * 0.06,
        3 => 0.06 + ratio * 0.1,
        _ => 0.06 + ratio * 0.12,
    };
    let mut amp = magnitude * factor.min(0.18) * amp_multiplier.max(0.1);
    let sign = if rng.gen::<f64>() < 0.5 { -1.0 } else { 1.0 };
    amp *= 0.85 + rng.gen::<f64>() * 0.3;
    if mode == 3 {
        (
            dx as f64 * 0.3 + dir_y * amp * sign,
            dy as f64 * 0.3 + dir_x * amp * sign,
            dx as f64 * 0.7 + dir_y * amp * -sign * 0.85,
            dy as f64 * 0.7 + dir_x * amp * -sign * 0.85,
        )
    } else {
        (
            dx as f64 * 0.28 + dir_y * amp * sign,
            dy as f64 * 0.28 + dir_x * amp * sign,
            dx as f64 * 0.72 + dir_y * amp * sign * 0.45,
            dy as f64 * 0.72 + dir_x * amp * sign * 0.45,
        )
    }
}

fn ease_in_out_cubic(t: f64) -> f64 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        let n = -2.0 * t + 2.0;
        1.0 - n * n * n / 2.0
    }
}

fn cubic(t: f64, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64) -> (f64, f64) {
    let n = 1.0 - t;
    let n2 = n * n;
    let t2 = t * t;
    (
        n2 * n * 0.0 + 3.0 * n2 * t * x1 + 3.0 * n * t2 * x2 + t2 * t * x3,
        n2 * n * 0.0 + 3.0 * n2 * t * y1 + 3.0 * n * t2 * y2 + t2 * t * y3,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_count_matches_the_decompiled_curve() {
        assert_eq!(compute_step_count(0, 0, 15), 1);
        assert_eq!(compute_step_count(2, 0, 15), 1);
        assert_eq!(compute_step_count(3, 0, 15), 2);
        assert_eq!(compute_step_count(8, 0, 15), 2);
        assert_eq!(compute_step_count(9, 0, 15), 3);
        assert_eq!(compute_step_count(24, 0, 15), 3);
        assert_eq!(compute_step_count(40, 0, 15), 3 + 1);
        assert_eq!(compute_step_count(100, 80, 80), 3 + 8 + 2 + 2);
    }

    #[test]
    fn sub_steps_always_sum_to_the_requested_move() {
        for (dx, dy) in [(0, 0), (0, 7), (3, -3), (30, 0), (90, -40), (-120, 17)] {
            for mode in [0, 1, 4] {
                let mut state = BezierState::default();
                let steps = state.build_steps(dx, dy, 15, 10, mode);
                if dx == 0 && dy == 0 {
                    assert!(steps.is_empty());
                    continue;
                }
                let (x, y) = steps
                    .iter()
                    .fold((0, 0), |(x, y), (sx, sy, _)| (x + sx, y + sy));
                assert_eq!((x, y), (dx, dy), "move {dx},{dy} mode {mode}");
                assert!(!steps.is_empty() && steps.len() <= 16);
                assert!(steps.iter().all(|(_, _, ms)| *ms >= 1));
            }
        }
    }

    #[test]
    fn small_or_weak_moves_are_sent_in_one_piece() {
        let mut state = BezierState::default();
        assert_eq!(state.build_steps(0, 0, 15, 10, 4), Vec::new());
        assert_eq!(state.build_steps(3, 4, 2, 10, 4), vec![(3, 4, 10)]);
    }

    #[test]
    fn easing_hits_both_endpoints() {
        assert!((ease_in_out_cubic(0.0)).abs() < 1e-9);
        assert!((ease_in_out_cubic(1.0) - 1.0).abs() < 1e-9);
        let (x, y) = cubic(1.0, 1.0, 2.0, 3.0, 4.0, 10.0, 20.0);
        assert!((x - 10.0).abs() < 1e-9 && (y - 20.0).abs() < 1e-9);
    }
}
