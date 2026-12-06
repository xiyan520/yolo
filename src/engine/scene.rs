use super::*;

/// 每个框是否「有头」：本身是头部类，或列表里有属于它的头框。
pub(super) fn head_flags(boxes: &[YoloPrediction], head_labels: &[i32]) -> Vec<bool> {
    boxes
        .iter()
        .map(|body| {
            head_labels.contains(&body.label)
                || (body.height() >= 48.0 && head_of(boxes, head_labels, body).is_some())
        })
        .collect()
}

/// 中近景的「身体」没有配套头框时，要求更高的分数才当候选。场景、墙体、
/// 道具误检通常没有头；模型本身没有头部类别时不做这个判断。
pub(super) fn passes(
    p: &YoloPrediction,
    confidence: f32,
    has_head: bool,
    knows_heads: bool,
) -> bool {
    // 48px 以上的身体，头框通常已有 6px 以上；更小的框头往往检不到，不能
    // 因为没有头就当成场景。
    if !knows_heads || has_head || p.height() < 48.0 {
        return true;
    }
    p.score >= (confidence * 1.5).min(0.9)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pred(
        label: i32,
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        score: f32,
    ) -> YoloPrediction {
        YoloPrediction {
            label,
            score,
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn head_flags_mark_heads_and_their_bodies() {
        let body = pred(0, 100.0, 100.0, 140.0, 300.0, 0.9);
        let head = pred(1, 105.0, 90.0, 135.0, 120.0, 0.8);
        let boxes = [body, head];
        assert_eq!(head_flags(&boxes, &[1]), vec![true, true]);
        assert_eq!(head_flags(&[body], &[]), vec![false]);
    }

    #[test]
    fn implausible_scene_boxes_are_dropped_by_geometry() {
        let wide = pred(0, 100.0, 100.0, 200.0, 120.0, 0.9); // 100x20
        assert!(!keep_prediction(&wide, 0.3, 320));
        let huge = pred(0, 4.0, 4.0, 316.0, 316.0, 0.9); // 未贴边的整屏框
        assert!(!keep_prediction(&huge, 0.3, 320));
        let clipped = pred(0, 0.0, 0.0, 316.0, 316.0, 0.9); // 贴脸被裁切
        assert!(keep_prediction(&clipped, 0.3, 320));
        let tiny = pred(0, 100.0, 100.0, 104.0, 105.0, 0.9); // 5px 高
        assert!(!keep_prediction(&tiny, 0.3, 320));
        let body = pred(0, 100.0, 100.0, 140.0, 300.0, 0.9);
        assert!(keep_prediction(&body, 0.3, 320));
    }

    #[test]
    fn headless_scene_bodies_need_a_higher_score() {
        let body = pred(0, 100.0, 100.0, 140.0, 300.0, 0.4);
        assert!(!passes(&body, 0.3, false, true));
        assert!(passes(&body, 0.3, true, true));
        assert!(passes(&body, 0.3, false, false)); // 模型没有头部类别
        let small = pred(0, 100.0, 100.0, 110.0, 128.0, 0.35); // 28px 高
        assert!(passes(&small, 0.3, false, true));
        let mid = pred(0, 100.0, 100.0, 120.0, 150.0, 0.35); // 50px 高
        assert!(!passes(&mid, 0.3, false, true));
    }
}
