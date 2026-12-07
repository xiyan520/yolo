use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use super::*;

impl Config {
    pub fn path() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("config.json")
    }

    /// Loads the configuration, writing the defaults out when the file is absent
    /// or unreadable (the original program silently ignored malformed files too).
    pub fn load_or_create(path: &Path) -> Self {
        let mut cfg = Self::read_or_default(path);
        if cfg.normalize() {
            let _ = cfg.save(path);
        }
        cfg
    }

    /// 档位上限。原版是 10（`ConvergeRatioOf` 的 `Clamp(...,1,10)`）；ive-rs 保留
    /// 自己到 20 的扩展，260/档 的斜率不变。
    pub const MAX_SPEED_LEVEL: i32 = 20;

    /// `myclass` re-binds the arrow keys whenever the stored value is <= 0
    /// (`if (rlUzrcFjkjWwpBuzcLhibdyAqfTG <= 0) ... = 38;`), which is what makes
    /// them work out of the box on a fresh install.
    fn normalize(&mut self) -> bool {
        let mut changed = false;
        if self.formula_version < 3 {
            // v2 rescaled the speeds for a focal length that used the capture side.
            // That model was wrong (the FOV covers the whole screen), so v3 restores
            // the original numbers: 1300 / 1300.
            let near = |value: i32, target: i32| (value - target).abs() <= 60;
            if near(self.speed_x, 333) || near(self.speed_x, 350) {
                self.speed_x = 1300;
            }
            if near(self.speed_y, 148) || near(self.speed_y, 150) {
                self.speed_y = 1300;
            }
            self.formula_version = 3;
            changed = true;
        }
        if self.key_part_up <= 0 {
            self.key_part_up = 38;
            changed = true;
        }
        if self.key_part_down <= 0 {
            self.key_part_down = 40;
            changed = true;
        }
        if self.key_offset_left <= 0 {
            self.key_offset_left = 37;
            changed = true;
        }
        if self.key_offset_right <= 0 {
            self.key_offset_right = 39;
            changed = true;
        }
        let level = if self.aim_speed_level <= 0 {
            5
        } else {
            self.aim_speed_level.clamp(1, 20)
        };
        if level != self.aim_speed_level {
            self.aim_speed_level = level;
            changed = true;
        }
        if !(1..=7).contains(&self.move_method) {
            self.move_method = MOVE_SENDINPUT;
            changed = true;
        }
        if !(DISGUISE_OFF..=DISGUISE_RANDOM).contains(&self.disguise) {
            self.disguise = DISGUISE_SYSTEM_MONITOR;
            changed = true;
        }
        if self.kmnet_ms <= 0 {
            self.kmnet_ms = 10;
            changed = true;
        }
        if self.kmnet_port <= 0 {
            self.kmnet_port = 8088;
            changed = true;
        }
        if self.makcu_com_port <= 0 {
            self.makcu_com_port = 1;
            changed = true;
        }
        if self.formula_version < 4 {
            // v4：`速度` 不再是 px→count 的换算系数，只用来推导唯一的档位
            // （原版 `SyncLevelFromSpeed`）。把当前档位反写回速度，手感不变；
            // 之后调速度就等于调档位。
            self.speed_x = Config::speed_for_level(self.aim_speed_level);
            self.formula_version = 4;
            changed = true;
        }
        // `拉枪档位` 是速度的派生值（UI 的「水平速度」不经过档位步进），
        // 两边不一致时以速度为准并把派生值写回，避免日志/迁移读到旧档位。
        let derived = Self::level_from_speed(self.speed_x);
        if self.aim_speed_level != derived {
            crate::logwarn!(
                "[config] 拉枪档位 {} 与水平速度 {} 不一致，按速度使用 {} 档",
                self.aim_speed_level,
                self.speed_x,
                derived
            );
            self.aim_speed_level = derived;
            changed = true;
        }
        // 热键1/2 共用同一个自瞄范围与瞄准部位：旧配置的第二个值在这里归并，
        // 之后保存的配置不会再出现“热键2范围/瞄准部位2”的独立设置。
        if self.range_hotkey2 != self.range_hotkey1 {
            self.range_hotkey2 = self.range_hotkey1;
            changed = true;
        }
        if self.aim_part2 != self.aim_part || !self.aim_part2_follow {
            self.aim_part2 = self.aim_part;
            self.aim_part2_follow = true;
            changed = true;
        }
        // 推理分辨率固定为自动：实际尺寸由所选模型的内建/保存分辨率决定。
        if self.image_size != 0 {
            self.image_size = 0;
            changed = true;
        }
        if !self.class_filter_on {
            self.class_filter_on = true;
            changed = true;
        }
        let glass_mode = self.glass_mode.clamp(GLASS_AUTO, GLASS_CUSTOM);
        if glass_mode != self.glass_mode {
            self.glass_mode = glass_mode;
            changed = true;
        }
        for (value, min, max) in [
            (&mut self.glass_env, 0, 100),
            (&mut self.glass_contrast, 0, 100),
            (&mut self.glass_opacity, 10, 100),
            (&mut self.glass_tint, 0, 100),
            (&mut self.glass_highlight, 0, 100),
            (&mut self.glass_shadow, 0, 100),
            (&mut self.glass_transition, 180, 420),
            (&mut self.glass_blur, 0, 6),
            (&mut self.glass_refraction, 0, 6),
            (&mut self.glass_saturation, 50, 100),
        ] {
            let clamped = (*value).clamp(min, max);
            if clamped != *value {
                *value = clamped;
                changed = true;
            }
        }
        let adsorb = self.aim_adsorb.clamp(0, 100);
        if adsorb != self.aim_adsorb {
            self.aim_adsorb = adsorb;
            changed = true;
        }
        let sigma = self.humanize_sigma.clamp(0, 40);
        if sigma != self.humanize_sigma {
            self.humanize_sigma = sigma;
            changed = true;
        }
        let overshoot = self.humanize_overshoot.clamp(0, 20);
        if overshoot != self.humanize_overshoot {
            self.humanize_overshoot = overshoot;
            changed = true;
        }
        let max_step = self.humanize_max_step.clamp(0, 200);
        if max_step != self.humanize_max_step {
            self.humanize_max_step = max_step;
            changed = true;
        }
        let switch_mode = self.switch_mode.clamp(0, 3);
        if switch_mode != self.switch_mode {
            self.switch_mode = switch_mode;
            changed = true;
        }
        let cycle = self.aim_hotkey_cycle.clamp(1, 3);
        if cycle != self.aim_hotkey_cycle {
            self.aim_hotkey_cycle = cycle;
            changed = true;
        }
        // `双键自瞄` 是 UI 开关：开 = 热键1+2，关 = 只热键1；与循环值保持一致。
        let dual = self.aim_hotkey_cycle == 3;
        if dual != self.dual_aim {
            self.dual_aim = dual;
            changed = true;
        }
        changed
    }

    fn read_or_default(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Config>(&text) {
                Ok(cfg) => cfg,
                Err(err) => {
                    crate::logwarn!("[config] {err}; falling back to defaults");
                    let cfg = Config::default();
                    let _ = cfg.save(path);
                    cfg
                }
            },
            Err(_) => {
                let cfg = Config::default();
                let _ = cfg.save(path);
                cfg
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let text = serde_json::to_string_pretty(self)?;
        crate::file_io::publish_file(path, text.as_bytes(), true)
            .with_context(|| format!("write {}", path.display()))?;
        Ok(())
    }

    /// Frame interval used by the inference loop.
    /// Inter-frame sleep in milliseconds. `0` means "as fast as capture and
    /// inference allow" — the old fallback of 16 ms capped every model at 62 fps
    /// no matter how cheap it was.
    pub fn frame_interval(&self) -> u64 {
        if self.frame_interval_ms > 0 {
            self.frame_interval_ms as u64
        } else if self.loop_delay_ms > 0 {
            self.loop_delay_ms as u64
        } else {
            0
        }
    }

    /// 唯一的移动速度档位。原版 `AppSettings.SyncLevelFromSpeed`：
    /// `level = round((MoveSpeedH - 700) / 260) + 1`，即 700→1 档、1740→5 档、
    /// 3040→10 档。档位才是全局倍率（`ConvergeRatioOf`），速度数值本身不再
    /// 参与任何像素换算。
    pub fn speed_level(&self) -> i32 {
        Self::level_from_speed(self.speed_x)
    }

    /// `SyncLevelFromSpeed` as a pure function, for callers that are about to
    /// change the speed and must keep the stored `拉枪档位` in sync.
    pub fn level_from_speed(speed: i32) -> i32 {
        (((speed - 700) as f32 / 260.0).round() as i32 + 1).clamp(1, Self::MAX_SPEED_LEVEL)
    }

    /// 档位反解成速度数值（`SyncLevelFromSpeed` 的逆），迁移旧配置时保住手感。
    pub fn speed_for_level(level: i32) -> i32 {
        700 + (level.clamp(1, Self::MAX_SPEED_LEVEL) - 1) * 260
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stale_level_is_replaced_by_the_speed_derived_one() {
        let mut cfg = Config {
            speed_x: 1290,
            aim_speed_level: 20,
            formula_version: 4,
            ..Config::default()
        };
        assert!(cfg.normalize());
        assert_eq!(cfg.speed_level(), 3);
        assert_eq!(cfg.aim_speed_level, 3);
    }

    #[test]
    fn an_old_config_migrates_its_level_into_the_speed_first() {
        let mut cfg = Config {
            speed_x: 1300,
            aim_speed_level: 15,
            formula_version: 3,
            ..Config::default()
        };
        assert!(cfg.normalize());
        assert_eq!(cfg.speed_x, Config::speed_for_level(15));
        assert_eq!(cfg.speed_level(), 15);
        assert_eq!(cfg.aim_speed_level, 15);
    }
}
