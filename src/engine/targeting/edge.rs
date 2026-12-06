use super::driver::Driver;
use super::pipeline::Frame;
use crate::aim::LockedTarget;

impl Driver {
    /// 候选可用性：轨道确认 + 场景过滤。下标与
    /// `frame.predictions` 对齐。
    pub(super) fn edge_usable(&self, frame: &Frame) -> Vec<bool> {
        let size = frame.img_size as f32;
        let knows_heads = !frame.head_labels.is_empty();
        let head_flags = crate::engine::scene::head_flags(&frame.predictions, &frame.head_labels);
        frame
            .predictions
            .iter()
            .enumerate()
            .map(|(index, p)| {
                let required = super::confirm_ms(
                    p.height() / size,
                    p.width().min(p.height()),
                    p.score,
                    self.cfg.confidence,
                );
                self.predictor.hits(index) >= 2
                    && self.predictor.age_ms(index) >= required
                    && crate::engine::scene::passes(
                        p,
                        self.cfg.confidence,
                        head_flags[index],
                        knows_heads,
                    )
            })
            .collect()
    }

    /// `AimEngine.SelectTarget` + `AimState` adoption. Uses raw detections and
    /// an index-based lock (no tracker id), like the target, but only confirmed
    /// and scene-filtered candidates can enter.
    pub(super) fn edge_target(
        &mut self,
        frame: &Frame,
        filter_on: bool,
        part: i32,
        hfix: i32,
        usable: &[bool],
    ) -> Option<LockedTarget> {
        if frame.predictions.is_empty() {
            self.edge_aim.note_empty_frame();
            return None;
        }
        let selected = self.edge_aim.select(
            &frame.predictions,
            &frame.enabled,
            filter_on,
            self.frames,
            part,
            hfix,
            frame.img_size,
            usable,
            self.cfg.aim_adsorb,
        );
        let Some(index) = selected else {
            // 框还在列表里、只是本帧没通过轨道确认（低帧率下常见）。按“空帧”
            // 累计而不是立刻清锁：否则一帧确认失败就把粘性牵绳/8 帧容忍全部
            // 丢掉，下一帧的目标只能当新目标重新确认，表现为锁定闪烁。
            self.edge_aim.note_empty_frame();
            return None;
        };
        let box_ = &frame.predictions[index];
        self.edge_aim.adopt(index, box_, self.frames);
        Some(LockedTarget {
            width: box_.width(),
            height: box_.height(),
            // 预测器的速度只给 Edge 的提前量/移动判定用，不参与选敌。
            velocity: self.predictor.velocity(index),
            index: Some(index),
            head: None,
        })
    }
}
