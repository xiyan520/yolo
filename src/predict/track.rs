use super::*;

use super::fit::{fit_velocity, Sample};
use super::smoothing::Smooth;

pub(super) struct Track {
    pub(super) label: i32,
    pub(super) cx: Smooth,
    pub(super) cy: Smooth,
    pub(super) width: Smooth,
    pub(super) height: Smooth,
    /// Timestamped box centres used by the velocity fit.
    pub(super) history: VecDeque<Sample>,
    /// Raw fitted velocity (px/ms), already capped and dead-banded.
    pub(super) velocity: (f64, f64),
    /// 0..1 confidence that the fitted velocity is real motion, not box jitter.
    pub(super) confidence: f64,
    /// Frames the track has been updated with a detection.
    pub(super) hits: u32,
    /// Consecutive frames without a detection (coasting).
    pub(super) misses: u32,
    pub(super) last_seen: Instant,
    /// Timestamp of the first sample (ms since predictor start), for the
    /// time-based candidate confirmation.
    pub(super) first_t: f64,
    /// Timestamp of the last sample (ms since predictor start).
    pub(super) last_t: f64,
    /// Last box handed to the overlay, for the smoothing step.
    pub(super) output: Option<SmoothedBox>,
}

impl Track {
    pub(super) fn new(label: i32, raw: &SmoothedBox, now_t: f64, now: Instant) -> Self {
        let (cx, cy) = raw.center();
        let mut history = VecDeque::with_capacity(VEL_MAX_SAMPLES);
        history.push_back(Sample {
            t: now_t,
            x: cx,
            y: cy,
        });
        Self {
            label,
            cx: Smooth::new(cx),
            cy: Smooth::new(cy),
            width: Smooth::new(raw.width.max(1.0)),
            height: Smooth::new(raw.height.max(1.0)),
            history,
            velocity: (0.0, 0.0),
            confidence: 0.0,
            hits: 1,
            misses: 0,
            last_seen: now,
            first_t: now_t,
            last_t: now_t,
            output: None,
        }
    }

    pub(super) fn box_now(&self) -> SmoothedBox {
        let width = self.width.value.max(1.0);
        let height = self.height.value.max(1.0);
        SmoothedBox {
            left: self.cx.value - width * 0.5,
            top: self.cy.value - height * 0.5,
            width,
            height,
        }
    }

    /// Move past observations into the current frame before fitting velocity.
    pub(super) fn translate(&mut self, dx: f64, dy: f64) {
        self.cx.value += dx;
        self.cy.value += dy;
        for sample in &mut self.history {
            sample.x += dx;
            sample.y += dy;
        }
        if let Some(previous) = &mut self.output {
            previous.left += dx;
            previous.top += dy;
        }
    }

    /// Confidence-weighted velocity. A static target's fit never clears the
    /// significance gate, so this is exactly zero and no lead is produced.
    pub(super) fn steady_velocity(&self) -> (f64, f64) {
        (
            self.velocity.0 * self.confidence,
            self.velocity.1 * self.confidence,
        )
    }

    /// Box extrapolated from the last sample to `now_t`. Used for association
    /// and the overlay; aiming uses the raw detection of the current frame.
    pub(super) fn predicted_box(&self, now_t: f64) -> SmoothedBox {
        let mut box_ = self.box_now();
        let (vx, vy) = self.steady_velocity();
        let dt = (now_t - self.last_t).clamp(0.0, 100.0);
        // Association starts from the filtered box, which lags moving samples.
        // Bound the correction so a bad velocity cannot drag the gate far away.
        let (lag_x, lag_y) = clamp_lead(
            vx * CENTRE_TAU_MS,
            vy * CENTRE_TAU_MS,
            box_.width,
            box_.height,
        );
        box_.left += lag_x + vx * dt;
        box_.top += lag_y + vy * dt;
        box_
    }

