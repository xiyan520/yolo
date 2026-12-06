//! External RP2040 HID backend (original `移动方式 = 7`, `ExternalHidBackend`).
//!
//! A raw HID device (VID 0x258A / PID 0x1007, vendor usage page 0xFF00) with
//! a 17-byte feature report: `[2, 0xA5, dx lo, dx hi, dy lo, dy hi, buttons,
//! seq, xor, 0…]`, checksum = XOR of bytes 1..=7.


use super::hid::{enumerate, open, HidDevice};
use windows::Win32::Devices::HumanInterfaceDevice::HidD_SetFeature;
use windows::Win32::Foundation::{CloseHandle, GENERIC_WRITE, HANDLE};

const VID: u16 = 0x258A;
const PID: u16 = 0x1007;
const VENDOR_USAGE_PAGE: u16 = 0xFF00;
const REPORT_LEN: usize = 17;
const MAX_DELTA: i32 = 4000;

pub(super) fn frame(dx: i32, dy: i32, seq: u8) -> [u8; REPORT_LEN] {
    let mut report = [0u8; REPORT_LEN];
    report[0] = 2;
    report[1] = 0xA5;
    report[2] = (dx & 0xFF) as u8;
    report[3] = ((dx >> 8) & 0xFF) as u8;
    report[4] = (dy & 0xFF) as u8;
    report[5] = ((dy >> 8) & 0xFF) as u8;
    report[6] = 0; // buttons: the reference sends clicks through Win32
    report[7] = seq;
    report[8] = report[1..=7].iter().fold(0, |acc, byte| acc ^ byte);
    report
}

fn is_target(device: &HidDevice) -> bool {
    device.vid == VID
        && device.pid == PID
        && device.usage_page == VENDOR_USAGE_PAGE
        && device.feature_len as usize >= REPORT_LEN
}

/// Capability probe for the reference fallback (mode 7 → 6/5/1).
pub(super) fn present() -> bool {
    enumerate().iter().any(is_target)
}

fn connect() -> Option<HANDLE> {
    for device in enumerate().iter().filter(|device| is_target(device)) {
        if let Some(handle) = open(&device.path, GENERIC_WRITE.0) {
            crate::logln!("[input] 外部 HID 已连接 {}", device.path);
            return Some(handle);
        }
    }
    None
}

pub(super) struct ExternalHid {
    handle: Option<HANDLE>,
    seq: u8,
    last_try: Option<std::time::Instant>,
    reported: bool,
}

impl ExternalHid {
    pub(super) fn new() -> Self {
        let mut backend = Self {
            handle: None,
            seq: 0,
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
                self.seq = 0;
                self.reported = false;
            }
            None => {
                if !self.reported {
                    self.reported = true;
                    crate::logwarn!("[input] 未找到外部 HID 设备 (VID 258A/PID 1007)");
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

    fn send_frame(&mut self, dx: i32, dy: i32) -> bool {
        let Some(handle) = self.handle else {
            return false;
        };
        let report = frame(dx, dy, self.seq);
        self.seq = self.seq.wrapping_add(1);
        if unsafe {
            HidD_SetFeature(
                handle,
                report.as_ptr() as *const core::ffi::c_void,
                report.len() as u32,
            )
        } {
            return true;
        }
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
        for _ in 0..64 {
            if rest_x == 0 && rest_y == 0 {
                return true;
            }
            let step_x = rest_x.clamp(-MAX_DELTA, MAX_DELTA);
            let step_y = rest_y.clamp(-MAX_DELTA, MAX_DELTA);
            if !self.send_frame(step_x, step_y) {
                return false;
            }
            rest_x -= step_x;
            rest_y -= step_y;
        }
        true
    }
}

impl Drop for ExternalHid {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::frame;

    #[test]
    fn feature_report_layout_and_checksum() {
        let report = frame(0x0123, -2, 7);
        assert_eq!(&report[..9], &[2, 0xA5, 0x23, 0x01, 0xFE, 0xFF, 0, 7, 0x81]);
        assert!(report[9..].iter().all(|byte| *byte == 0));
    }
}
