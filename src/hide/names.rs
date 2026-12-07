//! 线程描述随机化。
//!
//! `std::thread::Builder::name` 在 Windows 上会写 `SetThreadDescription`，而线程
//! 描述可以通过 `NtQueryInformationThread(ThreadDescription)` 枚举出来。固定名
//! `engine` / `mouse-output` / `attach-watch` 等于把功能写在门上，所以这里改成
//! 进程内唯一的随机十六进制；可读的逻辑名只留在日志里。

use rand::RngCore;

/// 8 位十六进制，每个线程不同。
pub fn thread_name() -> String {
    let mut rng = rand::rngs::OsRng;
    let mut raw = [0u8; 4];
    rng.fill_bytes(&mut raw);
    raw.iter().map(|byte| format!("{byte:02x}")).collect()
}
