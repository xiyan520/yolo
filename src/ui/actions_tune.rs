use super::*;

impl IveApp {
    pub(super) fn bump(&mut self, field: &'static str, delta: i32, cx: &mut Context<Self>) {
        let active_size = self.shared.status().img_size as i32;
        self.edit_settings(
            |cfg| match field {
                "vfov" => cfg.vfov = (cfg.vfov + delta as f32).clamp(20.0, 170.0),
                "speed_x" => {
                    cfg.speed_x = (cfg.speed_x + delta).clamp(50, 8000);
                    cfg.aim_speed_level = Config::level_from_speed(cfg.speed_x);
                }
                "speed_y" => cfg.speed_y = (cfg.speed_y + delta).clamp(50, 8000),
                "range1" => cfg.range_hotkey1 = (cfg.range_hotkey1 + delta).clamp(10, 200),
                "range2" => cfg.range_hotkey2 = (cfg.range_hotkey2 + delta).clamp(10, 200),
                "sniper_range" => cfg.sniper_range = (cfg.sniper_range + delta).clamp(10, 200),
                "trigger_range" => cfg.trigger_range = (cfg.trigger_range + delta).clamp(10, 200),
                "aim_part" => {
                    cfg.aim_part = (cfg.aim_part + delta).clamp(-5, 5);
                    // Hotkey 1 and 2 share the main part unless 2-follow is off.
                    if cfg.aim_part2_follow {
                        cfg.aim_part2 = cfg.aim_part;
                    }
                    cfg.switch_mode = 0;
                }
                "aim_part2" => {
                    cfg.aim_part2 = (cfg.aim_part2 + delta).clamp(-5, 5);
                    cfg.switch_mode = 0;
                }
                "sniper_part" => {
                    cfg.sniper_part = (cfg.sniper_part + delta).clamp(-5, 5);
                    cfg.switch_mode = 0;
                }
                "trigger_part" => {
                    cfg.trigger_part = (cfg.trigger_part + delta).clamp(-5, 5);
                    cfg.switch_mode = 0;
                }
                "offset_x" => cfg.offset_x = (cfg.offset_x + delta).clamp(-5, 5),
                "recoil" => cfg.recoil_strength = (cfg.recoil_strength + delta).clamp(1, 200),
                "confidence" => {
                    cfg.confidence = (cfg.confidence + delta as f32 / 100.0).clamp(0.05, 0.95)
                }
                "image_size" => {
                    let current = if cfg.image_size > 0 {
                        cfg.image_size
                    } else if active_size > 0 {
                        active_size
                    } else {
                        640
                    };
                    let next = current.saturating_add(delta);
                    cfg.image_size = if next < 160 { 0 } else { next.min(1280) };
                }
                "thickness" => cfg.overlay_thickness = (cfg.overlay_thickness + delta).clamp(1, 8),
                "opacity" => {
                    cfg.overlay_opacity =
                        (cfg.overlay_opacity + delta as f32 / 100.0).clamp(0.05, 1.0)
                }
                "frame" => cfg.frame_interval_ms = (cfg.frame_interval_ms + delta).clamp(0, 100),
                "loop_delay" => cfg.loop_delay_ms = (cfg.loop_delay_ms + delta).clamp(0, 100),
                "kmnet_ms" => cfg.kmnet_ms = (cfg.kmnet_ms + delta).clamp(1, 50),
                "kmnet_port" => cfg.kmnet_port = (cfg.kmnet_port + delta).clamp(1, 65535),
                "makcu_com" => cfg.makcu_com_port = (cfg.makcu_com_port + delta).clamp(1, 256),
                "jitter" => cfg.aim_jitter = (cfg.aim_jitter + delta).clamp(0, 8),
                "deadzone" => cfg.aim_deadzone = (cfg.aim_deadzone + delta).clamp(0, 32),
                "adsorb" => cfg.aim_adsorb = (cfg.aim_adsorb + delta).clamp(0, 100),
                "max_step" => cfg.aim_max_step = (cfg.aim_max_step + delta).clamp(0, 400),
                "predict_strength" => {
                    cfg.predict_strength = (cfg.predict_strength + delta).clamp(0, 100)
                }
                "smooth" => cfg.smooth = (cfg.smooth + delta).clamp(1, 100),
                "humanize_sigma" => cfg.humanize_sigma = (cfg.humanize_sigma + delta).clamp(0, 40),
                "humanize_overshoot" => {
                    cfg.humanize_overshoot = (cfg.humanize_overshoot + delta).clamp(0, 20)
                }
                "humanize_step" => {
                    cfg.humanize_max_step = (cfg.humanize_max_step + delta).clamp(0, 200)
                }
                "aim_speed" => {
                    // 档位是速度的派生值（原版 `SyncLevelFromSpeed`）：拖档位
                    // 等于把「移动速度」按 260/档 移动，两处永远一致。
                    let top = 700 + 260 * (Config::MAX_SPEED_LEVEL - 1);
                    cfg.speed_x = (cfg.speed_x + delta * 260).clamp(700, top);
                    cfg.aim_speed_level = cfg.speed_level();
                }
                "trigger_delay" => {
                    cfg.sniper_trigger_delay = (cfg.sniper_trigger_delay + delta).clamp(10, 500)
                }
                _ => {}
            },
            false,
            cx,
        );
    }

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
                "predict_mode" => cfg.predict_mode = value.clamp(0, 3),
                "switch_mode" => cfg.switch_mode = value.clamp(0, 3),
                "overlay_style" => cfg.overlay_style = value.clamp(0, 2),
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
                "class_filter" => cfg.class_filter_on = !cfg.class_filter_on,
                "dual_aim" => {
                    cfg.dual_aim = !cfg.dual_aim;
                    cfg.aim_hotkey_cycle = if cfg.dual_aim { 3 } else { 1 };
                }
                "aim_part2_follow" => cfg.aim_part2_follow = !cfg.aim_part2_follow,
                "sniper_follow" => cfg.sniper_follow = !cfg.sniper_follow,
                _ => {}
            },
            false,
            cx,
        );
    }
}
