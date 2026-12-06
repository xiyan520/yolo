//! Motion tokens and the system animation preference.
//!
//! GPUI's Div has no transform/scale style, so the reference's 0.96 press
//! compression and elastic settle are approximated with immediate opacity /
//! fill changes plus short opacity fades on page, menu and modal entry.
//! Windows' "client area animations" setting is treated as reduced motion:
//! every wrapper below is skipped when it is off.

use std::sync::OnceLock;
use std::time::Duration;

use gpui::Animation;

/// Short feedback / small state change.
pub const FAST_MS: u64 = 160;
/// Menu and local content expansion.
pub const NORMAL_MS: u64 = 240;
/// Page and panel transition.
pub const TRANSITION_MS: u64 = 320;

fn query_system() -> bool {
    use windows::core::BOOL;
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

    let mut enabled = BOOL(1);
    let result = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut enabled as *mut BOOL as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    result.is_ok() && enabled.as_bool()
}

/// Cached Windows "client area animations" preference.
pub fn on() -> bool {
    static ONCE: OnceLock<bool> = OnceLock::new();
    *ONCE.get_or_init(query_system)
}

/// Ease-out quint: the standard entry curve used by the reference.
pub fn enter(duration_ms: u64) -> Animation {
    Animation::new(Duration::from_millis(duration_ms)).with_easing(gpui::ease_out_quint())
}

/// Repeating soft pulse for real loading states (jobs, saves).
pub fn pulse() -> Animation {
    Animation::new(Duration::from_millis(900))
        .repeat()
        .with_easing(gpui::pulsating_between(0.35, 1.0))
}
