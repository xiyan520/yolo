use super::*;

use super::driver::Driver;
use super::mouse::Action;
use super::pipeline::Frame;
use super::targeting::Targeting;

mod nebula;

impl Driver {
    /// `AimEngine.ProcessFrame`: 本帧选中检测框 + 物理左键 + 压枪开关，每帧
    /// 一步 `max(1, 强度/3)` 像素。不要求瞄准键按住，也不要求准星在框内。
    pub(super) fn recoil(&mut self, target: &Targeting) -> i32 {
        let selected = target.locked.is_some_and(|target| target.index.is_some());
        crate::recoil::step_y(
            key_down(1),
            selected,
            recoil_enabled(&self.cfg, self.rt.recoil_on),
            self.cfg.recoil_strength,
        )
    }

    /// Creates the latest movement request. The mouse thread owns all dispatch.
    ///
    /// Both aim paths run the same `plan_aim` → `correct` sequence; only the
    /// emission differs (扳机 = one linear move + fire, 热键 = bezier + binding).
    pub(super) fn publish_mouse_output(
        &mut self,
        frame: &Frame,
        target: &Targeting,
        recoil_y: i32,
    ) {
        let live = target.locked.filter(|locked| locked.index.is_some());
        let limit = self.cfg.aim_max_step.clamp(0, 400);
        if target.trigger_active {
            if let Some(live) = live {
                let Some(box_) = live
                    .index
                    .and_then(|index| frame.stable_box(index))
                else {
                    self.publish_edge_output(frame, target, recoil_y);
                    return;
                };
                let part = crate::aim::resolve_trigger(self.cfg.trigger_part, self.cfg.switch_mode);
                let mut plan = self.plan_aim(&live, &box_, part, frame);
                // 目标把压枪加进 aimPxY，再一起乘 ConvergeRatio。
                plan.delta.1 += recoil_y as f32;
                let counts = self.correct(&plan, frame);
                let (mx, my) = apply_carry(&mut self.rt.move_carry, counts.0, counts.1, limit);
                self.rt.last_sent = (mx, my);
                let action = Action::Trigger {
                    key: self.cfg.key_trigger,
                    movement: self.rt.last_sent,
                    interval: (self.cfg.trigger_mode == 2).then(|| {
                        Duration::from_millis(self.cfg.sniper_trigger_delay.max(10) as u64)
                    }),
                };
                self.mouse
                    .publish(self.frames, self.rt.config_gen, frame.sampled_at, action);
                return;
            }
        }

        self.publish_edge_output(frame, target, recoil_y);
    }
}
