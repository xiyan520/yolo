//! 导入表绑定。依赖由 `map::resolve_module` 解析（登记表 → 系统 → 递归映射）。

use anyhow::{anyhow, bail, Result};

use super::export;
use super::pe::{self, FileImage};
use super::registry;

pub(crate) type Resolver<'a> = &'a mut dyn FnMut(&str) -> Result<usize>;

#[derive(Default, Clone, Copy)]
pub(crate) struct BindStats {
    /// 复用已加载（含手动映射依赖）的模块数。
    pub(crate) reused: usize,
    /// 本次新映射出来的依赖数。
    pub(crate) mapped: usize,
}

const DESCRIPTOR_SIZE: u32 = 20;
const MAX_THUNKS: u32 = 65_535;

pub(crate) fn bind(
    image: &FileImage<'_>,
    base: usize,
    resolve: Resolver<'_>,
    stats: &mut BindStats,
) -> Result<()> {
    let Some((rva, size)) = image.directory(pe::DIRECTORY_IMPORT) else {
        return Ok(());
    };
    let mut offset: u32 = 0;
    while offset + DESCRIPTOR_SIZE <= size {
        let descriptor = rva + offset;
        let original_thunk = image.u32_at(descriptor).unwrap_or(0);
        let name_rva = image.u32_at(descriptor + 12).unwrap_or(0);
        let first_thunk = image.u32_at(descriptor + 16).unwrap_or(0);
        if name_rva == 0 && first_thunk == 0 {
            break;
        }
        let dll = image
            .cstr(name_rva)
            .ok_or_else(|| anyhow!("导入描述符名称越界"))?
            .to_string();
        let key = dll.to_ascii_lowercase();
        let dependency = resolve(&dll)?;
        if registry::base(&key) == Some(dependency) {
            stats.reused += 1;
        } else {
            stats.mapped += 1;
        }

        let lookup = if original_thunk != 0 { original_thunk } else { first_thunk };
        let mut index: u32 = 0;
        loop {
            let Some(thunk) = image.u64_at(lookup + index * 8) else {
                bail!("导入 thunk 越界（{dll}）")
            };
            if thunk == 0 {
                break;
            }
            let address = if thunk & (1u64 << 63) != 0 {
                let ordinal = (thunk & 0xFFFF) as u16;
                export::lookup_ordinal_module(dependency, ordinal)?
                    .ok_or_else(|| anyhow!("{dll} 缺少序号导出 #{ordinal}"))?
            } else {
                let hint_name = (thunk & 0x7FFF_FFFF) as u32 + 2;
                let name = image
                    .cstr(hint_name)
                    .ok_or_else(|| anyhow!("{dll} 的导入名越界"))?
                    .to_string();
                export::lookup_module(dependency, &name, resolve)?
                    .ok_or_else(|| anyhow!("{dll}!{name} 解析失败"))?
            };
            let slot = base + first_thunk as usize + index as usize * 8;
            unsafe { (slot as *mut u64).write_unaligned(address as u64) };
            index += 1;
            if index > MAX_THUNKS {
                bail!("{dll} 的导入表过大")
            }
        }
        offset += DESCRIPTOR_SIZE;
    }
    Ok(())
}
