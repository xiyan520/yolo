//! 进程隐藏与无痕模块加载。
//!
//! 用户态能真正做到的（本模块实现）：
//!
//! * 调试端口、`ProcessDebugFlags`、PEB 调试位清零（`disguise` 的既有实现）；
//! * PEB `ImagePathName` / `CommandLine` 改成系统进程名——读 PEB 的用户态枚举器
//!   看到的是伪装名，内核与 `GetModuleFileNameW` 仍给真实路径；
//! * 本进程 ETW 事件静默；
//! * 已加载模块从 PEB 加载器链表摘除：`EnumProcessModules` / `Module32First`
//!   读的是**被枚举进程自己的**链表，因此这是跨进程可见的真实隐藏。
//! * `map`：手动映射，连依赖都不进链表（`plugins` 负责 `Mods\*.dll` 插件槽）。
//!
//! 用户态做不到的（本模块不承诺）：`PsSetLoadImageNotifyRoutine`、句柄表枚举、
//! 驱动侧进程列表看到的是内核里的真实结构。真正的"进程完全隐藏"需要驱动，
//! 本项目不含驱动，所以这里只做用户态能达到的那一层，并在日志里写明结果。

mod etw;
mod load;
mod map;
mod names;
mod peb;
mod plugins;
mod watch;

pub use load::{load_library_hidden, proc, HiddenLibrary};
pub use map::{map_hidden, mapped_base, proc_address};
pub use names::thread_name;
pub use plugins::load_all as load_plugins;
pub use watch::spawn_attach_watch;

/// PEB 里展示的伪装路径。就地改写，长度不能超过真实镜像路径。
const DECOY: &str = r"C:\Windows\System32\csrss.exe";

/// 启动阶段一次性加固。`伪装方式 = 0` 时由调用方跳过。
pub fn harden() {
    crate::disguise::hide_process_from_debugger();
    let disguised = peb::disguise_image_path(DECOY);
    let silenced = etw::silence();
    spawn_attach_watch();
    crate::logln!(
        "[sys] 调试状态已清理 · PEB 路径{} · ETW {}",
        if disguised { "已伪装" } else { "保持真实" },
        if silenced { "已静默" } else { "不可用" },
    );
}
