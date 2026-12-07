//! Backend / disguise / material constants and their display labels.

/// Mouse output backends. Mirrors the original `InputMethod` enum / `移动方式`.
pub const MOVE_SENDINPUT: i32 = 1;
pub const MOVE_GHUB: i32 = 2;
pub const MOVE_KMBOX: i32 = 3;
pub const MOVE_MAKCU: i32 = 4;
pub const MOVE_GVINPUT: i32 = 5;
pub const MOVE_HIDMAESTRO: i32 = 6;
pub const MOVE_EXTERNAL_HID: i32 = 7;

/// Adaptive glass material modes.
pub const GLASS_AUTO: i32 = 0;
pub const GLASS_CLEAR: i32 = 1;
pub const GLASS_TINTED: i32 = 2;
pub const GLASS_FROSTED: i32 = 3;
pub const GLASS_SOLID: i32 = 4;
pub const GLASS_CUSTOM: i32 = 5;

pub const GLASS_ENV_DEFAULT: i32 = 40;
pub const GLASS_CONTRAST_DEFAULT: i32 = 60;
pub const GLASS_OPACITY_DEFAULT: i32 = 70;
pub const GLASS_TINT_DEFAULT: i32 = 30;
pub const GLASS_HIGHLIGHT_DEFAULT: i32 = 55;
pub const GLASS_SHADOW_DEFAULT: i32 = 45;
pub const GLASS_TRANSITION_DEFAULT: i32 = 240;
pub const GLASS_BLUR_DEFAULT: i32 = 2;
pub const GLASS_REFRACTION_DEFAULT: i32 = 4;
pub const GLASS_SATURATION_DEFAULT: i32 = 90;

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

