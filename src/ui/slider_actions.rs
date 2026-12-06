//! Absolute setter shared by every NumericSlider row.

use super::*;
use super::slider_spec::SliderSpec;

impl IveApp {
    pub(super) fn set_number(
        &mut self,
        field: &'static str,
        value: f32,
        spec: SliderSpec,
        is_modal: bool,
        cx: &mut Context<Self>,
    ) {
        let value = spec.sanitize(value);
        if is_modal {
            self.modal_set_number(field, value, cx);
        } else {
            self.config_set_number(field, value, cx);
        }
    }

    fn config_set_number(&mut self, field: &'static str, value: f32, cx: &mut Context<Self>) {
        let i = value.round() as i32;
        self.edit_settings(
            |cfg| match field {
                "image_size" => cfg.image_size = i,
                "confidence" => cfg.confidence = value,
                "vfov" => cfg.vfov = value,
                "speed_x" => {
                    cfg.speed_x = i;
                    cfg.aim_speed_level = Config::level_from_speed(cfg.speed_x);
                }
                "speed_y" => cfg.speed_y = i,
                "frame" => cfg.frame_interval_ms = i,
                "loop_delay" => cfg.loop_delay_ms = i,
                "range1" => cfg.range_hotkey1 = i,
                "range2" => cfg.range_hotkey2 = i,
                "sniper_range" => cfg.sniper_range = i,
                "trigger_range" => cfg.trigger_range = i,
                "aim_part" => {
                    cfg.aim_part = i;
                    if cfg.aim_part2_follow {
                        cfg.aim_part2 = i;
                    }
                    cfg.switch_mode = 0;
                }
                "aim_part2" => {
                    cfg.aim_part2 = i;
                    cfg.switch_mode = 0;
                }
                "sniper_part" => {
                    cfg.sniper_part = i;
                    cfg.switch_mode = 0;
                }
                "trigger_part" => {
                    cfg.trigger_part = i;
                    cfg.switch_mode = 0;
                }
                "offset_x" => cfg.offset_x = i,
                "deadzone" => cfg.aim_deadzone = i,
                "max_step" => cfg.aim_max_step = i,
                "adsorb" => cfg.aim_adsorb = i,
                "aim_speed" => {
                    let level = i.clamp(1, Config::MAX_SPEED_LEVEL);
                    cfg.speed_x = 700 + 260 * (level - 1);
                    cfg.aim_speed_level = level;
                }
                "jitter" => cfg.aim_jitter = i,
                "humanize_sigma" => cfg.humanize_sigma = i,
                "humanize_overshoot" => cfg.humanize_overshoot = i,
                "humanize_step" => cfg.humanize_max_step = i,
                "predict_strength" => cfg.predict_strength = i,
                "smooth" => cfg.smooth = i,
                "recoil" => cfg.recoil_strength = i,
                "thickness" => cfg.overlay_thickness = i,
                "opacity" => cfg.overlay_opacity = (value / 100.0).clamp(0.05, 1.0),
                "trigger_delay" => cfg.sniper_trigger_delay = i,
                "kmnet_ms" => cfg.kmnet_ms = i,
                "kmnet_port" => cfg.kmnet_port = i,
                "makcu_com" => cfg.makcu_com_port = i,
                _ => {}
            },
            false,
            cx,
        );
    }

    fn modal_set_number(&mut self, field: &'static str, value: f32, cx: &mut Context<Self>) {
        let Some(ed) = self.model_editor.as_mut() else {
            return;
        };
        if ed.saving {
            return;
        }
        let i = value.round() as i32;
        match field {
            "image_size" => ed.image_size = i,
            "confidence" => ed.params.confidence = value,
            "aim_part" => ed.params.aim_part = i,
            "aim_part2" => {
                let current = ed.params.aim_part2.unwrap_or(ed.params.aim_part);
                ed.params.aim_part2 = Some((current + (i - current)).clamp(-5, 5));
            }
            "sniper_part" => ed.params.sniper_part = i,
            "trigger_part" => ed.params.trigger_part = i,
            "deadzone" => ed.params.aim_deadzone = i,
            "max_step" => ed.params.aim_max_step = i,
            _ => {}
        }
        ed.dirty = true;
        cx.notify();
    }
}
