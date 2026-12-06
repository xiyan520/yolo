use super::*;

use super::driver::Driver;
use super::mouse::Binding;
use super::pipeline::Frame;

mod edge;

/// 轨道进入候选前要连续存在多久。大框/高分快速放行；弱检测和极小的远距离
/// 框多等一会儿，避免单帧误检被锁上——这才是「放宽阈值」不牺牲精度的前提。
pub(super) fn confirm_ms(height_frac: f32, short: f32, score: f32, confidence: f32) -> f32 {
    let mut ms = if height_frac >= 0.25 {
        25.0
    } else if height_frac <= 0.12 {
        48.0
    } else {
        TRACK_CONFIRM_MS
    };
    if score < confidence * 1.15 {
        ms += 12.0;
    }
    if short < 12.0 {
        ms += 8.0;
    }
    ms
}

/// `自瞄热键2` 不接受与热键1 重复的键；左键可用，但程序自己合成的左键
/// （扳机自动开火）不算，避免自触发。
fn special_key(key: i32, primary: i32, allowed: bool) -> bool {
    allowed && key > 0 && key != primary
}

/// Per-frame decision about which aim path wins and what it is locked onto.
pub(super) struct Targeting {
    pub(super) plain_active: bool,
    pub(super) plain_part: i32,
    pub(super) binding: Option<Binding>,
    pub(super) trigger_active: bool,
    pub(super) locked: Option<LockedTarget>,
    pub(super) candidate_count: usize,
}

