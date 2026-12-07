//! 导出表查询，含导出转发（`模块.函数`）。
//!
//! 导入解析与 `proc_address` 共用这一份实现：手动映射的模块没有 `HMODULE`，
//! `GetProcAddress` 不可依赖，导出必须自己走表。

use anyhow::{bail, Result};

use super::pe::{self, MappedImage};

pub(crate) enum ExportHit {
    Address(usize),
    Forwarder(String),
}

pub(crate) fn lookup(image: &MappedImage, name: &str) -> Option<ExportHit> {
    let (directory_rva, directory_size) = image.directory(pe::DIRECTORY_EXPORT)?;
    let number_of_names = image.u32(directory_rva + 24)?;
    let address_of_functions = image.u32(directory_rva + 28)?;
    let address_of_names = image.u32(directory_rva + 32)?;
    let address_of_ordinals = image.u32(directory_rva + 36)?;
    for index in 0..number_of_names {
        let name_rva = image.u32(address_of_names + index * 4)?;
        if image.cstr(name_rva).as_deref() != Some(name) {
            continue;
        }
        let ordinal = image.u16(address_of_ordinals + index * 2)? as u32;
        return hit(image, directory_rva, directory_size, address_of_functions, ordinal);
    }
    None
}

pub(crate) fn lookup_ordinal(image: &MappedImage, ordinal: u16) -> Option<ExportHit> {
    let (directory_rva, directory_size) = image.directory(pe::DIRECTORY_EXPORT)?;
    let base_ordinal = image.u32(directory_rva + 16)?;
    let address_of_functions = image.u32(directory_rva + 28)?;
    if (ordinal as u32) < base_ordinal {
        return None;
    }
    let index = ordinal as u32 - base_ordinal;
    hit(image, directory_rva, directory_size, address_of_functions, index)
}

fn hit(
    image: &MappedImage,
    directory_rva: u32,
    directory_size: u32,
    address_of_functions: u32,
    index: u32,
) -> Option<ExportHit> {
    let function_rva = image.u32(address_of_functions + index * 4)?;
    if function_rva >= directory_rva && function_rva < directory_rva + directory_size {
        return image.cstr(function_rva).map(ExportHit::Forwarder);
    }
    Some(ExportHit::Address(image.base() + function_rva as usize))
}

/// 按名取址，遇到转发就解析目标模块后继续（最多 8 层）。
pub(crate) fn lookup_module(
    base: usize,
    name: &str,
    resolve: &mut dyn FnMut(&str) -> Result<usize>,
) -> Result<Option<usize>> {
    let mut module = base;
    let mut target = name.to_string();
    for _ in 0..8 {
        let Some(image) = MappedImage::new(module) else {
            return Ok(None);
        };
        match lookup(&image, &target) {
            Some(ExportHit::Address(address)) => return Ok(Some(address)),
            Some(ExportHit::Forwarder(spec)) => {
                let Some((dll, function)) = spec.rsplit_once('.') else {
                    return Ok(None);
                };
                let dll = if dll.to_ascii_lowercase().ends_with(".dll") {
                    dll.to_string()
                } else {
                    format!("{dll}.dll")
                };
                module = resolve(&dll)?;
                target = function.to_string();
            }
            None => return Ok(None),
        }
    }
    bail!("导出转发超过 8 层")
}

/// 按序号取址。序号导出极少带转发，遇到就直接报错。
pub(crate) fn lookup_ordinal_module(base: usize, ordinal: u16) -> Result<Option<usize>> {
    let Some(image) = MappedImage::new(base) else {
        return Ok(None);
    };
    match lookup_ordinal(&image, ordinal) {
        Some(ExportHit::Address(address)) => Ok(Some(address)),
        Some(ExportHit::Forwarder(_)) => bail!("序号导出不支持转发（#{ordinal}）"),
        None => Ok(None),
    }
}
