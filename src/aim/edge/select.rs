use super::point::score_target;
use super::*;

/// 粘性牵绳半径的平方。原版是固定 96 px（`9216.0`）；这里把 `吸附强度`
/// 映射到 48–96 px，100% 正好是原版值，0% 只在很近的范围内才守旧目标。
fn leash_sq(adsorb: i32) -> f32 {
    let px = 48.0 + 0.48 * adsorb.clamp(0, 100) as f32;
    px * px
}

/// 旧目标允许比全局最优差多少倍。原版固定 1.75；`吸附强度` 把它映射到
/// 1.0–1.75×，0% 时只有不差于最优的旧目标才留得住。
fn sticky_tolerance(adsorb: i32) -> f64 {
    1.0 + 0.75 * adsorb.clamp(0, 100) as f64 / 100.0
}

/// 密度：上一帧锁定的中心。`None` 表示这一帧还没有锁。
fn inside_leash(centre: (f32, f32), last: (f32, f32), leash_sq: f32) -> bool {
    let (dx, dy) = (centre.0 - last.0, centre.1 - last.1);
    dx * dx + dy * dy <= leash_sq
}

/// `AimEngine.PassesTargetFilter`: the class table decides; labels outside the
/// 32-bit mask are accepted.
pub fn passes_filter(
    label: i32,
    enabled: &[bool],
    filter_on: bool,
) -> bool {
    if !filter_on {
        return true;
    }
    if !(0..32).contains(&label) {
        return true;
    }
    match enabled.get(label as usize) {
        Some(value) => *value,
        None => enabled.is_empty(),
    }
}

