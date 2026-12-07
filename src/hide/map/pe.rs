//! PE 解析：文件视图（映射前）与映像视图（映射后）的最小可用集合。
//!
//! 所有偏移都按 PE 规范写死并单独注释，避免为不关心的字段维护整套镜像结构。

use anyhow::{anyhow, bail, Result};

pub(crate) const DIRECTORY_EXPORT: usize = 0;
pub(crate) const DIRECTORY_IMPORT: usize = 1;
pub(crate) const DIRECTORY_EXCEPTION: usize = 3;
pub(crate) const DIRECTORY_BASERELOC: usize = 5;
pub(crate) const DIRECTORY_TLS: usize = 9;

const MAGIC_MZ: u16 = 0x5A4D;
const SIGNATURE_PE: u32 = 0x0000_4550;
const MAGIC_PE32PLUS: u16 = 0x20B;
const FILE_DLL: u16 = 0x2000;
const SECTION_HEADER_SIZE: usize = 40;
/// PE32+ 可选头里 `DataDirectory` 的偏移。
const OPTIONAL_DIRECTORY_OFFSET: usize = 112;
/// 可选头里 `NumberOfRvaAndSizes` 的偏移。
const OPTIONAL_DIRECTORY_COUNT_OFFSET: usize = 108;
const OPTIONAL_SIZE_OF_IMAGE: usize = 56;
const OPTIONAL_SIZE_OF_HEADERS: usize = 60;
const OPTIONAL_ADDRESS_OF_ENTRY: usize = 16;
const OPTIONAL_IMAGE_BASE: usize = 24;

#[derive(Clone, Copy)]
pub(crate) struct Section {
    pub(crate) virtual_address: u32,
    pub(crate) virtual_size: u32,
    pub(crate) raw_size: u32,
    pub(crate) raw_pointer: u32,
    pub(crate) characteristics: u32,
}

impl Section {
    pub(crate) fn span(&self) -> u32 {
        self.virtual_size.max(self.raw_size)
    }
}

fn u16_at(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

pub(crate) fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

pub(crate) fn u64_at(bytes: &[u8], offset: usize) -> Option<u64> {
    let slice = bytes.get(offset..offset + 8)?;
    let mut value = [0u8; 8];
    value.copy_from_slice(slice);
    Some(u64::from_le_bytes(value))
}

/// 磁盘上的原始映像。
pub(crate) struct FileImage<'a> {
    bytes: &'a [u8],
    nt: usize,
    optional: usize,
    sections: Vec<Section>,
}

impl<'a> FileImage<'a> {
    pub(crate) fn parse(bytes: &'a [u8]) -> Result<Self> {
        if u16_at(bytes, 0) != Some(MAGIC_MZ) {
            bail!("不是 PE 文件（缺少 MZ）")
        }
        let nt = u32_at(bytes, 0x3C).ok_or_else(|| anyhow!("缺少 e_lfanew"))? as usize;
        if u32_at(bytes, nt) != Some(SIGNATURE_PE) {
            bail!("缺少 PE 签名")
        }
        let optional = nt + 24;
        if u16_at(bytes, optional) != Some(MAGIC_PE32PLUS) {
            bail!("只支持 PE32+（x64）映像")
        }
        let count = u16_at(bytes, nt + 6).ok_or_else(|| anyhow!("缺少节数"))? as usize;
        let optional_size = u16_at(bytes, nt + 20).ok_or_else(|| anyhow!("缺少可选头长度"))? as usize;
        if count == 0 || count > 96 {
            bail!("节表数量不合理：{count}")
        }
        let table = optional.checked_add(optional_size).ok_or_else(|| anyhow!("可选头长度越界"))?;
        let mut sections = Vec::with_capacity(count);
        for index in 0..count {
            let at = table + index * SECTION_HEADER_SIZE;
            sections.push(Section {
                virtual_size: u32_at(bytes, at + 8).ok_or_else(|| anyhow!("节表越界"))?,
                virtual_address: u32_at(bytes, at + 12).ok_or_else(|| anyhow!("节表越界"))?,
                raw_size: u32_at(bytes, at + 16).ok_or_else(|| anyhow!("节表越界"))?,
                raw_pointer: u32_at(bytes, at + 20).ok_or_else(|| anyhow!("节表越界"))?,
                characteristics: u32_at(bytes, at + 36).ok_or_else(|| anyhow!("节表越界"))?,
            });
        }
        let image = Self { bytes, nt, optional, sections };
        if image.size_of_image() < 0x200 {
            bail!("SizeOfImage 不合理")
        }
        Ok(image)
    }

    pub(crate) fn image_base(&self) -> u64 {
        u64_at(self.bytes, self.optional + OPTIONAL_IMAGE_BASE).unwrap_or(0)
    }

    pub(crate) fn size_of_image(&self) -> u32 {
        u32_at(self.bytes, self.optional + OPTIONAL_SIZE_OF_IMAGE).unwrap_or(0)
    }

    pub(crate) fn size_of_headers(&self) -> u32 {
        u32_at(self.bytes, self.optional + OPTIONAL_SIZE_OF_HEADERS).unwrap_or(0x400)
    }

