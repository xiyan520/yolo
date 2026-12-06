use super::*;

use super::smoothing::SmoothedBox;
use super::track::Track;

pub struct BoxPredictor {
    mode: PredictionMode,
    /// 0..1 overrides coming from the `预测强度` / `平滑度` sliders.
    strength: Option<f64>,
    alpha: Option<f64>,
    tracks: HashMap<u64, Track>,
    /// Filtered geometry (no lead, no easing) of each input index in the last
    /// `process` call. The aim point is built from this: `框高/10 × 部位` is
    /// extremely sensitive to box-height jitter.
    velocities: Vec<(f64, f64)>,
    /// Track length (frames with a detection) of each input index.
    hits: Vec<u32>,
    /// Age of each input's track in milliseconds.
    ages: Vec<f32>,
    /// Stable track id of each input index. Unlike the detection-list index it
    /// does not change when scores reorder the same target to another slot.
    ids: Vec<u64>,
    start: Instant,
    next_id: u64,
}

impl Default for BoxPredictor {
    fn default() -> Self {
        Self::new()
    }
}

impl BoxPredictor {
    pub fn new() -> Self {
        Self {
            mode: PredictionMode::Balanced,
            strength: None,
            alpha: None,
            tracks: HashMap::new(),
            velocities: Vec::new(),
            hits: Vec::new(),
            ages: Vec::new(),
            ids: Vec::new(),
            start: Instant::now(),
            next_id: 0,
        }
    }

    pub fn configure(&mut self, mode: PredictionMode, strength_percent: i32, smooth_percent: i32) {
        self.mode = mode;
        // 关闭就是关闭: the sliders must not switch prediction back on. Writing
        // them unconditionally is what made `预测模式 = 关闭` still extrapolate at
        // half strength.
        if mode == PredictionMode::Off {
            self.strength = Some(0.0);
            self.alpha = None;
            return;
        }
        self.strength = Some((strength_percent.clamp(0, 100) as f64) / 100.0);
        self.alpha = Some((smooth_percent.clamp(1, 100) as f64) / 100.0);
    }

    /// Confidence-weighted velocity in px/ms. A static target reports exactly
    /// zero; a strafing one reports its measured velocity.
    pub fn velocity(&self, index: usize) -> (f32, f32) {
        self.velocities
            .get(index)
            .map(|(vx, vy)| (*vx as f32, *vy as f32))
            .unwrap_or((0.0, 0.0))
    }

    /// Number of live tracks (diagnostics).
    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    /// Frames this box has been tracked. `1` means it was just born.
    pub fn hits(&self, index: usize) -> u32 {
        self.hits.get(index).copied().unwrap_or(1)
    }

    /// How long this box's track has existed, in milliseconds. Used for the
    /// time-based candidate confirmation (40 ms) instead of a frame count.
    pub fn age_ms(&self, index: usize) -> f32 {
        self.ages.get(index).copied().unwrap_or(0.0)
    }

    /// Stable track id of the box at `index` in the last `process` call. Unlike
    /// the detection-list index it survives score reordering of the same target.
    pub fn track_id(&self, index: usize) -> Option<u64> {
        self.ids.get(index).copied()
    }

    fn params(&self) -> (f64, f64) {
        let (default_strength, default_alpha) = self.mode.params();
        (
            self.strength.unwrap_or(default_strength),
            self.alpha.unwrap_or(default_alpha),
        )
    }

    /// Produces one smoothed box per input box, in the same order.
    pub fn process(
        &mut self,
        boxes: &[YoloPrediction],
        now: Instant,
        background_shift: Option<(f32, f32)>,
    ) -> Vec<SmoothedBox> {
        let now_t = now.duration_since(self.start).as_secs_f64() * 1000.0;
        if let Some((dx, dy)) = background_shift.filter(|shift| *shift != (0.0, 0.0)) {
            for track in self.tracks.values_mut() {
                track.translate(f64::from(dx), f64::from(dy));
            }
        }

        let (strength, base_alpha) = self.params();
        // `strength` is a 0..1 fraction of `LEAD_MS_FULL_SCALE` milliseconds.
        let lead_ms = strength * LEAD_MS_FULL_SCALE;

        // 1. Association: same class, inside the geometric gate, cheapest first.
        let mut pairs: Vec<(f64, u64, usize)> = Vec::new();
        for (index, prediction) in boxes.iter().enumerate() {
            let raw = SmoothedBox::from_prediction(prediction);
            for (id, track) in &self.tracks {
                if track.label != prediction.label {
                    continue;
                }
                if let Some(cost) = track.cost(&raw, now_t) {
                    pairs.push((cost, *id, index));
                }
            }
        }
        pairs.sort_unstable_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });

        let mut track_of: Vec<Option<u64>> = vec![None; boxes.len()];
        let mut used: HashSet<u64> = HashSet::new();
        for (_, id, index) in pairs {
            if track_of[index].is_some() || used.contains(&id) {
                continue;
            }
            track_of[index] = Some(id);
            used.insert(id);
        }

        // 2. Update matched tracks, start the rest, and emit one box per input.
        let mut out = Vec::with_capacity(boxes.len());
        self.velocities.clear();
        self.hits.clear();
        self.ages.clear();
        self.ids.clear();
        let mut created: Vec<u64> = Vec::new();
        for (index, prediction) in boxes.iter().enumerate() {
            let raw = SmoothedBox::from_prediction(prediction);
            let id = match track_of[index] {
                Some(id) => {
                    if let Some(track) = self.tracks.get_mut(&id) {
                        track.update(&raw, now_t, now);
                    }
                    id
                }
                None => {
                    let id = self.next_id;
                    self.next_id += 1;
                    self.tracks
                        .insert(id, Track::new(prediction.label, &raw, now_t, now));
                    created.push(id);
                    id
                }
            };

            let (velocity, smoothed, hits, age_ms) = match self.tracks.get_mut(&id) {
                Some(track) => (
                    track.steady_velocity(),
                    {
                        let target = track.lead(lead_ms);
                        track.smooth(target, base_alpha)
                    },
                    track.hits,
                    (now_t - track.first_t).max(0.0) as f32,
                ),
                None => ((0.0, 0.0), raw, 1, 0.0),
            };
            self.velocities.push(velocity);
            self.hits.push(hits);
            self.ages.push(age_ms);
            self.ids.push(id);
            out.push(smoothed);
        }

        // 3. Life cycle: coast unmatched tracks, drop the stale ones.
        for id in created {
            used.insert(id);
        }
        for (id, track) in self.tracks.iter_mut() {
            if !used.contains(id) {
                track.misses += 1;
            }
        }
        self.tracks.retain(|_, track| {
            let age = (now - track.last_seen).as_secs_f64() * 1000.0;
            (track.misses <= MAX_MISSES || age <= TRACK_COAST_MS) && age <= STALE_MS
        });

        out
    }
}

#[cfg(test)]
mod tests;
