//! `kb.dll` network backend (original `移动方式 = 3`, `KmBoxBackend`).
//!
//! The vendor DLL does the network transport; we only load its four exports:
//! `kmNet_init(ip, port, uuid)`, `kmNet_mouse_move`, `kmNet_mouse_move_auto`
//! and `kmNet_mouse_left`.


use std::ffi::CString;

type InitFn = unsafe extern "system" fn(*const u8, *const u8, *const u8) -> i32;
type MoveFn = unsafe extern "system" fn(i32, i32) -> i32;
type MoveAutoFn = unsafe extern "system" fn(i32, i32, i32) -> i32;
type LeftFn = unsafe extern "system" fn(i32) -> i32;

/// `KmInputTiming.ForAimStep`: method 3 budgets 2/4/6 ms per step. 6 ms still
/// takes the untimed `kmNet_mouse_move` path in the reference backend.
pub(super) fn for_aim_step(user_ms: i32, pixel_mag: i32) -> i32 {
    let user = user_ms.max(1);
    if pixel_mag <= 12 {
        2
    } else if pixel_mag <= 32 {
        user.min(4)
    } else {
        user.min(6)
    }
}

pub(super) struct KmBox {
    init: InitFn,
    move_fn: Option<MoveFn>,
    move_auto: MoveAutoFn,
    left: Option<LeftFn>,
    ip: CString,
    port: CString,
    uuid: CString,
    ready: bool,
    last_try: Option<std::time::Instant>,
    reported: bool,
    /// kb.dll：手动映射（无 `HMODULE`）或降级后的已加载句柄；跨会话复用。
    _lib: crate::hide::HiddenLibrary,
}

fn candidates() -> Vec<std::path::PathBuf> {
    let base = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.to_path_buf()))
        .unwrap_or_default();
    vec![
        base.join("kb.dll"),
        base.join("dll").join("x64").join("kb.dll"),
        base.join("native").join("kb.dll"),
    ]
}

fn cstring(value: &str, fallback: &str) -> CString {
    CString::new(if value.trim().is_empty() { fallback } else { value })
        .unwrap_or_else(|_| CString::new(fallback).expect("static fallback"))
}

impl KmBox {
    /// `None` means `kb.dll` itself is missing; the caller keeps the method
    /// selected and movement falls back to Win32 until the DLL appears.
    pub(super) fn new(ip: &str, port: i32, uuid: &str) -> Option<Self> {
        let mut loaded = None;
        for path in candidates() {
            if !path.exists() {
                continue;
            }
            if let Some(library) = crate::hide::load_library_hidden(&path, "kb.dll") {
                crate::logln!("[input] 加载 KMBox 驱动 {}", path.display());
                loaded = Some(library);
                break;
            }
        }
        let Some(lib) = loaded else {
            crate::logwarn!(
                "[input] 未找到 kb.dll（尝试 kb.dll / dll\\x64\\kb.dll / native\\kb.dll），KMBox 不可用"
            );
            return None;
        };
        unsafe {
            let (Some(init), Some(move_auto)) = (
                crate::hide::proc(&lib, "kmNet_init"),
                crate::hide::proc(&lib, "kmNet_mouse_move_auto"),
            ) else {
                crate::logwarn!("[input] kb.dll 缺少 kmNet_init / kmNet_mouse_move_auto 导出");
                return None;
            };
            let init: InitFn = std::mem::transmute(init);
            let move_auto: MoveAutoFn = std::mem::transmute(move_auto);
            let move_fn: Option<MoveFn> = crate::hide::proc(&lib, "kmNet_mouse_move")
                .map(|entry| std::mem::transmute(entry));
            let left: Option<LeftFn> = crate::hide::proc(&lib, "kmNet_mouse_left")
                .map(|entry| std::mem::transmute(entry));
            // `kmNet_init` is a blocking network handshake. The reference runs
            // it on the first move, not during startup, so a wrong IP cannot
            // delay session creation.
            Some(Self {
                init,
                move_fn,
                move_auto,
                left,
                ip: cstring(ip, "192.168.2.188"),
                port: CString::new(if port > 0 {
                    port.to_string()
                } else {
                    "8088".to_string()
                })
                .expect("port digits"),
                uuid: cstring(uuid, "529C5C53"),
                ready: false,
                last_try: None,
                reported: false,
                _lib: lib,
            })
        }
    }

    fn connect(&mut self) {
        self.last_try = Some(std::time::Instant::now());
        let code = unsafe {
            (self.init)(
                self.ip.as_ptr() as *const u8,
                self.port.as_ptr() as *const u8,
                self.uuid.as_ptr() as *const u8,
            )
        };
        self.ready = code == 0;
        if self.ready {
            self.reported = false;
            crate::logln!("[input] KMBox 已连接");
        } else if !self.reported {
            self.reported = true;
            crate::logwarn!("[input] KMBox 连接失败 (code={code})");
        }
    }

    /// Retry at most every 2 s: `kmNet_init` is a network handshake and must
    /// not run inside every 120 Hz output tick.
    fn ensure_ready(&mut self) -> bool {
        if self.ready {
            return true;
        }
        if self
            .last_try
            .is_some_and(|at| at.elapsed().as_millis() < 2000)
        {
            return false;
        }
        self.connect();
        self.ready
    }

    pub(super) fn move_rel(&mut self, dx: i32, dy: i32, ms: i32) -> bool {
        if !self.ensure_ready() {
            return false;
        }
        let code = unsafe {
            match self.move_fn {
                Some(move_fn) if ms <= 6 => move_fn(dx, dy),
                _ => (self.move_auto)(dx, dy, ms.max(1)),
            }
        };
        if code != 0 {
            self.ready = false;
            return false;
        }
        true
    }

    pub(super) fn left(&mut self, down: bool) -> bool {
        let Some(left) = self.left else {
            return false;
        };
        if !self.ensure_ready() {
            return false;
        }
        let code = unsafe { left(i32::from(down)) };
        if code != 0 {
            self.ready = false;
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::for_aim_step;

    #[test]
    fn aim_step_budget_matches_reference() {
        assert_eq!(for_aim_step(10, 12), 2);
        assert_eq!(for_aim_step(10, 13), 4);
        assert_eq!(for_aim_step(3, 13), 3);
        assert_eq!(for_aim_step(10, 33), 6);
        assert_eq!(for_aim_step(0, 33), 1);
    }
}
