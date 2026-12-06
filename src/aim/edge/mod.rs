//! Port of `NebulaForgeX.Core.Aim.AimEngine` (the `edge_final_novid` client).
//!
//! Only the live chain is ported: sticky target selection, part aim point,
//! convergence + pull shaping, and the mouse humanizer. The original's
//! `Fov()` conversion is dead code (never called from `ProcessFrame`), so this
//! mode deliberately emits pixel-derived counts instead of HFOV/speed counts.
//!
//! State mirrors `AimState`; selection constants match the decompiled build:
//! 96 px sticky leash, 8-frame loss, 1.75x score tolerance.

use crate::detector::YoloPrediction;

mod point;
mod select;
mod shape;

pub use point::{aim_point, converge_ratio, within_fov};
pub use shape::{limit_step, pull_cap, shape_move, HumanizeTuning};

#[derive(Default)]
pub struct EdgeState {
    pub(super) has_lock: bool,
    pub(super) last_index: Option<usize>,
    pub(super) last_center: (f32, f32),
    pub(super) last_frame: u64,
    pub(super) empty_frames: u8,
    pub(super) prev_aim_down: bool,
    pub(super) path_active: bool,
    pub(super) path_arc_sign: f64,

    pub(super) path_y_lagged: f64,
    pub(super) path_angle_noise: f64,
    pub(super) overshoot_left: i32,
    pub(super) pause_left: i32,
}

impl EdgeState {
    /// `AimState.ResetTargetLock`.
    pub fn reset_lock(&mut self) {
        self.has_lock = false;
        self.last_index = None;
        self.last_center = (0.0, 0.0);
        self.last_frame = 0;
        self.empty_frames = 0;
        self.prev_aim_down = false;
    }

    /// `AimState.ResetTrajectory`.
    pub fn reset_trajectory(&mut self) {
        self.path_active = false;
        self.path_y_lagged = 0.0;
        self.path_angle_noise = 0.0;
    }

    pub fn on_aim_released(&mut self) {
        self.prev_aim_down = false;
        self.reset_trajectory();
    }

    /// `AimState.BeginSoftPull`: the original also arms a pull ramp, but the
    /// ramp is dead code in this build; only the arc sign is observable.
    pub fn begin_soft_pull(&mut self) {
        self.path_active = false;
        self.path_angle_noise = 0.0;
        self.path_arc_sign = if rand::random::<bool>() { 1.0 } else { -1.0 };
    }

    pub fn adopt(&mut self, index: usize, box_: &YoloPrediction, frame_id: u64) {
        self.has_lock = true;
        self.last_index = Some(index);
        self.last_center = box_.center();
        self.last_frame = frame_id;
        self.empty_frames = 0;
    }

    /// `InferenceLoop` keeps the previous boxes for two frames before it
    /// resets the lock; `ProcessFrame` itself resets on an empty list, but it
    /// is only called when the detector returned something.
    pub fn note_empty_frame(&mut self) -> bool {
        self.empty_frames = self.empty_frames.saturating_add(1);
        if self.empty_frames >= 3 {
            self.reset_lock();
            true
        } else {
            false
        }
    }

    pub fn selected_key(&self) -> Option<u64> {
        self.last_index.map(|index| index as u64)
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.last_index
    }

    /// Keeps the sticky leash in the current screen frame when the camera pans.
    /// The tracker already translates its own history by the same background
    /// shift; without this the lock centre stays in the previous frame and a
    /// pan makes the 96 px leash miss its own target.
    pub fn translate(&mut self, dx: f32, dy: f32) {
        if self.has_lock {
            self.last_center.0 += dx;
            self.last_center.1 += dy;
        }
    }

    pub fn prev_aim_down(&self) -> bool {
        self.prev_aim_down
    }

    pub fn set_prev_aim_down(&mut self, down: bool) {
        self.prev_aim_down = down;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_shift_moves_the_sticky_centre_only_while_locked() {
        let mut state = EdgeState::default();
        state.has_lock = true;
        state.last_center = (10.0, 20.0);
        state.translate(3.0, -4.0);
        assert_eq!(state.last_center, (13.0, 16.0));

        state.has_lock = false;
        state.translate(-3.0, 4.0);
        assert_eq!(state.last_center, (13.0, 16.0));
    }
}
