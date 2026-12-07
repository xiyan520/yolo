use super::*;

pub(super) fn default_true() -> bool {
    true
}
impl Default for Config {
    fn default() -> Self {
        Self {
            vfov: 70.19,
            range_hotkey1: 50,
            range_hotkey2: 50,
            sniper_range: 50,
            // 原版 `AppSettings.MoveSpeedH/V`。速度只用来推档位：
            // 1740 → 5 档 → 收敛比 0.42（与原先默认档位一致）。
            speed_x: 1740,
            speed_y: 2013,
            offset_x: 0,

            aim_part: 0,
            aim_part2: 0,
            sniper_part: 4,
            aim_mode: 0,
            aim_hotkey_cycle: aim_hotkey_cycle_default(),
            trigger_part: 0,
            aim_part2_follow: true,
            sniper_follow: false,
            switch_mode: 0,
            aim_speed_level: aim_speed_level_default(),

            key_aim1: 2, // VK_RBUTTON
            key_aim2: 1, // VK_LBUTTON；程序合成的左键不会触发自瞄
            key_aim3: -1,
            key_trigger: -1,
            key_recoil: -1,
            key_switch_part: 116, // VK_F5
            dual_aim: false,
            key_f9: 120,
            key_f10: 121,
            key_f4: 115,
            key_speed_up: -1,
            key_speed_down: -1,
            // The original binds the arrow keys by default
            // (`rlUzrcFjkjWwpBuzcLhibdyAqfTG = 38`, `ImhBiRmfVxjYEvNNPBOjaJAEJClj = 40`,
            // `hDIqaLwhTtqPQATMAzuHKaTwftCX = 37`, `jRrQFdncLVBlJgRzWtrPYDKjNGAV = 39`).
            key_part_up: 38,
            key_part_down: 40,
            key_offset_left: 37,
            key_offset_right: 39,

            loop_delay_ms: 0,
            confidence: 0.45,
            // DXGI duplicates the desktop and crops on the GPU: measured ~1 ms per
            // 640x640 frame against 5–6 ms for a GDI BitBlt. Falls back to GDI by
            // itself when duplication is unavailable.
            capture_method: 1,
            capture_scale: 1.0,
            device: DEVICE_DML,
            gpu_index: 0,
            current_model: String::new(),
            class_filter: BTreeMap::new(),

            move_method: MOVE_SENDINPUT,
            win32_output: 0,
            kmnet_ms: kmnet_ms_default(),
            kmnet_ip: kmnet_ip_default(),
            kmnet_port: kmnet_port_default(),
            kmnet_uuid: kmnet_uuid_default(),
            makcu_com_port: makcu_com_port_default(),

            recoil_enabled: false,
            recoil_strength: 30,
            trigger_mode: 0,
            sniper_trigger_delay: 60,
            trigger_range: 50,

            overlay_enabled: false,
            overlay_target_color: "#FF0000".to_string(),
            overlay_normal_color: "#00FF00".to_string(),
            overlay_thickness: 2,
            overlay_style: 0,
            overlay_opacity: 1.0,
            overlay_show_distance: false,
            disguise: disguise_default(),
            overlay_only_target: false,
            ui_bg_color: ui_bg_color_default(),
            ui_scene_color: ui_scene_color_default(),
            glass_mode: GLASS_AUTO,
            glass_adaptive: glass_adaptive_default(),
            glass_env: GLASS_ENV_DEFAULT,
            glass_contrast: GLASS_CONTRAST_DEFAULT,
            glass_opacity: GLASS_OPACITY_DEFAULT,
            glass_tint: GLASS_TINT_DEFAULT,
            glass_highlight: GLASS_HIGHLIGHT_DEFAULT,
            glass_shadow: GLASS_SHADOW_DEFAULT,
            glass_transition: GLASS_TRANSITION_DEFAULT,
            glass_blur: GLASS_BLUR_DEFAULT,
            glass_refraction: GLASS_REFRACTION_DEFAULT,
            glass_saturation: GLASS_SATURATION_DEFAULT,

            aim_deadzone: deadzone_default(),
            aim_adsorb: adsorb_default(),
            aim_max_step: max_step_default(),
            formula_version: 3,
            predict_mode: 0,
            predict_strength: 50,
            smooth: 80,

            model_path: "model.onnx".to_string(),
            model_type: "auto".to_string(),
            image_size: 0,
            window_title: String::new(),
            frame_interval_ms: 0,

            class_filter_on: true,
            aim_jitter: 0,
            humanize_sigma: humanize_sigma_default(),
            humanize_overshoot: humanize_overshoot_default(),
            humanize_max_step: humanize_max_step_default(),
        }
    }
}

pub(super) fn disguise_default() -> i32 {
    1
}

pub(super) fn ui_bg_color_default() -> String {
    "#E4ECEB".to_string()
}

pub(super) fn ui_scene_color_default() -> String {
    "#1B353E".to_string()
}

pub(super) fn kmnet_ms_default() -> i32 {
    10
}

pub(super) fn kmnet_ip_default() -> String {
    "192.168.2.188".to_string()
}

pub(super) fn kmnet_port_default() -> i32 {
    8088
}

pub(super) fn kmnet_uuid_default() -> String {
    "529C5C53".to_string()
}

pub(super) fn glass_adaptive_default() -> bool {
    true
}

pub(super) fn glass_env_default() -> i32 {
    GLASS_ENV_DEFAULT
}
pub(super) fn glass_contrast_default() -> i32 {
    GLASS_CONTRAST_DEFAULT
}
pub(super) fn glass_opacity_default() -> i32 {
    GLASS_OPACITY_DEFAULT
}
pub(super) fn glass_tint_default() -> i32 {
    GLASS_TINT_DEFAULT
}
pub(super) fn glass_highlight_default() -> i32 {
    GLASS_HIGHLIGHT_DEFAULT
}
pub(super) fn glass_shadow_default() -> i32 {
    GLASS_SHADOW_DEFAULT
}
pub(super) fn glass_transition_default() -> i32 {
    GLASS_TRANSITION_DEFAULT
}

pub(super) fn glass_blur_default() -> i32 {
    GLASS_BLUR_DEFAULT
}
pub(super) fn glass_refraction_default() -> i32 {
    GLASS_REFRACTION_DEFAULT
}
pub(super) fn glass_saturation_default() -> i32 {
    GLASS_SATURATION_DEFAULT
}

pub(super) fn makcu_com_port_default() -> i32 {
    1
}

pub(super) fn capture_scale_default() -> f32 {
    1.0
}

pub(super) fn deadzone_default() -> i32 {
    2
}

pub(super) fn max_step_default() -> i32 {
    0
}

/// 锁定吸附强度：100 % = 原版粘性牵绳（96 px / 1.75× 分数容忍）。
pub(super) fn adsorb_default() -> i32 {
    100
}

pub(super) fn aim_speed_level_default() -> i32 {
    5
}

pub(super) fn aim_hotkey_cycle_default() -> i32 {
    3
}

/// 原版 `HumanizeTimingSigmaPct = 20`。
pub(super) fn humanize_sigma_default() -> i32 {
    20
}

/// 原版 `HumanizeOvershootPct = 3`。
pub(super) fn humanize_overshoot_default() -> i32 {
    3
}

/// 原版 `HumanizeMaxStepPx = 55`，ive-rs 的形状阶段一直用 160，保持行为不变。
pub(super) fn humanize_max_step_default() -> i32 {
    160
}
