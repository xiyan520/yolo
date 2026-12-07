use super::*;

impl IveApp {
    pub(super) fn select_choice(&mut self, field: &'static str, value: i32, cx: &mut Context<Self>) {
        if !self.armed() {
            return;
        }
        self.open_dropdown = None;
        self.edit_settings(
            |cfg| match field {
                "device" => {
                    if crate::backend::cached()
                        .backends
                        .iter()
                        .any(|b| b.available && b.device == value)
                    {
                        cfg.device = value;
                    }
                }
                "move" => cfg.move_method = value.clamp(1, 7),
                "disguise" => cfg.disguise = value.clamp(0, 2),
                "aim_mode" => cfg.aim_mode = value.clamp(0, 1),
                "aim_hotkey_cycle" => cfg.aim_hotkey_cycle = value.clamp(1, 3),
                "trigger_mode" => cfg.trigger_mode = value.clamp(0, 2),
                "aim_part" => {
                    cfg.aim_part = value.clamp(-5, 5);
                    cfg.aim_part2 = cfg.aim_part;
                    cfg.switch_mode = 0;
                }
                "sniper_part" => {
                    cfg.sniper_part = value.clamp(-5, 5);
                    cfg.switch_mode = 0;
                }
                "trigger_part" => {
                    cfg.trigger_part = value.clamp(-5, 5);
                    cfg.switch_mode = 0;
                }
                "predict_mode" => cfg.predict_mode = value.clamp(0, 3),
                "switch_mode" => cfg.switch_mode = value.clamp(0, 3),
                "overlay_style" => cfg.overlay_style = value.clamp(0, 2),
                "glass_mode" => {
                    cfg.glass_mode = value.clamp(crate::config::GLASS_AUTO, crate::config::GLASS_CUSTOM)
                }
                "gpu" => {
                    let count = crate::backend::cached().gpus.len().max(1) as i32;
                    cfg.gpu_index = value.clamp(0, count - 1);
                }
                "capture_method" => cfg.capture_method = value.clamp(0, 2),
                "win32_output" => cfg.win32_output = value.clamp(0, 1),
                "capture_scale" => {
                    if let Some((_, scale, _)) =
                        super::dropdown::SCALE_STEPS.iter().find(|(id, _, _)| *id == value)
                    {
                        cfg.capture_scale = *scale;
                    }
                }
                _ => {}
            },
            false,
            cx,
        );
        if field == "disguise" {
            crate::disguise::retitle(value.clamp(0, 2));
        }
    }

    pub(super) fn toggle_bool(&mut self, field: &'static str, cx: &mut Context<Self>) {
        if field == "infer" {
            if !self.armed() {
                return;
            }
            let next = !self.shared.inferring();
            self.shared.set_inferring(next);
            crate::logln!("[ui] 推理{}", if next { "已开启" } else { "已停止" });
            return self.note(
                if next {
                    "推理已开启"
                } else {
                    "推理已停止"
                },
                false,
                cx,
            );
        }
        self.edit_settings(
            |cfg| match field {
                "recoil" => cfg.recoil_enabled = !cfg.recoil_enabled,
                "overlay" => cfg.overlay_enabled = !cfg.overlay_enabled,
                "overlay_only_target" => cfg.overlay_only_target = !cfg.overlay_only_target,
                "overlay_distance" => cfg.overlay_show_distance = !cfg.overlay_show_distance,
                "dual_aim" => {
                    cfg.dual_aim = !cfg.dual_aim;
                    cfg.aim_hotkey_cycle = if cfg.dual_aim { 3 } else { 1 };
                }
                "sniper_follow" => cfg.sniper_follow = !cfg.sniper_follow,
                "glass_adaptive" => cfg.glass_adaptive = !cfg.glass_adaptive,
                _ => {}
            },
            false,
            cx,
        );
    }
}
