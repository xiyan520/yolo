//! 手动映射（manual map）：模块与手动映射进来的依赖都不进加载器链表。
//!
//! 流程：解析 → 分配 → 拷头/节 → 登记 → 重定位 → 导入 → TLS → 异常表 →
//! 逐节改保护 → `DllMain(DLL_PROCESS_ATTACH)`。
//!
//! 不请求首选基址：恒有 delta，重定位永远需要，行为可预测。没有重定位表的映像
//! 直接拒绝，而不是碰运气落在首选基址上。
//!
//! 映射结果不卸载（与"无痕"语义一致）：模块与依赖活到进程退出，插件侧无法
//! `FreeLibrary` 自己。

use std::ffi::c_void;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use windows::core::PCWSTR;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;

mod export;
mod imports;
mod pe;
mod registry;
mod reloc;
mod seh;
mod sys;
mod tls;

pub use registry::MappedModule;

const DLL_PROCESS_ATTACH: u32 = 1;

type DllMainFn = unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> i32;

pub fn mapped_base(key: &str) -> Option<usize> {
    registry::base(key)
}

/// 模块键：DLL 文件名小写。同一文件名只映射一份。
fn key_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_else(|| path.to_string_lossy().to_ascii_lowercase())
}

pub fn map_hidden(path: &Path) -> Result<MappedModule> {
    map_hidden_with(path, false)
}

/// `erase_headers`：导入/异常表/导出解析都完成后抹掉 `MZ` 与 `PE\0\0`，并把
/// `e_lfanew` 置为无效值。默认关闭——无 MZ 的可执行私有区同样是手工映射特征，
/// 只有在明确针对 MZ 扫描时才值得开；开启后 `proc_address` 对该模块不再可用。
pub fn map_hidden_with(path: &Path, erase_headers: bool) -> Result<MappedModule> {
    if !cfg!(target_pointer_width = "64") {
        bail!("手动映射仅支持 x64");
    }
    let key = key_of(path);
    if let Some(module) = registry::get(&key) {
        return Ok(module);
    }
    let bytes = std::fs::read(path).with_context(|| format!("读取 {}", path.display()))?;
    let image = pe::FileImage::parse(&bytes).with_context(|| format!("解析 {}", path.display()))?;
    if !image.is_dll() {
        bail!("{} 不是 DLL（缺少 IMAGE_FILE_DLL）", path.display());
    }
    let size = image.size_of_image() as usize;
    // 前后垫片让 VAD 条目的起止与长度不再精确等于 `SizeOfImage`，破坏
    // "区域大小 == 映像大小" 这条匹配规则。偏移按 4 KiB 对齐，否则逐节
    // `VirtualProtect` 会失败。
    let lead = (rand::random::<u32>() % 16) as usize * 0x1000;
    let tail = (rand::random::<u32>() % 16) as usize * 0x1000;
    let allocation = sys::alloc_rw(size + lead + tail);
    if allocation.is_null() {
        bail!("为 {} 分配 {} 字节失败", path.display(), size);
    }
    let base = allocation as usize + lead;
    let image_base = base as *mut u8;

    let headers = (image.size_of_headers() as usize).min(bytes.len());
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), image_base, headers) };
    for section in image.sections() {
        let start = section.raw_pointer as usize;
        if start >= bytes.len() || section.raw_size == 0 {
            continue;
        }
        let length = (section.raw_size as usize).min(bytes.len() - start);
        unsafe {
            std::ptr::copy_nonoverlapping(
                bytes[start..].as_ptr(),
                image_base.add(section.virtual_address as usize),
                length,
            );
        }
    }

    // 先登记再解析导入：A→B→A 的循环依赖要靠这张表拿到已可用基址。
    let module = MappedModule {
        key,
        path: path.to_path_buf(),
        base,
        size,
    };
    registry::insert(module.clone());

    match map_body(&image, base, module.path.parent(), erase_headers) {
        Ok(stats) => {
            crate::logln!(
                "[sys] 映射 {} @ 0x{base:X} · {} 字节 · 依赖 复用{}/映射{}",
                module.key,
                size,
                stats.reused,
                stats.mapped
            );
            Ok(module)
        }
        Err(error) => {
            sys::free(allocation);
            registry::remove(&module.key);
            Err(error.context(format!("映射 {}", module.key)))
        }
    }
}

