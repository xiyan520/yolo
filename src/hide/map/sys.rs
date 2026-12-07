//! 手动映射用到的 Win32 原语。
//!
//! 全部经 `GetProcAddress` 动态绑定，函数签名按 C ABI 写死：这样不受
//! `windows` crate 里 `Option<*const c_void>` 与裸指针参数的版本差异影响。

use std::ffi::c_void;

use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW, GetProcAddress};
use windows::Win32::System::Threading::GetCurrentProcess;

pub(crate) const MEM_COMMIT: u32 = 0x0000_1000;
pub(crate) const MEM_RESERVE: u32 = 0x0000_2000;
pub(crate) const MEM_RELEASE: u32 = 0x0000_8000;

pub(crate) const PAGE_READONLY: u32 = 0x02;
pub(crate) const PAGE_READWRITE: u32 = 0x04;
pub(crate) const PAGE_EXECUTE_READ: u32 = 0x20;

pub(crate) const TLS_OUT_OF_INDEXES: u32 = u32::MAX;

type VirtualAllocFn = unsafe extern "system" fn(*const c_void, usize, u32, u32) -> *mut c_void;
type VirtualProtectFn = unsafe extern "system" fn(*const c_void, usize, u32, *mut u32) -> i32;
type VirtualFreeFn = unsafe extern "system" fn(*mut c_void, usize, u32) -> i32;
type FlushFn = unsafe extern "system" fn(*mut c_void, *const c_void, usize) -> i32;
type TlsAllocFn = unsafe extern "system" fn() -> u32;
type TlsSetFn = unsafe extern "system" fn(u32, *const c_void) -> i32;
type AddTableFn = unsafe extern "system" fn(*const u8, u32, u64) -> u8;
type DeleteTableFn = unsafe extern "system" fn(*const u8) -> u8;

fn wide(name: &str) -> Vec<u16> {
    name.encode_utf16().chain(std::iter::once(0)).collect()
}

fn export(module: &str, name: &str) -> Option<*const ()> {
    let module_wide = wide(module);
    let handle: HMODULE = unsafe { GetModuleHandleW(PCWSTR(module_wide.as_ptr())) }.ok()?;
    let narrow = std::ffi::CString::new(name).ok()?;
    let entry = unsafe { GetProcAddress(handle, PCSTR(narrow.as_ptr() as *const u8)) }?;
    Some(entry as usize as *const ())
}

/// `MEM_RESERVE | MEM_COMMIT` 的读写页；失败返回空指针。
pub(crate) fn alloc_rw(size: usize) -> *mut u8 {
    let Some(entry) = export("kernel32.dll", "VirtualAlloc") else {
        return std::ptr::null_mut();
    };
    let alloc: VirtualAllocFn = unsafe { std::mem::transmute(entry) };
    unsafe {
        alloc(
            std::ptr::null(),
            size.max(1),
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        ) as *mut u8
    }
}

pub(crate) fn protect(address: *mut u8, size: usize, protection: u32) -> bool {
    let Some(entry) = export("kernel32.dll", "VirtualProtect") else {
        return false;
    };
    let protect: VirtualProtectFn = unsafe { std::mem::transmute(entry) };
    let mut previous = 0u32;
    unsafe { protect(address as *const c_void, size.max(1), protection, &mut previous) != 0 }
}

pub(crate) fn free(address: *mut u8) {
    let Some(entry) = export("kernel32.dll", "VirtualFree") else {
        return;
    };
    let release: VirtualFreeFn = unsafe { std::mem::transmute(entry) };
    unsafe {
        release(address as *mut c_void, 0, MEM_RELEASE);
    }
}

pub(crate) fn flush(address: *mut u8, size: usize) {
    let Some(entry) = export("kernel32.dll", "FlushInstructionCache") else {
        return;
    };
    let flush: FlushFn = unsafe { std::mem::transmute(entry) };
    unsafe {
        flush(GetCurrentProcess().0, address as *const c_void, size.max(1));
    }
}

/// 给手动映射的模块要一个真实 TLS 槽位。
pub(crate) fn tls_alloc() -> u32 {
    let Some(entry) = export("kernel32.dll", "TlsAlloc") else {
        return TLS_OUT_OF_INDEXES;
    };
    let alloc: TlsAllocFn = unsafe { std::mem::transmute(entry) };
    unsafe { alloc() }
}

pub(crate) fn tls_set(index: u32, value: *mut u8) -> bool {
    let Some(entry) = export("kernel32.dll", "TlsSetValue") else {
        return false;
    };
    let set: TlsSetFn = unsafe { std::mem::transmute(entry) };
    unsafe { set(index, value as *const c_void) != 0 }
}

pub(crate) fn add_function_table(table: *const u8, count: u32, base: u64) -> bool {
    let Some(entry) = export("ntdll.dll", "RtlAddFunctionTable") else {
        return false;
    };
    let add: AddTableFn = unsafe { std::mem::transmute(entry) };
    unsafe { add(table, count, base) != 0 }
}

pub(crate) fn delete_function_table(table: *const u8) -> bool {
    let Some(entry) = export("ntdll.dll", "RtlDeleteFunctionTable") else {
        return false;
    };
    let delete: DeleteTableFn = unsafe { std::mem::transmute(entry) };
    unsafe { delete(table) != 0 }
}

/// 交付给系统的依赖（api-set）与"已加载即复用"都走这一次加载。
pub(crate) fn load_library(name: &str) -> Option<usize> {
    let module_wide = wide(name);
    unsafe { LoadLibraryW(PCWSTR(module_wide.as_ptr())) }
        .ok()
        .map(|handle| handle.0 as usize)
}
