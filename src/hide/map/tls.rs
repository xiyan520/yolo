//! TLS 目录：分配块、复制初始化数据、在 `DllMain` 之前跑回调。
//!
//! 局限：只为映射它的线程挂上 TLS 块。载荷自己后续创建的线程不会拿到这块内存，
//! 除非它用 `TlsAlloc` 之后自己补齐——这是无加载器映射的固有代价，代码注释里
//! 明确写出来，避免误以为和 `LoadLibrary` 完全等价。

use anyhow::{bail, Result};

use super::pe::{self, FileImage};
use super::sys;

pub(crate) struct TlsContext {
    block: *mut u8,
    callbacks: Vec<usize>,
}

pub(crate) fn prepare(image: &FileImage<'_>, base: usize) -> Result<Option<TlsContext>> {
    let Some((rva, _size)) = image.directory(pe::DIRECTORY_TLS) else {
        return Ok(None);
    };
    let entry = base + rva as usize;
    unsafe {
        let start = ((entry) as *const u64).read_unaligned() as usize;
        let end = ((entry + 8) as *const u64).read_unaligned() as usize;
        let index_slot = ((entry + 16) as *const u64).read_unaligned() as usize;
        let callbacks_slot = ((entry + 24) as *const u64).read_unaligned() as usize;
        let zero_fill = ((entry + 32) as *const u32).read_unaligned() as usize;
        let data_len = end.saturating_sub(start);
        let block = sys::alloc_rw(data_len + zero_fill);
        if block.is_null() {
            bail!("TLS 块分配失败");
        }
        if data_len > 0 {
            std::ptr::copy_nonoverlapping(start as *const u8, block, data_len);
        }
        let index = sys::tls_alloc();
        if index == sys::TLS_OUT_OF_INDEXES {
            sys::free(block);
            bail!("TlsAlloc 失败");
        }
        if index_slot != 0 {
            (index_slot as *mut u32).write_unaligned(index);
        }
        sys::tls_set(index, block);

        let mut callbacks = Vec::new();
        if callbacks_slot != 0 {
            let mut cursor = callbacks_slot;
            loop {
                let value = (cursor as *const u64).read_unaligned() as usize;
                if value == 0 || callbacks.len() >= 256 {
                    break;
                }
                callbacks.push(value);
                cursor += 8;
            }
        }
        Ok(Some(TlsContext { block, callbacks }))
    }
}

pub(crate) fn run(context: &TlsContext, base: usize) {
    type TlsCallback =
        unsafe extern "system" fn(*mut std::ffi::c_void, u32, *mut std::ffi::c_void);
    for callback in &context.callbacks {
        let function: TlsCallback = unsafe { std::mem::transmute(*callback) };
        unsafe { function(base as *mut std::ffi::c_void, 1, std::ptr::null_mut()) };
    }
}

pub(crate) fn release(context: &TlsContext) {
    if !context.block.is_null() {
        sys::free(context.block);
    }
}
