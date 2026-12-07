//! Motion tokens and the system animation preference.
//!
//! GPUI draws moving surfaces independently of layout. Windows' client-area
//! animation preference also controls paint-driven UI motion.

use std::cell::Cell;
use std::time::{Duration, Instant};

pub const MICRO_MS: u64 = 80;
pub const PRESS_MS: u64 = 110;
pub const REVEAL_MS: u64 = 280;
pub const PRESS_COMPRESSION: f32 = 0.035;
pub const POINTER_RETURN: f32 = 6.0;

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
    static PREVIEW_REDUCED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *PREVIEW_REDUCED.get_or_init(|| std::env::var_os("IVE_UI_REDUCED_MOTION").is_some()) {
        return false;
    }
    thread_local! {
        static MOTION: Cell<Option<(Instant, bool)>> = const { Cell::new(None) };
    }
    MOTION.with(|cached| {
        let now = Instant::now();
        if let Some((last, enabled)) = cached.get() {
            if now.duration_since(last) < Duration::from_millis(250) {
                return enabled;
            }
        }
        let enabled = query_system();
        cached.set(Some((now, enabled)));
        enabled
    })
}

/// Refresh accessibility preferences at the same cadence as the idle UI.
pub(super) fn transparency() -> bool {
    use std::cell::RefCell;
    use std::time::Instant;
    use windows::UI::ViewManagement::UISettings;

    thread_local! {
        static SETTINGS: RefCell<Option<(UISettings, Instant, bool)>> = const { RefCell::new(None) };
    }
    SETTINGS.with(|cached| {
        let mut cached = cached.borrow_mut();
        let now = Instant::now();
        if let Some((settings, updated, enabled)) = &mut *cached {
            if now.duration_since(*updated) >= Duration::from_millis(250) {
                *enabled = settings.AdvancedEffectsEnabled().unwrap_or(*enabled);
                *updated = now;
            }
            return *enabled;
        }
        let Ok(settings) = UISettings::new() else {
            return true;
        };
        let enabled = settings.AdvancedEffectsEnabled().unwrap_or(true);
        *cached = Some((settings, now, enabled));
        enabled
    })
}

pub(super) fn mouse_supports_hover() -> bool {
    use windows::Win32::UI::Input::{
        GetCurrentInputMessageSource, IMDT_MOUSE, INPUT_MESSAGE_SOURCE,
    };
    let mut source = INPUT_MESSAGE_SOURCE::default();
    (unsafe { GetCurrentInputMessageSource(&mut source) }).is_ok()
        && source.deviceType == IMDT_MOUSE
}

pub const LOADING_MS: f32 = 900.0;
