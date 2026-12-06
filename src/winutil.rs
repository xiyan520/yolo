//! Window visibility toggle (the original's `F9` behaviour) plus anti-cheat
//! process detection helpers.
//!
//! The shipped `IVE.exe` binds `F9热键` (default VK_F9) to hide / restore its own
//! window (`myclass.RFuMISQdyHjnGgskjjZBsHnVQAKJ` and the global-hook twin
//! `CDmVWtREGihwsmEbltJLsXkQbStt`): `Hide()` when visible and not minimised,
//! otherwise `Show() + Activate() + Focus()`. It drives that from a global
//! keyboard hook, so the hotkey keeps working while the window is hidden — this
//! rewrite polls `GetAsyncKeyState` on the engine thread, which has the same
//! property.

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowLongW, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
    SetForegroundWindow, SetWindowDisplayAffinity, ShowWindow, GWL_EXSTYLE, SW_HIDE, SW_SHOWNORMAL,
    WDA_EXCLUDEFROMCAPTURE, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
};

/// HWND of the overlay surface, published by `overlay::Overlay::new` so the
/// main-window search can skip it.
pub static OVERLAY_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

struct Collect {
    pid: u32,
    own: Vec<HWND>,
}

/// Collects this process's candidate top-level windows: visible, not layered
/// (the overlay), not tool windows.
unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let collect = &mut *(lparam.0 as *mut Collect);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid != collect.pid {
        return BOOL(1);
    }
    let overlay = OVERLAY_HWND.load(std::sync::atomic::Ordering::Relaxed);
    if overlay != 0 && hwnd.0 as isize == overlay {
        return BOOL(1);
    }
    let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if style & WS_EX_LAYERED.0 != 0 || style & WS_EX_TOOLWINDOW.0 != 0 {
        return BOOL(1);
    }
    // Only windows with a title are worth toggling; GPUI's helper windows are
    // untitled.
    if GetWindowTextLengthW(hwnd) <= 0 {
        return BOOL(1);
    }
    collect.own.push(hwnd);
    BOOL(1)
}

/// All top-level windows belonging to this process (overlay excluded).
pub fn own_windows() -> Vec<HWND> {
    let mut collect = Collect {
        pid: unsafe { GetCurrentProcessId() },
        own: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_proc),
            LPARAM(&mut collect as *mut Collect as isize),
        );
    }
    collect.own
}

pub fn main_window() -> Option<HWND> {
    own_windows().into_iter().next()
}

/// `F9`: hide when visible, otherwise restore and focus. Returns the new
/// visibility, or `None` when no window was found.
/// Marks every top-level window of this process as excluded from screen capture
/// (`WDA_EXCLUDEFROMCAPTURE`, Windows 10 2004+).
///
/// Without this the detection loop captures *its own* UI whenever the window sits
/// near the screen centre — the model then sees a panel of dark rectangles and
/// reports zero targets, which is indistinguishable from "the model can't see it".
pub fn hide_from_capture_all() -> usize {
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId};

    static mut COUNT: usize = 0;
    unsafe extern "system" fn proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            if SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE).is_ok() {
                COUNT += 1;
            }
        }
        let _ = lparam;
        BOOL(1)
    }

    unsafe {
        COUNT = 0;
        let _ = EnumWindows(Some(proc), LPARAM(0));
        COUNT
    }
}

pub fn toggle_main_window() -> Option<bool> {
    let hwnd = main_window()?;
    let visible = unsafe { IsWindowVisible(hwnd).as_bool() };
    if visible {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        Some(false)
    } else {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(hwnd);
        }
        Some(true)
    }
}
