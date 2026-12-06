//! Configuration model.
//!
//! Field names are kept identical to the JSON keys written by the original
//! `IVE.exe` (Newtonsoft.Json, Chinese keys) so an existing configuration file
//! can be reused as-is. Unknown keys are ignored, missing keys fall back to the
//! defaults below.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Mouse output backends. Mirrors the original `InputMethod` enum / `移动方式`.
pub const MOVE_SENDINPUT: i32 = 1;
pub const MOVE_GHUB: i32 = 2;
pub const MOVE_KMBOX: i32 = 3;
pub const MOVE_MAKCU: i32 = 4;
pub const MOVE_GVINPUT: i32 = 5;
pub const MOVE_HIDMAESTRO: i32 = 6;
pub const MOVE_EXTERNAL_HID: i32 = 7;

/// Disguise modes for the main window / overlay title.
pub const DISGUISE_OFF: i32 = 0;
pub const DISGUISE_SYSTEM_MONITOR: i32 = 1;
pub const DISGUISE_RANDOM: i32 = 2;

pub fn disguise_label(mode: i32) -> &'static str {
    match mode {
        DISGUISE_SYSTEM_MONITOR => "System Monitor",
        DISGUISE_RANDOM => "随机辅助工具",
        _ => "关闭",
    }
}

/// Human readable backend name, shared by the engine log and the UI.
pub fn move_method_label(method: i32) -> &'static str {
    match method {
        MOVE_GHUB => "G HUB",
        MOVE_KMBOX => "KMBox",
        MOVE_MAKCU => "MAKCU",
        MOVE_GVINPUT => "GVInput",
        MOVE_HIDMAESTRO => "HIDMaestro",
        MOVE_EXTERNAL_HID => "外部 HID",
        _ => "Win32",
    }
}

