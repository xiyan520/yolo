use super::*;

#[derive(Clone, Copy)]
pub(super) struct Sample {
    pub(super) t: f64,
    pub(super) x: f64,
    pub(super) y: f64,
}

pub(super) struct Fit {
    pub(super) vx: f64,
    pub(super) vy: f64,
    /// Radial residual RMS (px).
    pub(super) resid: f64,
    pub(super) span: f64,
    pub(super) n: usize,
    pub(super) mean_t: f64,
    pub(super) mean_x: f64,
    pub(super) mean_y: f64,
}

/// Weighted least squares over the samples accepted by `keep`.
fn fit_where(samples: &[(Sample, f64)], keep: impl Fn(&Sample) -> bool) -> Option<Fit> {
    let mut n = 0usize;
    let mut weight_sum = 0.0;
    let (mut sum_t, mut sum_x, mut sum_y) = (0.0, 0.0, 0.0);
    let (mut min_t, mut max_t) = (f64::INFINITY, f64::NEG_INFINITY);
    for (sample, weight) in samples {
        if !keep(sample) {
            continue;
        }
        n += 1;
        weight_sum += weight;
        sum_t += weight * sample.t;
        sum_x += weight * sample.x;
        sum_y += weight * sample.y;
        min_t = min_t.min(sample.t);
        max_t = max_t.max(sample.t);
    }
    if n < VEL_MIN_SAMPLES {
        return None;
    }
    let span = max_t - min_t;
    if span < VEL_MIN_SPAN_MS {
        return None;
    }

    let mean_t = sum_t / weight_sum;
    let mean_x = sum_x / weight_sum;
    let mean_y = sum_y / weight_sum;
    let (mut sxx, mut sxt_x, mut sxt_y) = (0.0, 0.0, 0.0);
    for (sample, weight) in samples {
        if !keep(sample) {
            continue;
        }
        let dt = sample.t - mean_t;
        sxx += weight * dt * dt;
        sxt_x += weight * dt * (sample.x - mean_x);
        sxt_y += weight * dt * (sample.y - mean_y);
    }
    if sxx <= f64::EPSILON {
        return None;
    }
    let vx = sxt_x / sxx;
    let vy = sxt_y / sxx;

    let mut squared = 0.0;
    for (sample, weight) in samples {
        if !keep(sample) {
            continue;
        }
        let dt = sample.t - mean_t;
        let rx = (sample.x - mean_x) - vx * dt;
        let ry = (sample.y - mean_y) - vy * dt;
        squared += weight * (rx * rx + ry * ry);
    }

    Some(Fit {
        vx,
        vy,
        resid: (squared / weight_sum).sqrt(),
        span,
        n,
        mean_t,
        mean_x,
        mean_y,
    })
}

/// Fits the centre trajectory, then refits once without the points that sit far
/// off the first line. The second pass is what keeps a single mis-associated box
/// from turning into a multi-hundred-pixel-per-second velocity.
pub(super) fn fit_velocity(samples: &VecDeque<Sample>) -> Option<Fit> {
    let newest = samples.back()?.t;
    let count = samples.len().min(VEL_MAX_SAMPLES);
    let mut weighted = [(Sample { t: 0.0, x: 0.0, y: 0.0 }, 1.0); VEL_MAX_SAMPLES];
    let weighted = &mut weighted[..count];
    for (entry, sample) in weighted.iter_mut().zip(samples.iter().skip(samples.len() - count)) {
        entry.0 = *sample;
    }
    // Give the newest sample no extra influence when deciding whether it is
    // an outlier. Apply recency weights only to the accepted trajectory.
    let first = fit_where(weighted, |_| true)?;
    for (sample, weight) in weighted.iter_mut() {
        *weight = ((sample.t - newest) / VEL_HALF_LIFE_MS).exp2();
    }
    let threshold = (3.0 * first.resid).max(2.0);
    let keep = |sample: &Sample| {
        let dt = sample.t - first.mean_t;
        let rx = (sample.x - first.mean_x) - first.vx * dt;
        let ry = (sample.y - first.mean_y) - first.vy * dt;
        first.n < 6 || rx.hypot(ry) <= threshold
    };
    // Trust a short, coherent change of direction or a confirmed stop.
    let recent = fit_where(weighted, |sample| newest - sample.t <= 44.0 && keep(sample));
    if let Some(recent) = recent {
        let recent_speed = recent.vx.hypot(recent.vy);
        let prior_speed = first.vx.hypot(first.vy);
        let reversing = recent.vx * first.vx + recent.vy * first.vy < 0.0
            && recent_speed * recent.span > (3.0 * recent.resid + 2.0).max(3.0);
        let stopped = prior_speed >= 0.10
            && recent_speed * recent.span <= 1.0
            && recent.resid <= 1.0;
        if reversing || stopped {
            return Some(recent);
        }
    }
    Some(fit_where(weighted, keep).unwrap_or(first))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_samples_win_after_a_reversal() {
        let samples = (0..=18)
            .map(|index| {
                let t = f64::from(index) * 10.0;
                let x = if t <= 140.0 { t * 0.5 } else { 140.0 - t * 0.5 };
                Sample { t, x, y: 0.0 }
            })
            .collect();
        let fit = fit_velocity(&samples).unwrap();
        assert!(fit.vx < -0.4, "estimated velocity: {}", fit.vx);
        assert_eq!(fit.vy, 0.0);
    }

    #[test]
    fn stops_leading_when_recent_boxes_are_still() {
        let samples = (0..=18)
            .map(|index| {
                let t = f64::from(index) * 10.0;
                Sample { t, x: t.min(140.0) * 0.5, y: 0.0 }
            })
            .collect();
        let fit = fit_velocity(&samples).unwrap();
        assert!(fit.vx.abs() < 1e-6);
    }

    #[test]
    fn newest_outlier_does_not_steer_the_estimate() {
        let samples = (0..=18)
            .map(|index| {
                let t = f64::from(index) * 10.0;
                let x = t * 0.5 + if index == 18 { 30.0 } else { 0.0 };
                Sample { t, x, y: 0.0 }
            })
            .collect();
        let fit = fit_velocity(&samples).unwrap();
        assert!((fit.vx - 0.5).abs() < 1e-6);
    }
}

