
pub(super) struct GHub {
    mach_move: unsafe extern "system" fn(i32, i32),
    /// `Agulll()` 打开驱动句柄：失败时 `Mach_Move` 是空操作（实测：驱动没装/没
    /// 启动时它返回 false，调用后鼠标一动不动）。所以每次移动前按需重试。
    open: unsafe extern "system" fn() -> windows::core::BOOL,
    ready: std::cell::Cell<bool>,
    last_check: std::cell::Cell<Option<std::time::Instant>>,
    /// 驱动模块：手动映射（无 `HMODULE`）或降级后的已加载句柄；跨会话复用。
    _lib: crate::hide::HiddenLibrary,
}

/// Where the Logitech driver module can live. `LoadLibraryW("gh.dll")` alone only
/// searches System32 and PATH, which misses every normal G HUB install.
fn gh_candidates() -> Vec<String> {
    let mut out = vec!["gh.dll".to_string()];
    for base in [
        r"C:\Program Files\LGHUB",
        r"C:\Program Files (x86)\LGHUB",
        r"C:\Program Files\Logitech\LGHUB",
        r"C:\Program Files\Logitech\LGHUB",
        r"C:\Program Files\Logitech Gaming Software",
        r"C:\Program Files (x86)\Logitech Gaming Software",
        r"C:\Windows\System32",
    ] {
        out.push(format!("{base}\\gh.dll"));
    }
    for env in ["LOCALAPPDATA", "PROGRAMDATA"] {
        if let Ok(base) = std::env::var(env) {
            out.push(format!("{base}\\LGHUB\\gh.dll"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        out.push(cwd.join("gh.dll").to_string_lossy().to_string());
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            out.push(dir.join("gh.dll").to_string_lossy().to_string());
        }
    }
    out
}

impl GHub {
    pub(super) fn load() -> Option<Self> {
        let mut found = None;
        for candidate in gh_candidates() {
            let path = std::path::Path::new(&candidate);
            if let Some(library) = crate::hide::load_library_hidden(path, "gh.dll") {
                crate::logln!("[input] 加载罗技驱动 {candidate}");
                found = Some(library);
                break;
            }
        }
        let lib = match found {
            Some(library) => library,
            None => {
                crate::logwarn!(
                    "[input] 未找到 gh.dll（已尝试 {} 个位置：G HUB/LGS/LGHUB、System32、程序目录）",
                    gh_candidates().len()
                );
                return None;
            }
        };
        unsafe {
            // 原程序也是这么做的：调一次 `Agulll()` 打日志，成功失败都继续。
            // 我们之前在这里 `return None`，于是 G HUB 没启动就整个回退 SendInput，
            // 之后即使把 G HUB 打开也不会生效——这就是「G HUB 无法移动」。
            let init: unsafe extern "system" fn() -> windows::core::BOOL =
                std::mem::transmute(crate::hide::proc(&lib, "Agulll")?);
            let open: unsafe extern "system" fn() -> windows::core::BOOL =
                std::mem::transmute(crate::hide::proc(&lib, "Agulll")?);
            let mach_move: unsafe extern "system" fn(i32, i32) =
                std::mem::transmute(crate::hide::proc(&lib, "Mach_Move")?);
            let ready = init().as_bool();
            if ready {
                crate::logln!("[input] 罗技驱动初始化成功（Agulll=true）");
            } else {
                crate::logwarn!(
                    "[input] 罗技驱动未就绪（Agulll=false）：请确认 G HUB/LGS 已安装并在运行；期间自动改用 SendInput，驱动就绪后自动切回"
                );
            }
            Some(Self {
                mach_move,
                open,
                ready: std::cell::Cell::new(ready),
                last_check: std::cell::Cell::new(Some(std::time::Instant::now())),
                _lib: lib,
            })
        }
    }

    /// 驱动是否就绪。未就绪时每 2 秒重试一次 `Agulll()`，这样先生成程序、
    /// 后启动 G HUB 也能自动恢复。
    fn ensure_ready(&self) -> bool {
        if self.ready.get() {
            return true;
        }
        let now = std::time::Instant::now();
        if let Some(at) = self.last_check.get() {
            if now.duration_since(at).as_millis() < 2000 {
                return false;
            }
        }
        self.last_check.set(Some(now));
        let ok = unsafe { (self.open)().as_bool() };
        if ok {
            self.ready.set(true);
            crate::logln!("[input] 罗技驱动已就绪，切回 G HUB 移动");
        }
        ok
    }

    pub(super) fn move_rel(&self, dx: i32, dy: i32) -> bool {
        if !self.ensure_ready() {
            return false;
        }
        unsafe { (self.mach_move)(dx, dy) }
        true
    }
}
