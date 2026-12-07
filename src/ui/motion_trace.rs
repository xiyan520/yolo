//! Opt-in reporting of app-side animation render intervals and paint time.
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct FrameTrace {
    enabled: bool,
    begin: Option<Instant>,
    intervals: Vec<f64>,
    paints: Vec<f64>,
}

impl FrameTrace {
    pub(super) fn from_env() -> Self {
        Self {
            enabled: std::env::var_os("IVE_UI_MOTION_TRACE").is_some(),
            ..Self::default()
        }
    }

    pub(super) fn begin(&mut self, now: Instant, requested: bool) {
        if !self.enabled {
            return;
        }
        if requested {
            if let Some(start) = self.begin {
                let dt = now.duration_since(start);
                self.intervals.push(milliseconds(dt));
            }
        } else if !self.intervals.is_empty() {
            self.report();
        }
        self.begin = Some(now);
    }

    pub(super) fn paint(&mut self, now: Instant, requested: bool) {
        if self.enabled && requested {
            if let Some(start) = self.begin {
                self.paints.push(milliseconds(now.duration_since(start)));
            }
            if self.intervals.len() >= 600 {
                self.report();
            }
        }
    }

    fn report(&mut self) {
        if self.intervals.is_empty() {
            return;
        }
        let count = self.intervals.len();
        let over = self.intervals.iter().filter(|&&ms| ms > 20.0).count();
        let (p50, p95, peak) = summary(&mut self.intervals);
        let (paint_p50, paint_p95, paint_peak) = summary(&mut self.paints);
        crate::logln!("[motion] frames={count} interval_ms p50={p50:.2} p95={p95:.2} max={peak:.2} over20={over} draw_ms p50={paint_p50:.2} p95={paint_p95:.2} max={paint_peak:.2}");
        self.intervals.clear();
        self.paints.clear();
    }
}

fn summary(values: &mut [f64]) -> (f64, f64, f64) {
    if values.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    values.sort_unstable_by(f64::total_cmp);
    let index95 = (values.len() * 95).div_ceil(100) - 1;
    (
        values[(values.len() - 1) / 2],
        values[index95],
        values[values.len() - 1],
    )
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}
