//! PEB / 加载器链表操作（x64）。
//!
//! 这里只镜像用到的字段偏移，不维护整套 `LDR_DATA_TABLE_ENTRY`：内部布局一旦
//! 写错会直接踩坏堆，因此每个偏移都单独列出并注明来源。
//!
//! * `EnumProcessModules` / `Module32First` 读的是**被枚举进程自己的** PEB
//!   链表，所以把模块从链表上摘掉是跨进程可见的真实隐藏，不只是骗本进程。
//! * `ImagePathName` / `CommandLine` 只影响读 PEB 的用户态枚举器；内核与
//!   `GetModuleFileNameW` 仍然给真实路径。

use std::ffi::c_void;

/// `PEB.Ldr`
const PEB_LDR_OFFSET: usize = 0x18;
/// `PEB.ProcessParameters`
const PEB_PARAMS_OFFSET: usize = 0x20;
/// `RTL_USER_PROCESS_PARAMETERS.ImagePathName`
const PARAMS_IMAGE_PATH_OFFSET: usize = 0x60;
/// `RTL_USER_PROCESS_PARAMETERS.CommandLine`
const PARAMS_COMMAND_LINE_OFFSET: usize = 0x70;
/// `LDR_DATA_TABLE_ENTRY.InMemoryOrderLinks`
const MEMORY_LINK_OFFSET: usize = 0x10;

#[allow(dead_code)]
#[derive(Clone, Copy)]
#[repr(C)]
struct UnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *mut u16,
}

#[repr(C)]
struct ListEntry {
    flink: *mut ListEntry,
    blink: *mut ListEntry,
}

#[allow(dead_code)]
#[repr(C)]
struct LdrEntry {
    in_load: ListEntry,
    in_memory: ListEntry,
    in_init: ListEntry,
    dll_base: *mut c_void,
    entry_point: *mut c_void,
    size_of_image: u32,
    checksum: u32,
    full_name: UnicodeString,
    base_name: UnicodeString,
}

#[allow(dead_code)]
#[repr(C)]
struct LdrData {
    length: u32,
    initialized: u8,
    pad: [u8; 3],
    ss_handle: *mut c_void,
    in_load: ListEntry,
    in_memory: ListEntry,
    in_init: ListEntry,
}

/// 当前线程的 PEB。x64 上固定在 `gs:[0x60]`。
#[cfg(target_arch = "x86_64")]
fn peb() -> *mut u8 {
    unsafe {
        let peb: *mut u8;
        core::arch::asm!("mov {}, gs:[0x60]", out(reg) peb, options(nostack, readonly));
        peb
    }
}

#[cfg(not(target_arch = "x86_64"))]
fn peb() -> *mut u8 {
    std::ptr::null_mut()
}

fn ldr() -> *mut LdrData {
    unsafe {
        let peb = peb();
        if peb.is_null() {
            return std::ptr::null_mut();
        }
        *(peb.add(PEB_LDR_OFFSET) as *const *mut LdrData)
    }
}

/// 把 `base` 对应的模块从三条加载器链表上摘掉。返回是否找到并摘除。
pub fn unlink_module(base: *mut c_void) -> bool {
    if base.is_null() {
        return false;
    }
    let ldr = ldr();
    if ldr.is_null() {
        return false;
    }
    unsafe {
        let head = std::ptr::addr_of_mut!((*ldr).in_memory);
        let mut cursor = (*head).flink;
        let mut steps = 0;
        while !cursor.is_null() && cursor != head && steps < 512 {
            steps += 1;
            let entry = (cursor as *mut u8).sub(MEMORY_LINK_OFFSET) as *mut LdrEntry;
            if (*entry).dll_base == base {
                let name = name_of(entry);
                unlink(std::ptr::addr_of_mut!((*entry).in_load));
                unlink(std::ptr::addr_of_mut!((*entry).in_memory));
                unlink(std::ptr::addr_of_mut!((*entry).in_init));
                crate::logln!("[sys] 模块已从加载器链表摘除：{name}");
                return true;
            }
            cursor = (*cursor).flink;
        }
    }
    false
}

/// 改写 PEB 里的 `ImagePathName` 与 `CommandLine`。只有原缓冲区放得下新名字
/// 才会写入（就地改写，不重新分配，避免破坏 `ProcessParameters`）。
pub fn disguise_image_path(decoy: &str) -> bool {
    let probed = peb();
    if probed.is_null() {
        return false;
    }
    unsafe {
        let params = *(probed.add(PEB_PARAMS_OFFSET) as *const *mut u8);
        if params.is_null() {
            return false;
        }
        let mut ok = false;
        for offset in [PARAMS_IMAGE_PATH_OFFSET, PARAMS_COMMAND_LINE_OFFSET] {
            ok |= overwrite(params.add(offset) as *mut UnicodeString, decoy);
        }
        ok
    }
}

unsafe fn overwrite(string: *mut UnicodeString, text: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().collect();
    let need = units.len() * 2;
    if (*string).buffer.is_null() || need > (*string).maximum_length as usize {
        return false;
    }
    for (index, unit) in units.iter().enumerate() {
        (*string).buffer.add(index).write(*unit);
    }
    (*string).length = need as u16;
    true
}

unsafe fn unlink(link: *mut ListEntry) {
    let (next, previous) = ((*link).flink, (*link).blink);
    if next.is_null() || previous.is_null() || next == link || previous == link {
        return;
    }
    (*previous).flink = next;
    (*next).blink = previous;
    // 自环：万一还有代码从这条 entry 继续遍历，不会走到已释放的邻居上。
    (*link).flink = link;
    (*link).blink = link;
}

unsafe fn name_of(entry: *mut LdrEntry) -> String {
    let name = (*entry).full_name;
    if name.buffer.is_null() || name.length == 0 {
        return "?".to_string();
    }
    let units = std::slice::from_raw_parts(name.buffer, (name.length / 2) as usize);
    String::from_utf16_lossy(units)
}
