use serde::{Deserialize, Serialize};

/// Per-model inference and aiming parameters saved inside `models.json`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ModelParams {
    #[serde(rename = "confidence")]
    pub confidence: f32,
    #[serde(rename = "captureScale")]
    pub capture_scale: f32,
    #[serde(rename = "aimPart")]
    pub aim_part: i32,
    /// `None` 是旧存档：沿用 `aim_part`，保持原有行为。
    #[serde(rename = "aimPart2", default)]
    pub aim_part2: Option<i32>,
    #[serde(rename = "sniperPart")]
    pub sniper_part: i32,
    #[serde(rename = "triggerPart")]
    pub trigger_part: i32,
    #[serde(rename = "aimDeadzone")]
    pub aim_deadzone: i32,
    #[serde(rename = "aimMaxStep")]
    pub aim_max_step: i32,
}

impl Default for ModelParams {
    fn default() -> Self {
        Self {
            confidence: 0.45,
            capture_scale: 1.0,
            aim_part: 0,
            aim_part2: None,
            sniper_part: 4,
            trigger_part: 0,
            aim_deadzone: 2,
            aim_max_step: 0,
        }
    }
}

impl ModelParams {
    pub fn from_config(cfg: &crate::config::Config) -> Self {
        Self {
            confidence: cfg.confidence.clamp(0.05, 0.95),
            capture_scale: cfg.capture_scale.clamp(1.0, 6.0),
            aim_part: cfg.aim_part.clamp(-5, 5),
            aim_part2: Some(cfg.aim_part2.clamp(-5, 5)),
            sniper_part: cfg.sniper_part.clamp(-5, 5),
            trigger_part: cfg.trigger_part.clamp(-5, 5),
            aim_deadzone: cfg.aim_deadzone.clamp(0, 32),
            aim_max_step: cfg.aim_max_step.clamp(0, 400),
        }
    }

    pub fn apply_to(&self, cfg: &mut crate::config::Config) {
        cfg.confidence = self.confidence.clamp(0.05, 0.95);
        cfg.capture_scale = self.capture_scale.clamp(1.0, 6.0);
        cfg.aim_part = self.aim_part.clamp(-5, 5);
        cfg.aim_part2 = self.aim_part2.unwrap_or(self.aim_part).clamp(-5, 5);
        cfg.sniper_part = self.sniper_part.clamp(-5, 5);
        cfg.trigger_part = self.trigger_part.clamp(-5, 5);
        cfg.aim_deadzone = self.aim_deadzone.clamp(0, 32);
        cfg.aim_max_step = self.aim_max_step.clamp(0, 400);
    }
}