impl Driver {
    pub(super) fn target(&mut self, frame: &Frame) -> Targeting {
        let cfg = &self.cfg;
        // 目标 `AimMode != 0`：主热键按下沿切换，副/狙击键强制关闭。
        let toggle = cfg.aim_mode != 0;
        let allow_primary = cfg.aim_hotkey_cycle != 2;
        let allow_special = cfg.aim_hotkey_cycle != 1 && !toggle;
        let aim_hot1 = allow_primary && key_down(cfg.key_aim1);
        let hotkey2_conflict = cfg.key_aim2 > 0 && cfg.key_aim2 == cfg.key_aim1;
        if hotkey2_conflict && !self.rt.hotkey2_warned {
            self.rt.hotkey2_warned = true;
            crate::logwarn!(
                "[aim] 热键2({}) 与热键1({}) 同键，按主热键处理",
                cfg.key_aim2,
                cfg.key_aim1
            );
        }
        self.rt.hotkey2_warned = hotkey2_conflict;
        let aim_hot3 = !toggle && key_down(cfg.key_aim3);
        // `key_aim2 == 1`（开火键）和与热键1 重复都按冲突忽略；其余情况下
        // 热键2 单独按下也能瞄准，按住时只切部位（目标 `AimSpecialDown`）。
        let synthetic_left = self.mouse.left_down.load(Ordering::Relaxed);
        let special = special_key(cfg.key_aim2, cfg.key_aim1, allow_special)
            && (cfg.key_aim2 != 1 || !synthetic_left) && key_down(cfg.key_aim2);

        // 扳机在本帧的输出阶段排在最前，锁定参数也要跟它保持一致，
        // 否则锁定会按普通瞄准的部位评分、却用扳机部位瞄准。
        let trigger_active = cfg.trigger_mode > 0
            && cfg.key_trigger > 0
            && key_down(cfg.key_trigger)
            && self.rt.trigger_on;
        let hot1_active = self.rt.primary_active(aim_hot1, cfg.aim_mode != 0, aim_hot3);
        let aim_hot2 = special && !hot1_active && !aim_hot1;
        let plain_active = aim_hot3 || hot1_active || aim_hot2;
        // 目标 `ResolveAimPart`：狙击 > 热键2 > 热键1，`SwitchMode` 覆盖全部。
        let plain_part = crate::aim::resolve_aim_part(
            self.rt.aim_part,
            cfg.aim_part2,
            cfg.sniper_part,
            cfg.aim_part2_follow,
            cfg.sniper_follow,
            cfg.switch_mode,
            special,
            aim_hot3,
        );
        let binding = if aim_hot3 {
            Some(Binding::Primary { key: cfg.key_aim3, modifier: 0 })
        } else if hot1_active && cfg.aim_mode != 0 {
            Some(Binding::Toggle { key: cfg.key_aim1, modifier: 0, held: aim_hot1 })
        } else if hot1_active {
            Some(Binding::Primary { key: cfg.key_aim1, modifier: 0 })
        } else if aim_hot2 {
            Some(Binding::Secondary {
                key: cfg.key_aim2, primary: cfg.key_aim1, modifier: 0, sniper: cfg.key_aim3,
            })
        } else {
            None
        };

        // 锁定参数跟随优先级最高的一路：扳机 > 狙击 > 热键2 > 热键1。
        // 热键1 按住时再按热键2 只切换部位/评分，目标仍是同一个锁定。
        let active_part = if trigger_active {
            Some(crate::aim::resolve_trigger(cfg.trigger_part, cfg.switch_mode))
        } else if plain_active {
            Some(plain_part)
        } else {
            None
        };
        let active_range = if trigger_active {
            Some(cfg.trigger_range)
        } else if aim_hot3 {
            Some(cfg.sniper_range)
        } else if special {
            Some(cfg.range_hotkey2)
        } else if hot1_active {
            Some(cfg.range_hotkey1)
        } else if aim_hot2 {
            Some(cfg.range_hotkey2)
        } else {
            None
        };
        let lock_part = active_part.unwrap_or(self.rt.aim_part_active);
        let lock_range = active_range.unwrap_or(self.rt.aim_range_active);
        // 输出部位变化（普通瞄准 → 狙击/扳机）等于换了瞄准点：上一部位的跟随点
        // 必须清掉，否则跟随控制器会把准星从旧部位慢慢拖过去。
        if self.rt.aim_part_active != lock_part {
            self.rt.aim_part_active = lock_part;
            self.rt.reset_aim_motion();
            self.edge_aim.reset_trajectory();
        }
        if active_part.is_some() {
            self.rt.aim_range_active = lock_range;
        }

        // 从原始检测选敌，但要求轨道确认和场景过滤。
        let edge_part = crate::aim::resolve_aim_part(
            self.rt.aim_part,
            cfg.aim_part2,
            cfg.sniper_part,
            cfg.aim_part2_follow,
            cfg.sniper_follow,
            cfg.switch_mode,
            false,
            false,
        );
        // 镜头平移时检测框跟着画面一起动；粘性牵绳的参照点也必须跟着平移，
        // 否则上一帧中心留在旧画面位置，96 px 会把同一个目标判成新目标。
        if let Some((dx, dy)) = frame.background_shift.filter(|shift| *shift != (0.0, 0.0)) {
            self.edge_aim.translate(dx, dy);
        }
        let edge_usable = self.edge_usable(frame);
        let candidate_count = edge_usable.iter().filter(|value| **value).count();
        let mut locked = self.edge_target(
            frame,
            cfg.class_filter_on,
            edge_part,
            cfg.offset_x,
            &edge_usable,
        );
        attach_head(&mut locked, &frame.predictions, &frame.head_labels);
        // 用跟踪轨道 id 而不是检测下标判断“换人”：分数排序变化会让同一个
        // 目标换到另一个下标，按下标清状态会每帧丢掉跟随点，表现为拉枪卡顿。
        let target_key = self
            .edge_aim
            .selected_index()
            .and_then(|index| self.predictor.track_id(index))
            .or_else(|| self.edge_aim.selected_key());
        if self.rt.aim_prev_target != target_key {
            // 换了目标就丢掉跟随点，别让 A 的平滑位置拖慢 B 的第一帧。
            self.rt.reset_aim_motion();
            self.edge_aim.reset_trajectory();
            self.rt.aim_prev_target = target_key;
        }

        Targeting {
            plain_active,
            plain_part,
            binding,
            trigger_active,
            locked,
            candidate_count,
        }
    }
}

#[cfg(test)]
mod tests;
