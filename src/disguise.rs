//! Window / process disguise ported from the original `OverlayWindow` and
//! `ProcessHider`.
//!
//! The reference overlay:
//!   * renames itself to a random generic helper title on every load;
//!   * tries `user32!SetClassName` with one of five stock class names — that
//!     export does not exist in user32, so the call always throws and is
//!     swallowed: the class is never actually changed. The table is kept below
//!     as evidence, not as live behaviour;
//!   * ORs `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW |
//!     WS_EX_NOACTIVATE` (0x80000 | 0x20 | 0x80 | 0x8000000) into its styles.
//!     Our overlay already creates the window with exactly those bits.
//!
//! `ProcessHider` opens the current thread and calls
//! `NtSetInformationThread(ThreadHideFromDebugger = 17)`.

use windows::core::{s, w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThreadId, OpenThread, THREAD_ALL_ACCESS,
};
use windows::Win32::UI::WindowsAndMessaging::SetWindowTextW;

/// Main window title used by the original's `System Monitor` theme.
pub const SYSTEM_MONITOR: &str = "System Monitor";

/// Exact `OverlayWindow` title pool.
pub const OVERLAY_TITLES: [&str; 6] = [
    "Helper Tool",
    "System Monitor",
    "Display Helper",
    "Color Adjuster",
    "Screen Overlay",
    "Monitor Tool",
];

/// Exact `OverlayWindow` class pool. The reference's `SetClassName` P/Invoke
/// targets an export that user32 does not have, so this list never takes
/// effect; keep it for fidelity / future experiments.
#[allow(dead_code)]
pub const REFERENCE_CLASS_NAMES: [&str; 5] =
    ["Static", "Button", "Edit", "ScrollBar", "ToolTip"];

/// Real class names this rewrite registers. They are all non-system names, so
/// unlike the original's dead `SetClassName`, the overlay class really changes.
pub const OVERLAY_CLASSES: [&str; 6] = [
    "System Monitor",
    "Helper Tool",
    "Display Helper",
    "Color Adjuster",
    "Screen Overlay",
    "Monitor Tool",
];

pub fn overlay_class(mode: i32) -> &'static str {
    match mode {
        1 => "System Monitor",
        2 => OVERLAY_CLASSES[pick(entropy(), OVERLAY_CLASSES.len())],
        _ => "IveRsOverlay",
    }
}

/// `ThreadHideFromDebugger` information class.
const THREAD_HIDE_FROM_DEBUGGER: u32 = 17;

/// Sidebar brand shown inside the panel.
pub fn brand(mode: i32) -> &'static str {
    if mode == 0 {
        "IVE"
    } else {
        "SYSTEM MONITOR"
    }
}

pub fn brand_subtitle(mode: i32) -> &'static str {
    if mode == 0 {
        "VISION AIM ENGINE"
    } else {
        "SYSTEM MONITOR"
    }
}

pub fn app_title(mode: i32) -> &'static str {
    match mode {
        1 => SYSTEM_MONITOR,
        2 => OVERLAY_TITLES[pick(entropy(), OVERLAY_TITLES.len())],
        _ => "IVE · 视觉推理控制台",
    }
}

pub fn overlay_title(mode: i32) -> &'static str {
    match mode {
        1 => SYSTEM_MONITOR,
        2 => OVERLAY_TITLES[pick(entropy(), OVERLAY_TITLES.len())],
        _ => "IVE Overlay",
    }
}

pub fn apply_overlay_title(hwnd: HWND, mode: i32) {
    set_title(hwnd, overlay_title(mode));
}

fn set_title(hwnd: HWND, title: &str) {
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let _ = unsafe { SetWindowTextW(hwnd, PCWSTR(wide.as_ptr())) };
}

/// Live update after the user changes `伪装方式`.
pub fn retitle(mode: i32) {
    if let Some(hwnd) = crate::winutil::main_window() {
        set_title(hwnd, app_title(mode));
    }
    let overlay = crate::winutil::OVERLAY_HWND.load(std::sync::atomic::Ordering::Relaxed);
    if overlay != 0 {
        apply_overlay_title(HWND(overlay as *mut core::ffi::c_void), mode);
    }
}