fn map_body(
    image: &pe::FileImage<'_>,
    base: usize,
    requester: Option<&Path>,
    erase_headers: bool,
) -> Result<imports::BindStats> {
    let delta = (base as u64).wrapping_sub(image.image_base());
    reloc::apply(image, base, delta)?;

    let mut stats = imports::BindStats::default();
    imports::bind(image, base, &mut |name| resolve_module(name, requester), &mut stats)?;

    let tls = tls::prepare(image, base)?;
    let exceptions = seh::register(image, base)?;
    if erase_headers {
        erase_image_headers(image, base);
    }
    apply_protections(image, base)?;
    sys::flush(base as *mut u8, image.size_of_image() as usize);

    if let Some(context) = &tls {
        tls::run(context, base);
    }
    let entry = base + image.entry_rva() as usize;
    let attach: DllMainFn = unsafe { std::mem::transmute(entry) };
    let attached = unsafe { attach(base as *mut c_void, DLL_PROCESS_ATTACH, std::ptr::null_mut()) };
    if attached == 0 {
        if let Some(context) = &tls {
            tls::release(context);
        }
        if let Some(table) = &exceptions {
            seh::unregister(table);
        }
        bail!("DllMain 返回 FALSE");
    }
    Ok(stats)
}

/// 依赖解析：登记表 → 系统 API Set → 已加载 → 按文件递归映射。
fn resolve_module(name: &str, requester: Option<&Path>) -> Result<usize> {
    let key = name.to_ascii_lowercase();
    if let Some(base) = registry::base(&key) {
        return Ok(base);
    }
    if key.starts_with("api-ms-win-") || key.starts_with("ext-ms-") {
        if let Some(base) = sys::load_library(name) {
            return Ok(base);
        }
        bail!("系统 API Set {name} 加载失败");
    }
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    if let Ok(handle) = unsafe { GetModuleHandleW(PCWSTR(wide.as_ptr())) } {
        return Ok(handle.0 as usize);
    }
    let Some(path) = find_dependency_file(name, requester) else {
        bail!("找不到依赖 {name}");
    };
    Ok(map_hidden(&path)?.base)
}

fn find_dependency_file(name: &str, requester: Option<&Path>) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(directory) = requester {
        candidates.push(directory.join(name));
    }
    if let Ok(root) = std::env::var("SystemRoot") {
        candidates.push(PathBuf::from(&root).join("System32").join(name));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(directory) = exe.parent() {
            candidates.push(directory.join(name));
        }
    }
    candidates.into_iter().find(|path| path.is_file())
}

/// 手动映射模块的导出取址（`GetProcAddress` 对手动映射的基址不成立）。
pub fn proc_address(base: usize, name: &str) -> Option<*mut c_void> {
    let mut resolver = |module: &str| resolve_module(module, None);
    export::lookup_module(base, name, &mut resolver)
        .ok()
        .flatten()
        .map(|address| address as *mut c_void)
}

fn apply_protections(image: &pe::FileImage<'_>, base: usize) -> Result<()> {
    let total = image.size_of_image() as usize;
    for section in image.sections() {
        let length = section.span() as usize;
        if length == 0 {
            continue;
        }
        let start = base + section.virtual_address as usize;
        if start + length > base + total {
            continue;
        }
        sys::protect(
            start as *mut u8,
            length,
            section_protection(section.characteristics)?,
        );
    }
    let headers = (image.size_of_headers() as usize).min(total);
    if headers > 0 {
        sys::protect(base as *mut u8, headers, sys::PAGE_READONLY);
    }
    Ok(())
}

/// 抹掉 PE 标识：`MZ`、`PE\0\0` 清零，`e_lfanew` 置无效。必须在改保护之前做。
fn erase_image_headers(image: &pe::FileImage<'_>, base: usize) {
    let size = image.size_of_image() as usize;
    unsafe {
        let dos = base as *mut u8;
        let nt = (dos.add(0x3C) as *const u32).read_unaligned() as usize;
        std::ptr::write_bytes(dos, 0, 2);
        if nt + 4 <= size {
            std::ptr::write_bytes(dos.add(nt), 0, 4);
        }
        std::ptr::write_bytes(dos.add(0x3C), 0xFF, 4);
    }
    crate::logln!("[sys] 已抹除映射区 PE 头（该模块不再支持 proc_address）");
}

/// W^X：可写可执行的节一律降为只读可执行；真需要自改代码的载荷直接报错，
/// 而不是留一个 RWX 区给扫描器当指标。
fn section_protection(characteristics: u32) -> Result<u32> {
    const MEM_EXECUTE: u32 = 0x2000_0000;
    const MEM_WRITE: u32 = 0x8000_0000;
    let execute = characteristics & MEM_EXECUTE != 0;
    let write = characteristics & MEM_WRITE != 0;
    if execute && write {
        bail!("载荷有可写可执行的节（需要 RWX），已拒绝映射");
    }
    Ok(match execute {
        true => sys::PAGE_EXECUTE_READ,
        false => match write {
            true => sys::PAGE_READWRITE,
            false => sys::PAGE_READONLY,
        },
    })
}
