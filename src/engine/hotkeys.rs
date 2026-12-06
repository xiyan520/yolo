use super::*;

use super::driver::Driver;

impl Driver {
    /// Returns `false` when this iteration was consumed by the hotkey capture
    /// (the loop must start over with an untouched key state).
    pub(super) fn hotkey_capture(&mut self) -> bool {
        let Some(slot) = self.shared.take_capture() else {
            return true;
        };
        self.mouse.clear();
        self.rt.last_sent = (0, 0);
        let now = input::snapshot_keys();

        if !self.shared.capture_primed() {
            // Baseline frame: whatever is already held (the click on 设置)
            // becomes "previous" and therefore is not a capture.
            if let Ok(mut prev) = self.shared.capture_prev.lock() {
                *prev = now;
            }
            self.shared.mark_primed();
            self.shared.keep_capture(slot);
            crate::logln!("[hotkey] 等待按键（{}）", slot.label());
            std::thread::sleep(Duration::from_millis(16));
            return false;
        }

        let mut captured: Option<i32> = None;
        if let Ok(mut prev) = self.shared.capture_prev.lock() {
            // Mouse buttons first: 1/2/4/5/6 are the common binds.
            for vk in 1..=255usize {
                if now[vk] && !prev[vk] {
                    captured = Some(vk as i32);
                    break;
                }
            }
            *prev = now;
        }

        match captured {
            Some(vk) => {
                self.shared.update_config(|cfg| match slot {
                    CaptureSlot::Aim1 => cfg.key_aim1 = vk,
                    CaptureSlot::Aim2 => cfg.key_aim2 = vk,
                    CaptureSlot::Aim3 => cfg.key_aim3 = vk,
                    CaptureSlot::Trigger => cfg.key_trigger = vk,
                    CaptureSlot::Recoil => cfg.key_recoil = vk,
                    CaptureSlot::SwitchPart => cfg.key_switch_part = vk,
                    CaptureSlot::KeyF9 => cfg.key_f9 = vk,
                    CaptureSlot::KeyF10 => cfg.key_f10 = vk,
                    CaptureSlot::KeyF4 => cfg.key_f4 = vk,
                    CaptureSlot::KeyPartUp => cfg.key_part_up = vk,
                    CaptureSlot::KeyPartDown => cfg.key_part_down = vk,
                    CaptureSlot::KeyOffsetLeft => cfg.key_offset_left = vk,
                    CaptureSlot::KeyOffsetRight => cfg.key_offset_right = vk,
                    CaptureSlot::SpeedUp => cfg.key_speed_up = vk,
                    CaptureSlot::SpeedDown => cfg.key_speed_down = vk,
                });
                if let Err(err) = self.shared.persist() {
                    crate::logwarn!("[engine] 保存热键失败: {err:#}");
                }
                crate::logln!(
                    "[hotkey] {} 已设为 {}（VK {vk}）",
                    slot.label(),
                    input::vk_name(vk)
                );
                if let Ok(mut result) = self.shared.capture_result.lock() {
                    *result = Some((slot, vk));
                }
            }
            None => self.shared.keep_capture(slot),
        }
        // Never poll the bound hotkeys in the same frame; the capture needs an
        // untouched key state to diff against.
        std::thread::sleep(Duration::from_millis(8));
        false
    }

    /// Manual part adjustment wins over `强制部位模式`: the target resets
    /// `SwitchMode` in `RuntimeHotkeys.TickAdjustmentHotkeys`, otherwise a
    /// forced centre/head silently overrides the part the user just picked.
    fn set_aim_part(&mut self, part: i32) {
        let forced = self.cfg.switch_mode;
        self.rt.aim_part = part;
        self.cfg.aim_part = part;
        self.cfg.switch_mode = 0;
        self.rt.publish(&self.shared);
        self.shared.update_config(|cfg| cfg.switch_mode = 0);
        if forced != 0 {
            crate::logln!(
                "[aim] 手动调部位 {}（{}），已关闭强制部位模式",
                part,
                crate::aim::part_label(part)
            );
        }
    }

    pub(super) fn handle_edges(&mut self) {
        if self.edge.pressed(self.cfg.key_speed_up) {
            self.rt.speed_x = (self.rt.speed_x + 50).min(20_000);
            self.rt.speed_y = self.rt.speed_x;
            self.rt.publish(&self.shared);
        }
        if self.edge.pressed(self.cfg.key_speed_down) {
            self.rt.speed_x = (self.rt.speed_x - 50).max(10);
            self.rt.speed_y = self.rt.speed_x;
            self.rt.publish(&self.shared);
        }
        // `myclass` bounds the part switch at -5..=5 (`num > -5` / `num < 5`).
        // `myclass.cs:6041-6048` writes the new part into both 瞄准部位 and
        // 瞄准部位2; without that the hotkey-1 aim and the hotkey-2 aim end up on
        // different body parts.
        if self.edge.pressed(self.cfg.key_part_up) {
            self.set_aim_part(crate::aim::cycle_part_level(self.rt.aim_part, true));
        }
        if self.edge.pressed(self.cfg.key_part_down) {
            self.set_aim_part(crate::aim::cycle_part_level(self.rt.aim_part, false));
        }
        if self.edge.pressed(self.cfg.key_switch_part) {
            self.set_aim_part(if self.rt.aim_part >= 5 {
                -5
            } else {
                self.rt.aim_part + 1
            });
        }
        if self.edge.pressed(self.cfg.key_offset_left) {
            self.rt.offset_x -= 1;
            self.rt.publish(&self.shared);
        }
        if self.edge.pressed(self.cfg.key_offset_right) {
            self.rt.offset_x += 1;
            self.rt.publish(&self.shared);
        }
        // 左键绑成压枪热键时按「按住开火即压枪」处理（`output::recoil_enabled`）；
        // 这里再按切换会让每次点射把开关翻转一次，表现为时压时不压。
        if self.cfg.key_recoil != 1 && self.edge.pressed(self.cfg.key_recoil) {
            self.rt.recoil_on = !self.rt.recoil_on;
            self.rt.publish(&self.shared);
        }
        if self.edge.pressed(self.cfg.key_trigger) {
            self.rt.trigger_on = !self.rt.trigger_on;
        }
    }
}