/// Mirrors `ProcessHider.HideProcessList`: hide the calling thread from the
/// debugger by opening it with `THREAD_ALL_ACCESS` and setting class 17.
pub fn hide_thread_from_debugger() {
    unsafe {
        let Ok(ntdll) = GetModuleHandleW(w!("ntdll.dll")) else {
            return;
        };
        let Some(proc) = GetProcAddress(ntdll, s!("NtSetInformationThread")) else {
            return;
        };
        type SetInformationThread =
            unsafe extern "system" fn(HANDLE, u32, *mut core::ffi::c_void, u32) -> i32;
        let set: SetInformationThread = std::mem::transmute(proc);
        let Ok(handle) = OpenThread(THREAD_ALL_ACCESS, false, GetCurrentThreadId()) else {
            return;
        };
        let _ = set(
            handle,
            THREAD_HIDE_FROM_DEBUGGER,
            std::ptr::null_mut(),
            0,
        );
        let _ = CloseHandle(handle);
    }
}

/// Complete process-side anti-debug state: hide the calling thread, clear the
/// debug port / flags / object handle, and clear `PEB.BeingDebugged` plus the
/// heap-debug bits in `PEB.NtGlobalFlag`. This makes `CheckRemoteDebuggerPresent`
/// and `NtQueryInformationProcess(ProcessDebugPort/Flags)` report "not debugged".
pub fn hide_process_from_debugger() {
    hide_thread_from_debugger();
    unsafe {
        let Ok(ntdll) = GetModuleHandleW(w!("ntdll.dll")) else {
            return;
        };
        let (Some(set_proc), Some(query_proc)) = (
            GetProcAddress(ntdll, s!("NtSetInformationProcess")),
            GetProcAddress(ntdll, s!("NtQueryInformationProcess")),
        ) else {
            return;
        };
        type SetInformationProcess =
            unsafe extern "system" fn(HANDLE, u32, *mut core::ffi::c_void, u32) -> i32;
        type QueryInformationProcess =
            unsafe extern "system" fn(HANDLE, u32, *mut core::ffi::c_void, u32, *mut u32) -> i32;
        let set_proc: SetInformationProcess = std::mem::transmute(set_proc);
        let query_proc: QueryInformationProcess = std::mem::transmute(query_proc);
        let process = GetCurrentProcess();

        // ProcessDebugPort (7), ProcessDebugFlags (31), ProcessDebugObjectHandle (30).
        let zero: usize = 0;
        let no_debug: u32 = 1;
        let _ = set_proc(process, 7, &zero as *const usize as *mut _, 8);
        let _ = set_proc(process, 31, &no_debug as *const u32 as *mut _, 4);
        let _ = set_proc(process, 30, &zero as *const usize as *mut _, 8);

        // ProcessBasicInformation (0): sizeof(PROCESS_BASIC_INFORMATION) is
        // 6 pointers (48 bytes on x64 / 24 on x86). Passing a larger buffer
        // makes Windows prepend the byte count and shift every field by 8.
        let mut buffer = [0u8; 6 * std::mem::size_of::<usize>()];
        let mut returned = 0u32;
        let status = query_proc(
            process,
            0,
            buffer.as_mut_ptr().cast(),
            buffer.len() as u32,
            &mut returned,
        );
        if status < 0 {
            return;
        }
        let peb = (buffer.as_ptr().add(std::mem::size_of::<usize>()) as *const *mut u8)
            .read_unaligned();
        if peb.is_null() {
            return;
        }
        peb.add(2).write_volatile(0); // PEB.BeingDebugged
        let global_flag_offset = if cfg!(target_pointer_width = "64") { 0xBC } else { 0x68 };
        let global_flag = peb.add(global_flag_offset) as *mut u32;
        global_flag.write_volatile(global_flag.read_volatile() & !0x70);
    }
}

fn entropy() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let local = 0u8;
    let address = &local as *const u8 as usize as u64;
    now ^ address.rotate_left(17) ^ u64::from(std::process::id()).rotate_left(39)
}

/// SplitMix64: the original used `new Random()` (time seeded); this gives the
/// same "different helper name each load" property without a dependency.
fn splitmix64(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = value;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn pick(seed: u64, len: usize) -> usize {
    (splitmix64(seed) % len.max(1) as u64) as usize
}

#[cfg(test)]
mod tests {
    use super::{pick, OVERLAY_CLASSES, OVERLAY_TITLES, REFERENCE_CLASS_NAMES};

    #[test]
    fn title_pick_stays_in_range_and_varies() {
        for seed in 0..64 {
            assert!(pick(seed, OVERLAY_TITLES.len()) < OVERLAY_TITLES.len());
        }
        assert_ne!(pick(1, 6), pick(2, 6));
        assert_eq!(pick(7, 0), 0);
    }

    #[test]
    fn reference_tables_keep_the_original_sizes() {
        assert_eq!(OVERLAY_TITLES.len(), 6);
        assert_eq!(OVERLAY_CLASSES.len(), 6);
        assert_eq!(REFERENCE_CLASS_NAMES.len(), 5);
    }
}
