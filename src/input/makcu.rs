//! MAKCU serial backend (original `移动方式 = 4`, `MakcuBackend`).
//!
//! The device speaks line commands over a 115200 8N1 serial port:
//! `km.move(dx,dy[,ms])`, `km.left(1|0)`. Opening follows the reference:
//! wait 100 ms, flush, send `km.left()` and require a `0`/`1` state reply.


use windows::core::PCWSTR;
use windows::Win32::Devices::Communication::{
    GetCommState, PurgeComm, SetCommState, SetCommTimeouts, COMMTIMEOUTS, DCB, NOPARITY,
    ONESTOPBIT, PURGE_RXCLEAR, PURGE_TXCLEAR,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_MODE, OPEN_EXISTING,
};

const BAUD: u32 = 115200;

pub(super) fn move_command(dx: i32, dy: i32, ms: i32) -> String {
    if ms <= 0 {
        format!("km.move({dx},{dy})")
    } else {
        format!("km.move({dx},{dy},{ms})")
    }
}

pub(super) fn left_command(down: bool) -> &'static str {
    if down {
        "km.left(1)"
    } else {
        "km.left(0)"
    }
}

pub(super) struct Makcu {
    com: i32,
    handle: Option<HANDLE>,
    last_try: Option<std::time::Instant>,
    reported: bool,
}

impl Makcu {
    pub(super) fn new(com: i32) -> Self {
        let mut backend = Self {
            com: com.max(1),
            handle: None,
            last_try: None,
            reported: false,
        };
        backend.recover();
        backend
    }

    fn recover(&mut self) {
        self.last_try = Some(std::time::Instant::now());
        match open(self.com) {
            Ok(handle) => {
                self.handle = Some(handle);
                self.reported = false;
                crate::logln!("[input] MAKCU 已连接 COM{}", self.com);
            }
            Err(error) => {
                if !self.reported {
                    self.reported = true;
                    crate::logwarn!("[input] MAKCU 不可用：{error}");
                }
            }
        }
    }

    fn ensure_ready(&mut self) -> bool {
        if self.handle.is_some() {
            return true;
        }
        if self
            .last_try
            .is_some_and(|at| at.elapsed().as_millis() < 2000)
        {
            return false;
        }
        self.recover();
        self.handle.is_some()
    }

    fn write(&mut self, command: &str) -> bool {
        let Some(handle) = self.handle else {
            return false;
        };
        let mut line = String::with_capacity(command.len() + 2);
        line.push_str(command);
        line.push_str("\r\n");
        let mut written = 0u32;
        let ok = unsafe { WriteFile(handle, Some(line.as_bytes()), Some(&mut written), None) }
            .is_ok();
        if !ok {
            self.close();
        }
        ok
    }

    fn close(&mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = unsafe { CloseHandle(handle) };
        }
    }

    pub(super) fn move_rel(&mut self, dx: i32, dy: i32, ms: i32) -> bool {
        if !self.ensure_ready() {
            return false;
        }
        if dx == 0 && dy == 0 {
            return true;
        }
        let command = move_command(dx, dy, ms);
        self.write(&command)
    }

    pub(super) fn left(&mut self, down: bool) -> bool {
        if !self.ensure_ready() {
            return false;
        }
        let command = left_command(down);
        self.write(command)
    }
}

impl Drop for Makcu {
    fn drop(&mut self) {
        self.close();
    }
}

fn open(com: i32) -> std::result::Result<HANDLE, String> {
    let path = format!("\\\\.\\COM{com}");
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_MODE(0),
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }
    .map_err(|error| format!("打开 COM{com} 失败：{error}"))?;

    let setup = (|| -> windows::core::Result<()> {
        unsafe {
            let mut dcb = DCB::default();
            GetCommState(handle, &mut dcb)?;
            dcb.BaudRate = BAUD;
            dcb.ByteSize = 8;
            dcb.Parity = NOPARITY;
            dcb.StopBits = ONESTOPBIT;
            // fBinary, no flow control, DTR/RTS disabled (SerialPort defaults).
            dcb._bitfield = 1;
            SetCommState(handle, &dcb)?;
            let timeouts = COMMTIMEOUTS {
                ReadIntervalTimeout: u32::MAX,
                ReadTotalTimeoutMultiplier: 0,
                ReadTotalTimeoutConstant: 200,
                WriteTotalTimeoutMultiplier: 0,
                WriteTotalTimeoutConstant: 2000,
            };
            SetCommTimeouts(handle, &timeouts)?;
        }
        Ok(())
    })();
    if let Err(error) = setup {
        let _ = unsafe { CloseHandle(handle) };
        return Err(format!("配置 COM{com} 失败：{error}"));
    }

    std::thread::sleep(std::time::Duration::from_millis(100));
    let _ = unsafe { PurgeComm(handle, PURGE_RXCLEAR | PURGE_TXCLEAR) };
    let mut written = 0u32;
    let probe = b"km.left()\r\n";
    let _ = unsafe { WriteFile(handle, Some(probe), Some(&mut written), None) };
    let reply = read_probe(handle);
    if !reply.bytes().any(|byte| byte == b'0' || byte == b'1') {
        let _ = unsafe { CloseHandle(handle) };
        return Err(if reply.trim().is_empty() {
            format!("COM{com} 无响应")
        } else {
            format!("COM{com} 返回异常：{}", reply.trim())
        });
    }
    Ok(handle)
}

fn read_probe(handle: HANDLE) -> String {
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
    let mut out = Vec::new();
    while std::time::Instant::now() < deadline {
        let mut buffer = [0u8; 128];
        let mut read = 0u32;
        if unsafe { ReadFile(handle, Some(&mut buffer), Some(&mut read), None) }.is_ok()
            && read > 0
        {
            out.extend_from_slice(&buffer[..read as usize]);
            if out.iter().any(|byte| *byte == b'0' || *byte == b'1') {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::{left_command, move_command};

    #[test]
    fn command_strings_match_makcu_protocol() {
        assert_eq!(move_command(12, -3, 0), "km.move(12,-3)");
        assert_eq!(move_command(12, -3, 10), "km.move(12,-3,10)");
        assert_eq!(left_command(true), "km.left(1)");
        assert_eq!(left_command(false), "km.left(0)");
    }
}
