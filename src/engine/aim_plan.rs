use super::*;

use super::driver::Driver;
use super::pipeline::Frame;
use crate::aim::edge::{shape_move, within_fov, HumanizeTuning};



/// 一帧的瞄准计划，单位是模型输入像素。
///
/// 与目标 `AimEngine.ProcessFrame` 一致：只吸附到**这一帧**的部位点，不做
/// 速度外推。移动靶靠每帧重新量误差 + `拉枪档位` 的收敛比跟上，不产生
/// 提前量，因此不会出现“瞄在目标前面”的左右偏移。
pub(super) struct AimPlan {
    /// 跟随滤波后的部位点，相对画面中心，模型像素。
    pub(super) delta: (f32, f32),
    /// 部位点本身相对画面中心，模型像素。只用于 `[aimtrace]` 日志。
    pub(super) observed: (f32, f32),
    pub(super) moving: bool,
}

impl Driver {
    /// 唯一的瞄准前端：部位点 → 跟随滤波。没有速度预测/提前量。
    pub(super) fn plan_aim(
        &mut self,
        target: &LockedTarget,
        box_: &YoloPrediction,
        part: i32,
        frame: &Frame,
    ) -> AimPlan {
        // 掉帧/卡顿后上一帧的跟随点和误差已经没有参考价值。
        if frame.frame_dt_ms >= 100.0 {
            self.rt.reset_aim_motion();
        }
        let moving = target.is_moving();
        // 完整像素点：部位偏移 + `水平偏移`（框宽/10 × hfix，原版
        // `ComputeAimPixel`）+ 框内夹取 + 上下贴边修正，全在
        // `aim::edge::aim_point` 里，热键/扳机/叠加层共用这一份。
        // 它返回相对画面中心的坐标，这里换回绝对坐标交给跟随滤波。
        let half = (frame.img_size / 2) as f32;
        let rel = crate::aim::edge::aim_point(
            box_,
            part,
            self.rt.offset_x,
            frame.img_size,
            target.head,
        );
        let raw = clamp_to_capture((rel.0 + half, rel.1 + half), frame.img_size);
        let box_short = box_.width().min(box_.height());
        let point = follow_point(
            &mut self.rt,
            raw,
            box_short,
            frame.img_size,
            moving,
            frame.frame_dt_ms,
        );
        AimPlan {
            delta: delta_to_point(point, frame.img_size),
            observed: delta_to_point(raw, frame.img_size),
            moving,
        }
    }

    /// 唯一的像素→count 内核：死区 + 固定 `ConvergeRatio`。与目标
    /// `ProcessFrame` 一样每帧一个固定比例，不再有自适应增益/追赶。
    pub(super) fn correct(&self, plan: &AimPlan, frame: &Frame) -> (f32, f32) {
        screen_delta(
            &self.cfg,
            frame.img_size,
            frame.capture_size,
            AimCorrection {
                delta: plan.delta,
                moving: plan.moving,
            },
        )
    }

    /// 唯一的形状阶段：弧线、拟人化、0.35 count 起步、单帧向量上限。
    pub(super) fn shape_aim(
        &mut self,
        plan: &AimPlan,
        counts: (f32, f32),
        frame: &Frame,
    ) -> (i32, i32) {
        let scale = frame.capture_size as f32 / frame.img_size as f32;
        // 人味参数直接来自配置（原版 `AimSettings.Humanize*`）。
        let tuning = HumanizeTuning {
            jitter_tenth_px: self.cfg.aim_jitter,
            sigma_pct: self.cfg.humanize_sigma,
            overshoot_pct: self.cfg.humanize_overshoot,
            max_step_px: self.cfg.humanize_max_step,
        };
        shape_move(
            &mut self.edge_aim,
            counts.0 as f64,
            counts.1 as f64,
            (plan.delta.0 * scale) as f64,
            (plan.delta.1 * scale) as f64,
            tuning,
            true,
            true,
            self.cfg.speed_level(),
        )
    }

    /// 锁定半径（采集像素）内才输出瞄准修正。
    pub(super) fn aim_in_range(&self, plan: &AimPlan, frame: &Frame) -> bool {
        let scale = frame.capture_size as f32 / frame.img_size as f32;
        within_fov(
            (plan.delta.0 * scale, plan.delta.1 * scale),
            frame.capture_size,
            self.rt.aim_range_active,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_maps_to_the_original_level_curve() {
        let level = |speed: i32| Config { speed_x: speed, ..Config::default() }.speed_level();
        assert_eq!(level(700), 1);
        assert_eq!(level(960), 2);
        assert_eq!(level(1220), 3);
        assert_eq!(level(1480), 4);
        assert_eq!(level(1740), 5);
        assert_eq!(level(3040), 10);
        // 超出档位范围的一端夹住。
        assert_eq!(level(0), 1);
        assert_eq!(level(9000), Config::MAX_SPEED_LEVEL);
    }

    #[test]
    fn level_round_trips_through_the_speed_number() {
        for level in 1..=Config::MAX_SPEED_LEVEL {
            let speed = Config::speed_for_level(level);
            let cfg = Config { speed_x: speed, ..Config::default() };
            assert_eq!(cfg.speed_level(), level, "level {level} -> speed {speed}");
        }
    }
}
