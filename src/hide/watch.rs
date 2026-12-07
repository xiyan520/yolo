//! 调试器附着监视（可选，默认关闭）。
//!
//! `IVE_ANTI_ATTACH=1` 时起一个 500 ms 轮询线程：调试端口非零，或
//! `ProcessDebugFlags == 0`，就认为已被附加，立即结束进程，不给分析窗口。
//! 默认不开启，否则自己调试本程序时进程会被直接杀掉。

use std::ffi::c_void;
use std::time::Duration;

use windows::core::{s, w};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};

const PROCESS_DEBUG_PORT: u32 = 7;
const PROCESS_DEBUG_FLAGS: u32 = 31;

pub fn spawn_attach_watch() {
    if std::env::var_os("IVE_ANTI_ATTACH").is_none() {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name(crate::hide::thread_name())
        .spawn(|| loop {
            std::thread::sleep(Duration::from_millis(500));
            if attached() {
                crate::logwarn!("[sys] 检测到调试器附加，结束进程");
                unsafe {
                    let _ = TerminateProcess(GetCurrentProcess(), 0xDEAD);
                }
                std::process::exit(0xDEAD);
            }
        });
    if spawned.is_err() {
        crate::logwarn!("[sys] 调试器监视线程启动失败");
    }
}

fn attached() -> bool {
    debug_port() != 0 || debug_flags() == 0
}

fn debug_port() -> usize {
    let mut value = 0usize;
    let size = std::mem::size_of::<usize>() as u32;
    if !query(PROCESS_DEBUG_PORT, &mut value as *mut usize as *mut c_void, size) {
        return 0;
    }
    value
}

fn debug_flags() -> u32 {
    let mut value = 1u32;
    if !query(PROCESS_DEBUG_FLAGS, &mut value as *mut u32 as *mut c_void, 4) {
        return 1;
    }
    value
}

fn query(class: u32, buffer: *mut c_void, size: u32) -> bool {
    unsafe {
        let Ok(ntdll) = GetModuleHandleW(w!("ntdll.dll")) else {
            return false;
        };
        let Some(entry) = GetProcAddress(ntdll, s!("NtQueryInformationProcess")) else {
            return false;
        };
        type QueryInformationProcess =
            unsafe extern "system" fn(*mut c_void, u32, *mut c_void, u32, *mut u32) -> i32;
        let query: QueryInformationProcess = std::mem::transmute(entry);
        let mut returned = 0u32;
        query(
            GetCurrentProcess().0,
            class,
            buffer,
            size,
            &mut returned,
        ) >= 0
    }
}
