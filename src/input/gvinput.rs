//! GVInput HID backend (original `移动方式 = 5`, `GvInputBackend`).
//!
//! Vendor HID device VID 0x00FF / PID 0xBACC. Movement is a 65-byte output
//! report, report id 64, command 5 subtype 4, dx/dy split into ±127 steps.

use super::hid::{enumerate, open, HidDevice};
use windows::Win32::Devices::HumanInterfaceDevice::HidD_SetOutputReport;
use windows::Win32::Foundation::{CloseHandle, GetLastError, GENERIC_READ, GENERIC_WRITE, HANDLE};

const VID: u16 = 255;
const PID: u16 = 47820;
const REPORT_LEN: usize = 65;
const MOVE_STEP: i32 = 127;

pub(super) fn frame(dx: i32, dy: i32) -> [u8; REPORT_LEN] {
    let mut report = [0u8; REPORT_LEN];
    report[0] = 64;
    report[1] = 5;
    report[2] = 4;
    report[3] = 0;
    report[4] = (dx & 0xFF) as u8;
    report[5] = (dy & 0xFF) as u8;
    report
}

fn is_target(device: &HidDevice) -> bool {
    device.vid == VID
        && device.pid == PID
        && (device.out_len == 0 || device.out_len as usize == REPORT_LEN)
}

fn preferred(device: &HidDevice) -> bool {
    matches!((device.usage_page, device.usage), (0xFFEE, 204) | (0xFFAA, 187))
}

/// Capability probe for the reference fallback (mode 6/7 → 5).
pub(super) fn present() -> bool {
    enumerate().iter().any(is_target)
}

fn connect() -> Option<HANDLE> {
    let devices = enumerate();
    let mut targets: Vec<&HidDevice> = devices.iter().filter(|d| is_target(d)).collect();
    targets.sort_by_key(|device| !preferred(device));
    for device in targets {
        if let Some(handle) = open(&device.path, GENERIC_READ.0 | GENERIC_WRITE.0) {
            crate::logln!("[input] GVInput 已连接 {}", device.path);
            return Some(handle);
        }
    }
    None
}

pub(super) struct GvInput {
    handle: Option<HANDLE>,
    last_try: Option<std::time::Instant>,
    reported: bool,
}

impl GvInput {
    pub(super) fn new() -> Self {
        let mut backend = Self {
            handle: None,
            last_try: None,
            reported: false,
        };
        backend.recover();
        backend
    }

    fn recover(&mut self) {
        self.last_try = Some(std::time::Instant::now());
        match connect() {
            Some(handle) => {
                self.handle = Some(handle);
                self.reported = false;
            }
            None => {
                if !self.reported {
                    self.reported = true;
                    crate::logwarn!("[input] 未找到 GVInput HID 设备 (VID 00FF/PID BACC)");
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

    fn close(&mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = unsafe { CloseHandle(handle) };
        }
    }

    fn send_step(&mut self, dx: i32, dy: i32) -> bool {
        let Some(handle) = self.handle else {
            return false;
        };
        let report = frame(dx, dy);
        if unsafe {
            HidD_SetOutputReport(
                handle,
                report.as_ptr() as *const core::ffi::c_void,
                report.len() as u32,
            )
        } {
            return true;
        }
        let code = unsafe { GetLastError().0 };
        crate::logwarn!("[input] GVInput 发送失败 (code={code})");
        self.close();
        false
    }

    pub(super) fn move_rel(&mut self, dx: i32, dy: i32, _ms: i32) -> bool {
        if !self.ensure_ready() {
            return false;
        }
        if dx == 0 && dy == 0 {
            return true;
        }
        let mut rest_x = dx;
        let mut rest_y = dy;
        let mut steps = 0;
        while rest_x != 0 || rest_y != 0 {
            steps += 1;
            if steps > 512 {
                return false;
            }
            let step_x = rest_x.clamp(-MOVE_STEP, MOVE_STEP);
            let step_y = rest_y.clamp(-MOVE_STEP, MOVE_STEP);
            if !self.send_step(step_x, step_y) {
                return false;
            }
            rest_x -= step_x;
            rest_y -= step_y;
            if rest_x != 0 || rest_y != 0 {
                std::thread::yield_now();
            }
        }
        true
    }
}

impl Drop for GvInput {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::frame;

    #[test]
    fn report_layout_matches_gvinput() {
        let report = frame(-127, 64);
        assert_eq!(&report[..6], &[64, 5, 4, 0, 0x81, 64]);
        assert_eq!(report.len(), 65);
        assert!(report[6..].iter().all(|byte| *byte == 0));
    }
}
