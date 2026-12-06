//! Mouse / keyboard output backends.
//!
//! Two backends mirroring the original `移动方式` switch:
//!   1. `SendInput` / `mouse_event` (user32)
//!   2. Logitech driver (`gh.dll`!`Mach_Move`, loaded at runtime)

use std::mem::size_of;

use windows::core::s;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MOVE, MOUSEINPUT, MOUSE_EVENT_FLAGS,
};

use crate::config::{
    Config, MOVE_EXTERNAL_HID, MOVE_GHUB, MOVE_GVINPUT, MOVE_HIDMAESTRO, MOVE_KMBOX, MOVE_MAKCU,
    MOVE_SENDINPUT,
};
pub use crate::config::move_method_label as method_label;

// ---------------------------------------------------------------------------
// Facade
// ---------------------------------------------------------------------------

pub struct Input {
    pub method: i32,
    win32: Win32Output,
    /// Set when a movement produced no cursor delta at all, i.e. something ate it.
    pub swallowed: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Total movement commands issued, for the periodic ratio log.
    pub moves: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Set when the aim context ends: the worker drops the rest of the current
    /// Bezier curve instead of finishing a pull after the key is released.
    curve_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ghub: Option<GHub>,
    kmbox: Option<kmbox::KmBox>,
    makcu: Option<makcu::Makcu>,
    gvinput: Option<gvinput::GvInput>,
    external_hid: Option<external_hid::ExternalHid>,
    /// `kmnetms`: pacing budget handed to the KMBox / MAKCU backends.
    kmnet_ms: i32,
    left_down: bool,
    /// Whether the synthetic left press went through a hardware backend.
    left_backend_held: bool,
    /// Target `BezierEasing` thread state (random profile hold), one worker.
    bezier: bezier::BezierState,
}

use ghub::GHub;

mod bezier;
mod external_hid;
mod ghub;
mod gvinput;
mod hid;
mod kmbox;
mod makcu;
mod input;
mod keys;
mod win32;

pub use keys::{key_down, snapshot_keys, vk_name};
pub use win32::Win32Output;