    pub(super) fn update(&mut self, raw: &SmoothedBox, now_t: f64, now: Instant) {
        let (mx, my) = raw.center();
        let gap = now_t - self.last_t;
        let dt = gap.clamp(0.0, 100.0);

        // Reappearing after occlusion (or after a long detector gap) is a new
        // measurement, not a trajectory: snap and start the velocity fit over.
        if self.misses >= 2 || gap > VEL_WINDOW_MS {
            self.cx.snap(mx);
            self.cy.snap(my);
            self.width.snap(raw.width.max(1.0));
            self.height.snap(raw.height.max(1.0));
            self.history.clear();
            self.confidence = 0.0;
            self.velocity = (0.0, 0.0);
        } else {
            self.cx.update(mx, dt, CENTRE_TAU_MS);
            self.cy.update(my, dt, CENTRE_TAU_MS);
            self.width.update(raw.width.max(1.0), dt, SIZE_TAU_MS);
            self.height.update(raw.height.max(1.0), dt, SIZE_TAU_MS);
        }

        self.history.push_back(Sample {
            t: now_t,
            x: mx,
            y: my,
        });
        while self.history.len() > VEL_MAX_SAMPLES
            || (self.history.len() > 1 && now_t - self.history.front().unwrap().t > VEL_WINDOW_MS)
        {
            self.history.pop_front();
        }

        let fit = fit_velocity(&self.history);
        let (target_confidence, mut vx, mut vy) = match fit {
            Some(fit) => {
                let speed = fit.vx.hypot(fit.vy);
                let moved = speed * fit.span;
                let noise = (2.0 * fit.resid + 1.0).max(1.0);
                let confidence = ((moved - noise) / (noise + 4.0)).clamp(0.0, 1.0);
                (confidence, fit.vx, fit.vy)
            }
            None => (0.0, 0.0, 0.0),
        };

        // Confidence follows the fit quality with a time constant, so a single
        // noisy window cannot switch the lead on for one frame.
        let alpha = if dt > 0.0 {
            1.0 - (-dt / CONF_TAU_MS).exp()
        } else {
            1.0
        };
        self.confidence += (target_confidence - self.confidence) * alpha;

        let width = self.width.value.max(1.0);
        let height = self.height.value.max(1.0);
        let cap = width.max(height) * VEL_RATIO;
        let speed = vx.hypot(vy);
        if speed > cap && speed > f64::EPSILON {
            let scale = cap / speed;
            vx *= scale;
            vy *= scale;
        }
        if vx.hypot(vy) < VEL_DEADBAND {
            vx = 0.0;
            vy = 0.0;
        }
        self.velocity = (vx, vy);

        self.hits += 1;
        self.misses = 0;
        self.last_seen = now;
        self.last_t = now_t;
    }

    /// Association cost against a measurement, or `None` outside the gate.
    pub(super) fn cost(&self, raw: &SmoothedBox, now_t: f64) -> Option<f64> {
        let current = self.predicted_box(now_t);
        let iou = current.iou(raw);
        let (cx, cy) = current.center();
        let (rx, ry) = raw.center();
        let distance = ((cx - rx).powi(2) + (cy - ry).powi(2)).sqrt();
        let scale =
            ((current.width + current.height + raw.width + raw.height) * 0.25).max(1.0);
        if iou < IOU_GATE && distance > scale * DIST_GATE {
            return None;
        }
        // A similar silhouette helps disambiguate overlapping tracks.
        let width_match = current.width.min(raw.width) / current.width.max(raw.width);
        let height_match = current.height.min(raw.height) / current.height.max(raw.height);
        let shape_penalty = 1.0 - width_match.min(height_match);
        Some(1.0 - iou + 0.2 * (distance / (scale * 2.0)).min(1.0) + 0.15 * shape_penalty)
    }

    /// `box_now` extrapolated by `lead_ms` along the confidence-weighted
    /// velocity, capped to a fraction of the box so a wrong velocity cannot
    /// fling the drawn box away.
    pub(super) fn lead(&self, lead_ms: f64) -> SmoothedBox {
        let mut box_ = self.box_now();
        let (vx, vy) = self.steady_velocity();
        let (dx, dy) = clamp_lead(vx * lead_ms, vy * lead_ms, box_.width, box_.height);
        box_.left += dx;
        box_.top += dy;
        box_
    }

    /// Eases the drawn box towards the prediction. `base_alpha` is `平滑度`;
    /// a large jump (flick, or the same track re-acquired after a gap) raises it
    /// so the box does not lag behind a real move.
    pub(super) fn smooth(&mut self, target: SmoothedBox, base_alpha: f64) -> SmoothedBox {
        let out = match self.output {
            None => target,
            Some(previous) => {
                let dx = target.left - previous.left;
                let dy = target.top - previous.top;
                let distance = (dx * dx + dy * dy).sqrt();
                let mut alpha = base_alpha;
                if distance > 5.0 {
                    alpha = (base_alpha + distance / 100.0 * 0.2).min(1.0);
                }
                if self.hits <= 2 {
                    // First frames of a new track: snap instead of easing in
                    // from wherever the previous box was.
                    alpha = 1.0;
                }
                SmoothedBox {
                    left: previous.left + dx * alpha,
                    top: previous.top + dy * alpha,
                    width: previous.width + (target.width - previous.width) * alpha,
                    height: previous.height + (target.height - previous.height) * alpha,
                }
            }
        };
        self.output = Some(out);
        out
    }
}

/// Caps a lead vector to `LEAD_CAP_RATIO` of the box's short side.
pub fn clamp_lead(dx: f64, dy: f64, width: f64, height: f64) -> (f64, f64) {
    let cap = width.min(height).max(1.0) * LEAD_CAP_RATIO;
    let distance = (dx * dx + dy * dy).sqrt();
    if distance <= cap || distance <= f64::EPSILON {
        return (dx, dy);
    }
    let scale = cap / distance;
    (dx * scale, dy * scale)
}

