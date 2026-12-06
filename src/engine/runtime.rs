use super::*;

use super::session::window_client_size;

pub(super) struct Runtime {
    pub(super) speed_x: i32,
    pub(super) speed_y: i32,
    pub(super) offset_x: i32,
    pub(super) aim_part: i32,
    pub(super) recoil_on: bool,
    pub(super) overlay_on: bool,
    pub(super) aim_toggle: bool,
    pub(super) aim_primary_held: bool,
    pub(super) trigger_on: bool,
    /// Last `Shared::config_gen` this runtime has seen.
    pub(super) config_gen: u64,
    /// Tracker id of the target the previous frame aimed at. A handover starts a
    /// fresh campaign; the port only logs it now that the gain is fixed.
    pub(super) aim_prev_target: Option<u64>,
    /// 当前生效的瞄准部位 / 获取半径。全部瞄准热键松开后沿用最后一次的值，
    /// 避免锁定参数在松键的瞬间退回热键1，导致同一次锁定被换一套评分。
    pub(super) aim_part_active: i32,
    pub(super) aim_range_active: i32,
    /// 瞄准输出的亚像素累加器：不足 1 counts 的余量攒到下一帧，
    /// 避免高帧率下「每帧都不足 1 就都不发」，准星停在目标旁边。
    pub(super) move_carry: (f32, f32),
    /// 跟随时平滑后的瞄准点（误差大直接跳，误差小阻尼跟随）。
    pub(super) follow_point: Option<(f32, f32)>,
    /// 上一帧真正交给鼠标线程的 counts（瞄准 + 压枪）。我们是开环假设
    /// counts ≈ 采集像素；这一帧的相机位移就是它的反向。画面位移估计失败
    /// （快速拉枪时整帧背景都在动）时用它当兜底，免得把自己的拉枪当成目标
    /// 速度，生成一个反向提前量。
    pub(super) last_sent: (i32, i32),
    /// 热键2 冲突提示只打一次。
    pub(super) hotkey2_warned: bool,
}

impl Runtime {
    pub(super) fn from_config(cfg: &Config) -> Self {
        Self {
            speed_x: cfg.speed_x,
            speed_y: cfg.speed_y,
            offset_x: cfg.offset_x,
            aim_part: cfg.aim_part,
            recoil_on: cfg.recoil_enabled,
            overlay_on: cfg.overlay_enabled,
            aim_toggle: false,
            aim_primary_held: false,
            trigger_on: true,
            config_gen: 0,
            move_carry: (0.0, 0.0),
            follow_point: None,
            last_sent: (0, 0),
            hotkey2_warned: false,
            aim_prev_target: None,
            aim_part_active: cfg.aim_part,
            aim_range_active: cfg.range_hotkey1,
        }
    }

    /// Refreshes the live knobs from the config without rebuilding the session.
    /// Hotkey edits made by the engine itself are written back through
    /// `publish`, so this is idempotent.
    pub(super) fn apply_from(&mut self, cfg: &Config) {
        self.speed_x = cfg.speed_x;
        self.speed_y = cfg.speed_y;
        self.offset_x = cfg.offset_x.clamp(-5, 5);
        self.aim_part = cfg.aim_part.clamp(-5, 5);
        self.recoil_on = cfg.recoil_enabled;
        self.overlay_on = cfg.overlay_enabled;
    }

    pub(super) fn reset_aim_motion(&mut self) {
        self.follow_point = None;
        self.move_carry = (0.0, 0.0);
    }

    pub(super) fn primary_active(&mut self, held: bool, toggle: bool, sniper: bool) -> bool {
        let rising = held && !self.aim_primary_held;
        self.aim_primary_held = held;
        if !toggle {
            self.aim_toggle = false;
            return held;
        }
        if rising && !sniper {
            self.aim_toggle = !self.aim_toggle;
        }
        self.aim_toggle
    }

    pub(super) fn publish(&self, shared: &Shared) {
        shared.update_config(|cfg| {
            cfg.speed_x = self.speed_x;
            cfg.speed_y = self.speed_y;
            cfg.aim_speed_level = Config::level_from_speed(self.speed_x);
            cfg.offset_x = self.offset_x;
            cfg.aim_part = self.aim_part;
            // `瞄准部位2` stays as a compatibility field for original configs; it
            // only follows the main part while the target-style follow flag is on.
            if cfg.aim_part2_follow {
                cfg.aim_part2 = self.aim_part;
            }
            cfg.recoil_enabled = self.recoil_on;
            cfg.overlay_enabled = self.overlay_on;
        });
    }
}

#[derive(Default)]
pub(super) struct Edge {
    pub(super) last: std::collections::HashMap<i32, bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_toggle_tracks_the_complete_binding_edge() {
        let mut runtime = Runtime::from_config(&Config::default());
        assert!(!runtime.primary_active(false, true, false));
        assert!(runtime.primary_active(true, true, false));
        assert!(runtime.primary_active(true, true, false));
        assert!(runtime.primary_active(false, true, false));
        assert!(!runtime.primary_active(true, true, false));
    }
}

impl Edge {
    pub(super) fn pressed(&mut self, vk: i32) -> bool {
        if vk <= 0 {
            return false;
        }
        let down = key_down(vk);
        let previous = self.last.insert(vk, down).unwrap_or(false);
        down && !previous
    }
}

pub(super) struct Anchor {
    pub(super) hwnd: Option<windows::Win32::Foundation::HWND>,
    pub(super) center: (i32, i32),
    pub(super) size: (i32, i32),
    pub(super) lost_reported: bool,
}

impl Anchor {
    pub(super) fn resolve(cfg: &Config) -> Self {
        let screen = primary_size();
        if !cfg.window_title.trim().is_empty() {
            if let Some(hwnd) = find_window(&cfg.window_title) {
                crate::logln!("[anchor] bound to window '{}'", cfg.window_title);
                if let Some(center) = client_center(hwnd) {
                    let size = window_client_size(hwnd).unwrap_or(screen);
                    return Self {
                        hwnd: Some(hwnd),
                        center,
                        size,
                        lost_reported: false,
                    };
                }
            } else {
                crate::logwarn!(
                    "[anchor] window '{}' not found, using screen centre",
                    cfg.window_title
                );
            }
        }
        Self {
            hwnd: None,
            center: (screen.0 / 2, screen.1 / 2),
            size: screen,
            lost_reported: false,
        }
    }

    pub(super) fn refresh(&mut self) {
        let Some(hwnd) = self.hwnd else {
            return;
        };
        match client_center(hwnd) {
            Some(center) => {
                self.center = center;
                if let Some(size) = window_client_size(hwnd) {
                    self.size = size;
                }
            }
            None => {
                if !self.lost_reported {
                    crate::logwarn!("[anchor] window lost, falling back to screen centre");
                    self.lost_reported = true;
                }
                let screen = primary_size();
                self.hwnd = None;
                self.center = (screen.0 / 2, screen.1 / 2);
                self.size = screen;
            }
        }
    }
}

