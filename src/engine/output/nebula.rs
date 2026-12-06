use super::*;
use crate::aim::edge;

impl Driver {
    /// 热键瞄准出口。前端（部位点/跟随）、内核（死区/增益/
    /// FOV/档位）、形状（弧线/拟人化）和亚像素取整与扳机路径共用同一套
    /// `aim_plan`，这里只负责绑定判定和输出形态。
    pub(super) fn publish_edge_output(
        &mut self,
        frame: &Frame,
        target: &Targeting,
        recoil_y: i32,
    ) {
        let live = target
            .locked
            .filter(|locked| locked.index.is_some())
            .filter(|_| target.plain_active);
        // 只有**键松开**才算"停止瞄准"。目标这一帧被漏检、走出范围、或者索引
        // 暂时取不到时，绝不能清轨迹：`on_aim_released` 会把弧线符号、Y 滞后和
        // 软起拉全清掉，移动靶上模型一帧闪烁就会看到准星"顿一下再重新起步"。
        let released = target.binding.is_none();
        // 瞄准上下文结束：`CommandPump.CancelPendingAimMoves` 会丢弃当前曲线
        // 剩余的步。只在按下→松开的边沿调用，避免每帧重复唤醒输出线程。
        if released && self.edge_aim.prev_aim_down() {
            self.mouse.cancel_curve();
        }
        let (Some(binding), Some(live)) = (target.binding, live) else {
            release_trajectory(&mut self.edge_aim, released);
            self.publish_recoil(frame, recoil_y);
            return;
        };

        let Some(box_) = live
            .index
            .and_then(|index| frame.stable_box(index))
        else {
            release_trajectory(&mut self.edge_aim, released);
            self.publish_recoil(frame, recoil_y);
            return;
        };
        // Spread over at most half the frame: the next capture must not see a
        // half-finished correction, or the fresh error double-counts the move.
        let duration_ms = (frame.frame_dt_ms * 0.5).clamp(3.0, 16.0).round() as i32;
        let mut plan = self.plan_aim(&live, &box_, target.plain_part, frame);
        // 目标 `ProcessFrame` 先 `aimPxY += num11`，再做 FOV 判断、乘
        // `ConvergeRatio`、进 `ShapeMove`。压枪因此和拉枪是同一个向量。
        plan.delta.1 += recoil_y as f32;
        // 范围外不拉枪，但压枪照发：按住左键时准星不能因为没目标就往上飘。
        if !self.aim_in_range(&plan, frame) {
            release_trajectory(&mut self.edge_aim, released);
            self.publish_recoil(frame, recoil_y);
            return;
        }

        if !self.edge_aim.prev_aim_down() {
            self.edge_aim.begin_soft_pull();
        }
        self.edge_aim.set_prev_aim_down(true);

        // 同一内核；不足 1 count 的余量先攒着，交给形状阶段决定要不要发。
        let counts = self.correct(&plan, frame);
        let (cx, cy) = apply_carry(&mut self.rt.move_carry, counts.0, counts.1, 0);
        let (mx, my) = self.shape_aim(&plan, (cx as f32, cy as f32), frame);
        let (mx, my) = edge::limit_step(mx, my, self.cfg.aim_max_step);

        let aim = (mx, my);
        if self.aim_trace {
            let scale = frame.capture_size as f32 / frame.img_size as f32;
            let shift = frame.background_shift.map(|(x, y)| {
                ((x * 10.0).round() / 10.0, (y * 10.0).round() / 10.0)
            });
            crate::logln!(
                "[aimtrace] dt={:.1} 部位{} 观测({:+.1},{:+.1}) 输出点({:+.1},{:+.1}) 速度({:+.2},{:+.2}) 位移{:?} 发出({:+},{:+}) 时长{}ms",
                frame.frame_dt_ms,
                target.plain_part,
                plan.observed.0,
                plan.observed.1,
                plan.delta.0 * scale,
                plan.delta.1 * scale,
                live.velocity.0,
                live.velocity.1,
                shift,
                aim.0,
                aim.1,
                duration_ms,
            );
        }
        if aim == (0, 0) {
            self.mouse.clear();
            self.rt.last_sent = (0, 0);
            return;
        }
        self.rt.last_sent = aim;
        if self.frames % 60 == 0 {
            let scale = frame.capture_size as f32 / frame.img_size as f32;
            crate::logln!(
                "[edge] 部位{} · 误差({:+.1},{:+.1}) · 档位{} · 压枪({:+}) · 输出({:+},{:+})",
                target.plain_part,
                plan.delta.0 * scale,
                plan.delta.1 * scale,
                self.cfg.speed_level(),
                recoil_y,
                aim.0,
                aim.1,
            );
        }
        self.mouse.publish(
            self.frames,
            self.rt.config_gen,
            frame.sampled_at,
            Action::Edge {
                binding,
                aim,
                duration_ms,
            },
        );
    }

    /// 没在拉枪时的唯一输出：目标的 `Move(0, num11)`，一条不乘收敛比的直线。
    fn publish_recoil(&mut self, frame: &Frame, recoil_y: i32) {
        if recoil_y == 0 {
            self.mouse.clear();
            self.rt.last_sent = (0, 0);
            return;
        }
        self.rt.last_sent = (0, recoil_y);
        self.mouse.publish(
            self.frames,
            self.rt.config_gen,
            frame.sampled_at,
            Action::Recoil(0, recoil_y),
        );
    }
}

/// `AimState.ResetTrajectory` 只在**瞄准键松开**时执行。
fn release_trajectory(edge: &mut EdgeState, released: bool) {
    if released {
        edge.on_aim_released();
    }
}
