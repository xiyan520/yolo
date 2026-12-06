//! Track association, robust velocity estimation and overlay prediction.
//!
//! The previous tracker estimated velocity with one constant-velocity Kalman
//! filter per axis and gated the lead with a per-**frame** confidence ramp. At
//! 176 fps the ramp saturated in ~17 ms, and box jitter of 1–2 px translates to
//! 0.2–0.4 px/ms, so a static target routinely produced 20–40 px of lead (the
//! `[aim]` log showed `速度(-0.76,+0.08) · 提前(-34.1,+3.8)` on a box that barely
//! moved) and the lock churned between candidates.
//!
//! This module replaces the velocity estimate with a **time-window linear fit**
//! over the last ~180 ms of box centres, with more weight on recent samples.
//! Capture timestamps keep inference jitter out of the fit. A robust second
//! pass drops association outliers, and the lead is
//! only trusted when the fitted displacement is clearly above the residual
//! noise. Position/size smoothing uses time-constant exponential filters, and
//! stationary targets report exactly zero velocity.
//!
//! Aiming no longer reads this geometry or the velocity: it uses the current
//! frame's raw detection plus a fixed `ConvergeRatio`. The tracked/led boxes
//! here drive the overlay, association, and the static/moving decision; the
//! gated velocity, frame counts and stable track ids stay public for those.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

use crate::detector::YoloPrediction;

/// `预测强度` full scale: 100 % keeps the drawn box 100 ms ahead.
const LEAD_MS_FULL_SCALE: f64 = 100.0;
/// Tracks not seen for this long are dropped.
const STALE_MS: f64 = 500.0;
/// Consecutive frames a track may coast without a detection.
const MAX_MISSES: u32 = 12;
/// Wall-clock coasting window for a track that is no longer detected.
const TRACK_COAST_MS: f64 = 250.0;

/// Velocity fit window. Long enough that 1–2 px of box jitter cannot fake a
/// slope, short enough that a direction change is visible within a few frames.
const VEL_WINDOW_MS: f64 = 180.0;
const VEL_HALF_LIFE_MS: f64 = 20.0;
const VEL_MAX_SAMPLES: usize = 64;
const VEL_MIN_SAMPLES: usize = 3;
const VEL_MIN_SPAN_MS: f64 = 25.0;
/// Position / size smoothing time constants (ms).
const CENTRE_TAU_MS: f64 = 24.0;
const SIZE_TAU_MS: f64 = 55.0;
/// Time constant of the confidence EMA (ms).
const CONF_TAU_MS: f64 = 35.0;
/// Lower bound before confidence weighting and the size-dependent output gate.
const VEL_DEADBAND: f64 = 0.025;
/// Physical velocity ceiling as a fraction of the box size per ms.
const VEL_RATIO: f64 = 0.03;
/// Association gate: overlap or centre distance relative to the box scale.
const IOU_GATE: f64 = 0.15;
const DIST_GATE: f64 = 0.9;
/// The drawn box may lead the filtered position by at most this fraction of the
/// box's short side.
const LEAD_CAP_RATIO: f64 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PredictionMode {
    Off,
    Conservative,
    #[default]
    Balanced,
    Aggressive,
}

impl PredictionMode {
    pub fn from_raw(value: i32) -> Self {
        match value {
            0 => PredictionMode::Off,
            1 => PredictionMode::Conservative,
            2 => PredictionMode::Balanced,
            3 => PredictionMode::Aggressive,
            // `SetBalancedMode` is what the original installs by default.
            _ => PredictionMode::Balanced,
        }
    }

    fn params(self) -> (f64, f64) {
        // (strength 0..1 → 0..100 ms of lead, base alpha)
        match self {
            PredictionMode::Off => (0.0, 0.5),
            PredictionMode::Conservative => (0.2, 0.6),
            PredictionMode::Balanced => (0.5, 0.8),
            PredictionMode::Aggressive => (0.8, 0.95),
        }
    }
}


mod fit;
mod predictor;
mod scene_motion;
mod smoothing;
mod track;

pub use predictor::BoxPredictor;
pub(crate) use scene_motion::SceneMotion;
pub use smoothing::SmoothedBox;
