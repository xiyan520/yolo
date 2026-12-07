//! 无痕加载与导出取址。
//!
//! 三级降级：手动映射（模块与依赖都不进链表）→ 加载后摘链 → 常规 `LoadLibrary`。
//! 后者只为"宁可不隐藏也别让后端失效"存在，日志会写明降级到了哪一级。

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use anyhow::{Context, Result};
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

/// 一个可用的模块：手动映射（无 `HMODULE`），或加载后摘链/常规加载（有）。
pub struct HiddenLibrary {
    pub base: usize,
    module: Option<HMODULE>,
}

/// 按优先级加载 `path`：映射 → 摘链 → 常规。全部失败返回 `None`。
pub fn load_library_hidden(path: &Path, key: &str) -> Option<HiddenLibrary> {
    if let Some(base) = super::mapped_base(key) {
        return Some(HiddenLibrary { base, module: None });
    }
    match super::map_hidden(path) {
        Ok(module) => return Some(HiddenLibrary { base: module.base, module: None }),
        Err(error) => crate::logwarn!(
            "[sys] {} 无痕映射失败，降级为加载后摘链: {error:#}",
            path.display()
        ),
    }
    if let Some(handle) = load_and_unlink(path) {
        return Some(HiddenLibrary {
            base: handle.0 as usize,
            module: Some(handle),
        });
    }
    let handle = load(path).ok()?;
    crate::logwarn!("[sys] {} 已降级为常规加载（模块可见）", path.display());
    Some(HiddenLibrary {
        base: handle.0 as usize,
        module: Some(handle),
    })
}

/// 取导出：常规模块走 `GetProcAddress`，手动映射模块走自有导出表。
pub fn proc(library: &HiddenLibrary, name: &str) -> Option<*mut c_void> {
    if let Some(module) = library.module {
        let narrow = std::ffi::CString::new(name).ok()?;
        let entry = unsafe { GetProcAddress(module, PCSTR(narrow.as_ptr() as *const u8)) }?;
        return Some(entry as usize as *mut c_void);
    }
    super::proc_address(library.base, name)
}

fn load(path: &Path) -> Result<HMODULE> {
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) }
        .with_context(|| format!("加载 {}", path.display()))
}

fn load_and_unlink(path: &Path) -> Option<HMODULE> {
    let handle = load(path).ok()?;
    if !super::peb::unlink_module(handle.0) {
        crate::logwarn!(
            "[sys] {} 已加载但没能在加载器链表里定位（保持可见）",
            path.display()
        );
    }
    Some(handle)
}