/// Inference backends. Mirrors `推理方式`.
pub const DEVICE_CPU: i32 = 0;
pub const DEVICE_DML: i32 = 1;
pub const DEVICE_TENSORRT: i32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    // ----- field of view / speeds -------------------------------------------------
    #[serde(rename = "VFOV")]
    pub vfov: f32,
    /// Per-hotkey FOV radius, in percent of the capture size.
    #[serde(rename = "热键1范围")]
    pub range_hotkey1: i32,
    #[serde(rename = "热键2范围")]
    pub range_hotkey2: i32,
    #[serde(rename = "狙击范围")]
    pub sniper_range: i32,
    /// Mouse counts per PI radians, horizontal / vertical.
    #[serde(rename = "水平移动速度")]
    pub speed_x: i32,
    #[serde(rename = "垂直移动速度")]
    pub speed_y: i32,
    #[serde(rename = "水平偏移修正")]
    pub offset_x: i32,

    // ----- aim parts -------------------------------------------------------------
    /// 0 = box centre, otherwise `round(box_height / 10 * part)` above centre.
    #[serde(rename = "瞄准部位")]
    pub aim_part: i32,
    #[serde(rename = "瞄准部位2")]
    pub aim_part2: i32,
    #[serde(rename = "狙击部位")]
    pub sniper_part: i32,
    /// 0 = hold to aim, 1 = toggle.
    #[serde(rename = "瞄准方式")]
    pub aim_mode: i32,
    /// Edge `AimHotkeyCycle`: 1 primary only, 2 special only, 3 both.
    #[serde(rename = "瞄准热键循环", default = "defaults::aim_hotkey_cycle_default")]
    pub aim_hotkey_cycle: i32,
    #[serde(rename = "扳机瞄准部位")]
    pub trigger_part: i32,
    /// Edge `AimPart2Follow`: hotkey 2 follows `瞄准部位` instead of `瞄准部位2`.
    #[serde(rename = "瞄准部位2跟随", default = "defaults::default_true")]
    pub aim_part2_follow: bool,
    /// Edge `AimPart3Follow`: sniper follows `瞄准部位` instead of `狙击部位`.
    #[serde(rename = "狙击部位跟随", default)]
    pub sniper_follow: bool,
    /// Edge `SwitchMode`: 0 off, 1 force head, 2 force centre, 3 force legs.
    #[serde(rename = "强制部位模式", default)]
    pub switch_mode: i32,
    /// 收敛档位 1..20：1..10 对应目标原版 0.06..0.87，11..20 细分到 0.98。
    #[serde(rename = "拉枪档位", default = "defaults::aim_speed_level_default")]
    pub aim_speed_level: i32,

    // ----- hotkeys ---------------------------------------------------------------
    #[serde(rename = "自瞄热键1")]
    pub key_aim1: i32,
    #[serde(rename = "自瞄热键2")]
    pub key_aim2: i32,
    #[serde(rename = "自瞄热键3")]
    pub key_aim3: i32,
    #[serde(rename = "扳机热键")]
    pub key_trigger: i32,
    #[serde(rename = "压枪热键")]
    pub key_recoil: i32,
    #[serde(rename = "切换头胸腿热键")]
    pub key_switch_part: i32,
    /// 旧版双键组合修饰键，仅为兼容旧配置保留，不再参与瞄准。
    /// UI 开关：开 = 热键1+热键2，关 = 只热键1；与 `瞄准热键循环` 同步。
    #[serde(rename = "双键自瞄", default)]
    pub dual_aim: bool,
    #[serde(rename = "F9热键")]
    pub key_f9: i32,
    #[serde(rename = "F10热键")]
    pub key_f10: i32,
    #[serde(rename = "F4热键")]
    pub key_f4: i32,
    #[serde(rename = "速度热键")]
    pub key_speed_up: i32,
    #[serde(rename = "速度减少热键")]
    pub key_speed_down: i32,
    #[serde(rename = "部位上切换热键")]
    pub key_part_up: i32,
    #[serde(rename = "部位下切换热键")]
    pub key_part_down: i32,
    #[serde(rename = "偏移左热键")]
    pub key_offset_left: i32,
    #[serde(rename = "偏移右热键")]
    pub key_offset_right: i32,

    // ----- loop / model ----------------------------------------------------------
    #[serde(rename = "线程延时")]
    pub loop_delay_ms: i32,
    #[serde(rename = "置信度")]
    pub confidence: f32,
    /// 0 = GDI (centre square via BitBlt), 1 = DXGI Desktop Duplication. Missing
    /// keys fall back to `Config::default()` (DXGI) rather than to GDI.
    #[serde(rename = "截屏方式")]
    pub capture_method: i32,
    /// Capture this many times the model input, then downscale. `1.0` reproduces
    /// the original (the model sees exactly the centre 320 px); `3.0` triples the
    /// visible area at the cost of smaller targets.
    #[serde(rename = "捕获倍率", default = "defaults::capture_scale_default")]
    pub capture_scale: f32,
    #[serde(rename = "推理方式")]
    pub device: i32,
    #[serde(rename = "GPU设备索引")]
    pub gpu_index: i32,
    #[serde(rename = "当前模型")]
    pub current_model: String,
    #[serde(rename = "类别筛选")]
    pub class_filter: BTreeMap<String, bool>,

    // ----- movement backend ------------------------------------------------------
    #[serde(rename = "移动方式")]
    pub move_method: i32,
    /// 0 = `mouse_event` (original, survives SendInput hooks), 1 = `SendInput`.
    #[serde(rename = "Win32输出", default)]
    pub win32_output: i32,
    /// KMBox / MAKCU pacing budget in ms (original `KmnetMs`, default 10).
    #[serde(rename = "kmnetms", alias = "kmnetMs", default = "defaults::kmnet_ms_default")]
    pub kmnet_ms: i32,
    #[serde(rename = "kmnetip", alias = "kmnetIp", default = "defaults::kmnet_ip_default")]
    pub kmnet_ip: String,
    #[serde(rename = "kmnetport", alias = "kmnetPort", default = "defaults::kmnet_port_default")]
    pub kmnet_port: i32,
    #[serde(rename = "kmnetuuid", alias = "kmnetUuid", default = "defaults::kmnet_uuid_default")]
    pub kmnet_uuid: String,
    /// MAKCU serial port number (original `MakcuComPort`, default 1).
    #[serde(rename = "makcuComPort", default = "defaults::makcu_com_port_default")]
    pub makcu_com_port: i32,

    // ----- recoil / trigger ------------------------------------------------------
    #[serde(rename = "开启压枪")]
    pub recoil_enabled: bool,
    /// 每个处理帧 `max(1, 强度/3)` 像素，与目标原版一致：帧率越高，单位
    /// 时间压得越多；没有起转/横向/亚像素状态。
    #[serde(rename = "压枪强度")]
    pub recoil_strength: i32,
    /// 0 = off, 1 = hold, 2 = toggle.
    #[serde(rename = "扳机模式")]
    pub trigger_mode: i32,
    #[serde(rename = "狙击扳机延时")]
    pub sniper_trigger_delay: i32,
    #[serde(rename = "扳机范围")]
    pub trigger_range: i32,

    // ----- overlay ---------------------------------------------------------------
    #[serde(rename = "透视开")]
    pub overlay_enabled: bool,
    #[serde(rename = "方框目标颜色")]
    pub overlay_target_color: String,
    #[serde(rename = "方框普通颜色")]
    pub overlay_normal_color: String,
    #[serde(rename = "方框线条粗细")]
    pub overlay_thickness: i32,
    #[serde(rename = "方框样式")]
    pub overlay_style: i32,
    #[serde(rename = "方框透明度")]
    pub overlay_opacity: f32,
    #[serde(rename = "显示距离")]
    pub overlay_show_distance: bool,
    /// 0 = off, 1 = `System Monitor`, 2 = random helper title (original
    /// `OverlayWindow` title pool).
    #[serde(rename = "伪装方式", default = "defaults::disguise_default")]
    pub disguise: i32,
    /// 只画锁定目标: original `OverlayOnlyTarget`.
    #[serde(rename = "只画锁定目标", default)]
    pub overlay_only_target: bool,

    // ----- box prediction (overlay only, does not affect aiming) -----------------
    /// 屏幕像素：误差小于它就不再输出，用来压住「已经贴上去之后」的抖动。
    /// 注意是屏幕像素，不是模型像素——`捕获倍率 2.0` 时模型 2 px 是屏幕 4 px。
    #[serde(rename = "瞄准死区", default = "defaults::deadzone_default")]
    pub aim_deadzone: i32,
    /// 锁定吸附强度（%）：缩放粘性牵绳（48–96 px）与旧目标分数容忍
    /// （1.0–1.75×）。100 % 复现原版常数；不参与瞄准输出的闭环增益。
    #[serde(rename = "吸附强度", default = "defaults::adsorb_default")]
    pub aim_adsorb: i32,
    /// Upper bound for one frame's output; `0` disables the clamp. Overshoot on a
    /// fast sensitivity swing is what makes the crosshair jump past the target and
    /// come back.
    #[serde(rename = "最大步长", default = "defaults::max_step_default")]
    pub aim_max_step: i32,
    /// Bumped when the aim formula changes meaning. `2` = focal length uses the
    /// capture side (see README); configs written before that had `speed` tuned
    /// against a 6× narrower angle, so they are rescaled once on load.
    #[serde(rename = "公式版本", default)]
    pub formula_version: i32,

    #[serde(rename = "预测模式")]
    pub predict_mode: i32,
    #[serde(rename = "预测强度")]
    pub predict_strength: i32,
    #[serde(rename = "平滑度")]
    pub smooth: i32,

    // ----- rust-only extensions --------------------------------------------------
    /// ONNX model file. Empty = derive from `当前模型` (built-in model names are
    /// not embedded in the Rust build, so a file is required).
    #[serde(rename = "模型路径")]
    pub model_path: String,
    /// `auto` | `v5` | `v8` | `yolo11`.
    #[serde(rename = "模型类型")]
    pub model_type: String,
    /// 0 = automatic. A positive size selects a dynamic input or must match a fixed input.
    #[serde(rename = "图像尺寸")]
    pub image_size: i32,
    /// Optional game window title substring; empty = primary screen centre.
    #[serde(rename = "窗口标题")]
    pub window_title: String,
    /// Target frame interval in milliseconds; 0 = unthrottled (the loop is paced
    /// by capture + inference), falling back to `线程延时` when that is set.
    #[serde(rename = "帧间隔")]
    pub frame_interval_ms: i32,

    /// Random ±N pixel jitter added to every aim output; 0 disables it.
    #[serde(rename = "瞄准抖动", default)]
    pub aim_jitter: i32,
    /// 人味：每步速度系数的对数正态 σ（%）。原版 `HumanizeTimingSigmaPct`。
    #[serde(rename = "人味抖动", default = "defaults::humanize_sigma_default")]
    pub humanize_sigma: i32,
    /// 人味：每帧触发一次 1~4% 过冲的概率（%）。原版 `HumanizeOvershootPct`。
    #[serde(rename = "人味过冲", default = "defaults::humanize_overshoot_default")]
    pub humanize_overshoot: i32,
    /// 人味：形状阶段单帧向量上限（px）；0 = 不限。原版 `HumanizeMaxStepPx`。
    #[serde(rename = "人味步长", default = "defaults::humanize_max_step_default")]
    pub humanize_max_step: i32,

    /// Mirrors `ClassFilterManager.IsFilterEnabled`: when false every class is
    /// a valid target and the per-class switches are ignored.
    #[serde(rename = "类别筛选启用", default = "defaults::default_true")]
    pub class_filter_on: bool,
}


mod defaults;
mod io;