impl EdgeState {
    /// `AimEngine.SelectTarget`, in the same order of precedence:
    /// global best -> sticky candidate -> previous index.
    /// `吸附强度` 只调牵绳半径和分数容忍度，不碰瞄准输出增益。
    pub fn select(
        &self,
        boxes: &[YoloPrediction],
        enabled: &[bool],
        filter_on: bool,
        frame_id: u64,
        part: i32,
        hfix: i32,
        img_size: usize,
        usable: &[bool],
        adsorb: i32,
    ) -> Option<usize> {
        let leash_sq = leash_sq(adsorb);
        let tolerance = sticky_tolerance(adsorb);
        let pianyi = (img_size / 2) as i32;
        let mut best = None;
        let mut best_score = f64::MAX;
        let mut sticky = None;
        let mut sticky_score = f64::MAX;

        for (index, box_) in boxes.iter().enumerate() {
            if !usable.get(index).copied().unwrap_or(true)
                || !passes_filter(box_.label, enabled, filter_on)
            {
                continue;
            }
            let score = score_target(box_, part, hfix, pianyi);
            if score < best_score {
                best_score = score;
                best = Some(index);
            }
            if self.has_lock
                && frame_id.saturating_sub(self.last_frame) <= 8
                && inside_leash(box_.center(), self.last_center, leash_sq)
                && score < sticky_score
            {
                sticky_score = score;
                sticky = Some(index);
            }
        }

        let mut selected = best?;
        if let Some(candidate) = sticky {
            if Some(candidate) != best && sticky_score <= best_score * tolerance {
                selected = candidate;
            }
        }
        // 原版这里按**数组下标**直接接管上一帧的目标，没有任何几何校验。
        // 检测列表每帧按分数重排，重排后同一个下标可能已经是画面另一端的人，
        // 于是锁定会无声地跳过去（`adopt` 再把 last_center 改写成新位置，
        // 跳变被洗掉）。这里补上和粘性分支同一条 96 px 牵绳：只有确实还在
        // 附近，才允许沿用旧下标。
        if let Some(last) = self.last_index {
            if last < boxes.len()
                && usable.get(last).copied().unwrap_or(true)
                && passes_filter(boxes[last].label, enabled, filter_on)
                && inside_leash(boxes[last].center(), self.last_center, leash_sq)
                && score_target(&boxes[last], part, hfix, pianyi) <= best_score * tolerance
            {
                selected = last;
            }
        }
        Some(selected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bbox(x: f32) -> YoloPrediction {
        YoloPrediction {
            label: 0,
            score: 0.9,
            left: x - 10.0,
            right: x + 10.0,
            top: 140.0,
            bottom: 180.0,
        }
    }

    fn at(x: f32, y: f32) -> YoloPrediction {
        YoloPrediction {
            label: 0,
            score: 0.9,
            left: x - 10.0,
            right: x + 10.0,
            top: y - 20.0,
            bottom: y + 20.0,
        }
    }

    fn frame(state: &mut EdgeState, boxes: &[YoloPrediction], frame_id: u64) -> Option<usize> {
        let usable = vec![true; boxes.len()];
        let index = state.select(boxes, &[true], true, frame_id, 0, 0, 320, &usable, 100)?;
        state.adopt(index, &boxes[index], frame_id);
        Some(index)
    }

    #[test]
    fn unusable_boxes_are_skipped() {
        let boxes = [bbox(180.0), bbox(160.0)];
        let usable = [false, true];
        let state = EdgeState::default();
        assert_eq!(
            state.select(&boxes, &[true], true, 1, 0, 0, 320, &usable, 100),
            Some(1)
        );
        assert_eq!(
            state.select(&boxes, &[true], true, 1, 0, 0, 320, &[false, false], 100),
            None
        );
    }

    #[test]
    fn keeps_the_previous_target_inside_the_sticky_leash() {
        let mut state = EdgeState::default();
        assert_eq!(frame(&mut state, &[bbox(180.0)], 1), Some(0));
        assert_eq!(frame(&mut state, &[bbox(180.0)], 2), Some(0));
        assert_eq!(frame(&mut state, &[bbox(181.0)], 3), Some(0));
    }

    #[test]
    fn a_clearly_better_target_wins_outside_the_sticky_leash() {
        let mut state = EdgeState::default();
        assert_eq!(frame(&mut state, &[bbox(260.0)], 1), Some(0));
        // The old target is 100 px away (outside 96) and worse than the new one.
        assert_eq!(frame(&mut state, &[bbox(260.0), bbox(160.0)], 2), Some(1));
    }

    #[test]
    fn an_old_lock_does_not_hold_after_eight_frames() {
        let mut state = EdgeState::default();
        assert_eq!(frame(&mut state, &[bbox(260.0)], 1), Some(0));
        assert_eq!(frame(&mut state, &[bbox(260.0), bbox(160.0)], 10), Some(1));
    }

    #[test]
    fn a_reshuffled_index_cannot_teleport_the_lock() {
        let mut state = EdgeState::default();
        assert_eq!(frame(&mut state, &[bbox(160.0)], 1), Some(0));
        // 第二帧检测按分数重排：0 号换成了 140 px 外的人，更好的候选在 1 号。
        // 两个都在 96 px 牵绳外，粘性分支不会接管——原版会按旧下标抢回 0 号，
        // 锁定就这么跳到画面另一头了。
        let boxes = [at(300.0, 160.0), at(160.0, 290.0)];
        assert_eq!(frame(&mut state, &boxes, 2), Some(1));
    }

    #[test]
    fn the_previous_index_survives_when_no_better_candidate_exists() {
        let mut state = EdgeState::default();
        assert_eq!(frame(&mut state, &[bbox(180.0)], 1), Some(0));
        assert_eq!(frame(&mut state, &[bbox(175.0)], 2), Some(0));
        assert_eq!(frame(&mut state, &[bbox(170.0)], 3), Some(0));
    }

    #[test]
    fn adsorb_strength_scales_the_sticky_leash_and_score_tolerance() {
        // 100% 复现原版常数；0% 收紧到 48 px / 1.0×。
        assert_eq!(leash_sq(100), 96.0 * 96.0);
        assert!((leash_sq(0) - 48.0 * 48.0).abs() < 1e-3);
        assert!((sticky_tolerance(100) - 1.75).abs() < 1e-9);
        assert!((sticky_tolerance(0) - 1.0).abs() < 1e-9);
        // 超范围输入被夹住。
        assert_eq!(leash_sq(500), 96.0 * 96.0);
        assert_eq!(sticky_tolerance(500), 1.75);
    }

    #[test]
    fn class_filter_uses_the_enabled_table() {
        assert!(!passes_filter(2, &[false, false, false], true));
        assert!(passes_filter(1, &[false, true, false], true));
        assert!(passes_filter(2, &[], false));
    }
}
