//! Inference engine thread.
//!
//! Owns the capture / detector / overlay objects, polls hotkeys and publishes a
//! status snapshot for the GPUI window. Reloads itself when the UI switches
//! model or changes a setting that requires a new session.
//!
//! Split by stage: `driver` owns the loop state and scheduling, `pipeline`
//! capture + inference, `targeting` hotkey/lock resolution, `aim_plan` the
//! single aim plane shared by both output paths, `output` the mouse stages, and
//! `overlay` / `status` the two rendered surfaces.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use crate::aim::{distance_estimate, EdgeState, LockedTarget};
use crate::capture::{client_center, find_window, primary_size, Capture};
use crate::classes::{build as build_classes, ClassFilter};
use crate::config::Config;
use crate::detector::{Detector, YoloPrediction};
use crate::diagnose::diagnose;
use crate::input::{self, key_down, Input};
use crate::models::{ModelStore, ResolvedModel};
use crate::overlay::{parse_color, Overlay, OverlayBox, OverlayStyle};
use crate::predict::{BoxPredictor, PredictionMode};

/// 远处目标框小、分数低，检测会一帧闪一下。轨道至少连续存在这么久才进候选：
/// 用时间而不是帧数（176 fps 下 2 帧只有 11 ms，挡不住单帧误检）。
const TRACK_CONFIRM_MS: f32 = 40.0;

mod aim_plan;
mod control;
mod driver;
mod helpers;
mod hotkeys;
mod mouse;
mod output;
mod overlay;
mod pipeline;
mod reload;
mod runtime;
mod scene;
mod session;
mod session_settings;
mod shared;
mod start;
mod status;
mod targeting;

pub use shared::{CaptureSlot, Shared};
pub use start::start;

use control::*;
use helpers::*;
use runtime::{Anchor, Edge, Runtime};
pub(crate) use session::{downscale_bgra, scaled_capture_size_for};
use session::{open_session, Session};