    pub(crate) fn entry_rva(&self) -> u32 {
        u32_at(self.bytes, self.optional + OPTIONAL_ADDRESS_OF_ENTRY).unwrap_or(0)
    }

    pub(crate) fn is_dll(&self) -> bool {
        u16_at(self.bytes, self.nt + 22).is_some_and(|value| value & FILE_DLL != 0)
    }

    pub(crate) fn sections(&self) -> &[Section] {
        &self.sections
    }

    pub(crate) fn directory(&self, index: usize) -> Option<(u32, u32)> {
        let count = u32_at(self.bytes, self.optional + OPTIONAL_DIRECTORY_COUNT_OFFSET)? as usize;
        if index >= count {
            return None;
        }
        let at = self.optional + OPTIONAL_DIRECTORY_OFFSET + index * 8;
        let rva = u32_at(self.bytes, at)?;
        let size = u32_at(self.bytes, at + 4)?;
        (rva != 0 && size != 0).then_some((rva, size))
    }

    pub(crate) fn rva_to_offset(&self, rva: u32) -> Option<usize> {
        if rva < self.size_of_headers() {
            return (rva as usize).lt(&self.bytes.len()).then_some(rva as usize);
        }
        for section in &self.sections {
            if rva >= section.virtual_address
                && rva < section.virtual_address.wrapping_add(section.span())
            {
                let offset = section
                    .raw_pointer
                    .wrapping_add(rva.wrapping_sub(section.virtual_address))
                    as usize;
                return (offset < self.bytes.len()).then_some(offset);
            }
        }
        None
    }

    pub(crate) fn u16_at(&self, rva: u32) -> Option<u16> {
        u16_at(self.bytes, self.rva_to_offset(rva)?)
    }

    pub(crate) fn u32_at(&self, rva: u32) -> Option<u32> {
        u32_at(self.bytes, self.rva_to_offset(rva)?)
    }

    pub(crate) fn u64_at(&self, rva: u32) -> Option<u64> {
        u64_at(self.bytes, self.rva_to_offset(rva)?)
    }

    pub(crate) fn cstr(&self, rva: u32) -> Option<&'a str> {
        let offset = self.rva_to_offset(rva)?;
        let rest = self.bytes.get(offset..)?;
        let end = rest.iter().position(|byte| *byte == 0)?;
        std::str::from_utf8(&rest[..end]).ok()
    }
}

/// 映射到内存后的映像。除首次读取头以外，其余访问都按 `SizeOfImage` 校验。
pub(crate) struct MappedImage {
    base: usize,
    size: usize,
    optional: usize,
}

fn read_u16(base: usize, offset: usize) -> Option<u16> {
    Some(unsafe { ((base + offset) as *const u16).read_unaligned() })
}

fn read_u32(base: usize, offset: usize) -> Option<u32> {
    Some(unsafe { ((base + offset) as *const u32).read_unaligned() })
}

impl MappedImage {
    pub(crate) fn new(base: usize) -> Option<Self> {
        if base == 0 {
            return None;
        }
        if read_u16(base, 0)? != MAGIC_MZ {
            return None;
        }
        let nt = read_u32(base, 0x3C)? as usize;
        if read_u32(base, nt)? != SIGNATURE_PE {
            return None;
        }
        let optional = nt + 24;
        if read_u16(base, optional)? != MAGIC_PE32PLUS {
            return None;
        }
        let size = read_u32(base, optional + OPTIONAL_SIZE_OF_IMAGE)? as usize;
        (size >= 0x200).then_some(Self { base, size, optional })
    }

    pub(crate) fn base(&self) -> usize {
        self.base
    }

    fn slice(&self, rva: u32, length: usize) -> Option<&[u8]> {
        let end = (rva as usize).checked_add(length)?;
        if end > self.size {
            return None;
        }
        Some(unsafe {
            std::slice::from_raw_parts((self.base + rva as usize) as *const u8, length)
        })
    }

    pub(crate) fn u16(&self, rva: u32) -> Option<u16> {
        u16_at(self.slice(rva, 2)?, 0)
    }

    pub(crate) fn u32(&self, rva: u32) -> Option<u32> {
        u32_at(self.slice(rva, 4)?, 0)
    }

    pub(crate) fn cstr(&self, rva: u32) -> Option<String> {
        if rva as usize >= self.size {
            return None;
        }
        let start = self.base + rva as usize;
        let max = self.size - rva as usize;
        let mut length = 0;
        while length < max {
            let byte = unsafe { *((start + length) as *const u8) };
            if byte == 0 {
                break;
            }
            length += 1;
        }
        let bytes = unsafe { std::slice::from_raw_parts(start as *const u8, length) };
        std::str::from_utf8(bytes).ok().map(str::to_string)
    }

    pub(crate) fn directory(&self, index: usize) -> Option<(u32, u32)> {
        let optional = self.optional as u32;
        let count = self.u32(optional + OPTIONAL_DIRECTORY_COUNT_OFFSET as u32)? as usize;
        if index >= count {
            return None;
        }
        let at = optional + OPTIONAL_DIRECTORY_OFFSET as u32 + index as u32 * 8;
        let rva = self.u32(at)?;
        let size = self.u32(at + 4)?;
        (rva != 0 && size != 0).then_some((rva, size))
    }
}
