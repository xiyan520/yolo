//! x64 异常表（`.pdata`）注册。
//!
//! `RtlAddFunctionTable` 的条目是相对 `BaseAddress` 的 RVA，所以直接复用映射
//! 进来的那份 `.pdata` 就行，不需要复制或改写；映像活到进程退出，指针有效。

use anyhow::Result;

use super::pe::{self, FileImage};
use super::sys;

pub(crate) struct ExceptionTable {
    table: *const u8,
}

pub(crate) fn register(image: &FileImage<'_>, base: usize) -> Result<Option<ExceptionTable>> {
    let Some((rva, size)) = image.directory(pe::DIRECTORY_EXCEPTION) else {
        return Ok(None);
    };
    let count = size / 12;
    if count == 0 {
        return Ok(None);
    }
    let table = (base + rva as usize) as *const u8;
    if !sys::add_function_table(table, count, base as u64) {
        crate::logwarn!("[sys] 注册异常表失败：载荷内抛异常会终止进程");
        return Ok(None);
    }
    Ok(Some(ExceptionTable { table }))
}

pub(crate) fn unregister(table: &ExceptionTable) {
    sys::delete_function_table(table.table);
}
