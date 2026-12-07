//! 基址重定位。手动映射不请求首选基址，所以恒有 delta。

use anyhow::{anyhow, bail, Result};

use super::pe::{self, FileImage};

const REL_BASED_ABSOLUTE: u16 = 0;
const REL_BASED_HIGH: u16 = 1;
const REL_BASED_LOW: u16 = 2;
const REL_BASED_HIGHLOW: u16 = 3;
const REL_BASED_DIR64: u16 = 10;

pub(crate) fn apply(image: &FileImage<'_>, base: usize, delta: u64) -> Result<()> {
    let Some((rva, size)) = image.directory(pe::DIRECTORY_BASERELOC) else {
        bail!("映像没有重定位表，无法在 0x{base:X} 处映射")
    };
    let limit = image.size_of_image() as usize;
    let mut offset: u32 = 0;
    while offset + 8 <= size {
        let block = rva + offset;
        let page = image.u32_at(block).ok_or_else(|| anyhow!("重定位块越界"))?;
        let block_size = image.u32_at(block + 4).ok_or_else(|| anyhow!("重定位块越界"))?;
        if block_size < 8 || offset + block_size > size {
            break;
        }
        let entries = (block_size - 8) / 2;
        for index in 0..entries {
            let entry = image
                .u16_at(block + 8 + index * 2)
                .ok_or_else(|| anyhow!("重定位项越界"))?;
            let kind = entry >> 12;
            let target = page.wrapping_add((entry & 0x0FFF) as u32) as usize;
            if target + 8 > limit {
                continue;
            }
            let address = (base + target) as *mut u8;
            match kind {
                REL_BASED_ABSOLUTE => {}
                REL_BASED_HIGH => unsafe {
                    let value = (address as *const u16).read_unaligned();
                    (address as *mut u16).write_unaligned(value.wrapping_add((delta >> 16) as u16));
                },
                REL_BASED_LOW => unsafe {
                    let value = (address as *const u16).read_unaligned();
                    (address as *mut u16).write_unaligned(value.wrapping_add(delta as u16));
                },
                REL_BASED_HIGHLOW => unsafe {
                    let value = (address as *const u32).read_unaligned();
                    (address as *mut u32).write_unaligned(value.wrapping_add(delta as u32));
                },
                REL_BASED_DIR64 => unsafe {
                    let value = (address as *const u64).read_unaligned();
                    (address as *mut u64).write_unaligned(value.wrapping_add(delta));
                },
                other => bail!("不支持的重定位类型 {other}"),
            }
        }
        offset += block_size;
    }
    Ok(())
}
