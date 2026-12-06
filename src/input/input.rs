use super::*;

use super::keys::cursor_pos;
use super::win32::{mouse_event_move, mouse_input, split_steps};

impl Input {
    pub fn new(
        cfg: &Config,
        curve_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Self {
        let mut input = Self {
            method: cfg.move_method,
            win32: Win32Output::from_raw(cfg.win32_output),
            swallowed: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            moves: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            curve_cancel,
            ghub: None,
            kmbox: None,
            makcu: None,
            gvinput: None,
            external_hid: None,
            kmnet_ms: cfg.kmnet_ms.max(1),
            left_down: false,
            left_backend_held: false,
            bezier: Default::default(),
        };

        match input.method {
            MOVE_SENDINPUT => {}
            MOVE_GHUB => match GHub::load() {
                Some(api) => input.ghub = Some(api),
                None => {
                    // 只有「连 gh.dll 都找不到」才回退；Agulll 失败不算，因为驱动
                    // 可能稍后才启动，`ensure_ready` 会自己重试。
                    crate::logwarn!(
                        "[input] gh.dll 不可用，改用 SendInput（把 G HUB 安装目录里的 gh.dll 放到程序目录即可）"
                    );
                    input.method = MOVE_SENDINPUT;
                }
            },
            MOVE_KMBOX => {
                input.kmbox =
                    kmbox::KmBox::new(&cfg.kmnet_ip, cfg.kmnet_port, &cfg.kmnet_uuid);
            }
            MOVE_MAKCU => input.makcu = Some(makcu::Makcu::new(cfg.makcu_com_port)),
            MOVE_GVINPUT => input.gvinput = Some(gvinput::GvInput::new()),
            MOVE_EXTERNAL_HID => {
                if external_hid::present() {
                    input.external_hid = Some(external_hid::ExternalHid::new());
                } else {
                    crate::logwarn!("[input] 未找到外部 HID 设备，按原版回退");
                    input.use_gv_or_win32();
                }
            }
            MOVE_HIDMAESTRO => {
                crate::logwarn!(
                    "[input] HIDMaestro 需要其驱动与 HIDMaestro.Core.dll，本构建不支持，按原版回退"
                );
                input.use_gv_or_win32();
            }
            other => {
                crate::logwarn!("[input] unknown move method {other}, using SendInput");
                input.method = MOVE_SENDINPUT;
            }
        }

        input
    }

    /// Reference fallback for modes 6/7: GVInput when its device is present,
    /// otherwise the Win32 mouse.
    fn use_gv_or_win32(&mut self) {
        if gvinput::present() {
            self.method = MOVE_GVINPUT;
            self.gvinput = Some(gvinput::GvInput::new());
        } else {
            self.method = MOVE_SENDINPUT;
        }
    }

    /// Backend pacing budget for one step. KMBox uses the reference
    /// `ForAimStep`; MAKCU passes `kmnetms` straight through. The HID backends
    /// ignore it, and Bezier sub-steps pass 0 because the worker paces them.
    fn step_ms(&self, pixel_mag: i32, steps: i32) -> i32 {
        match self.method {
            MOVE_KMBOX => kmbox::for_aim_step(self.kmnet_ms, pixel_mag),
            // Reference `EnqueueSmoothMove`: non-KMBox methods divide the
            // budget across the split steps.
            MOVE_MAKCU => (self.kmnet_ms / steps.max(1)).max(1),
            _ => 0,
        }
    }

    /// Relative mouse movement in counts.
    ///
    /// 大幅位移拆成多段发送（每段 ≤ `SMOOTH_STEP_PX`，最多 `MAX_SPLIT_STEPS` 段），
    /// 与 Aster 的 `AimCommandExecutor.EnqueueSmoothMove` 同一策略：一帧瞬移 90 px
    /// 在屏幕上是一跳，拆段后是一段可读的轨迹。
    pub fn move_rel(&mut self, dx: i32, dy: i32) {
        if dx == 0 && dy == 0 {
            return;
        }
        let steps = split_steps(dx, dy);
        if steps <= 1 {
            self.move_rel_once(dx, dy, self.step_ms(dx.abs() + dy.abs(), 1));
            return;
        }
        let mut rest_x = dx;
        let mut rest_y = dy;
        for index in 0..steps {
            let left = steps - index;
            let step_x = rest_x / left as i32;
            let step_y = rest_y / left as i32;
            rest_x -= step_x;
            rest_y -= step_y;
            if step_x != 0 || step_y != 0 {
                let ms = self.step_ms(step_x.abs() + step_y.abs(), steps);
                self.move_rel_once(step_x, step_y, ms);
            }
        }
    }

    /// Move output: `AimCommandExecutor.ExecuteCurved` splits the frame's
    /// movement into Bezier sub-steps and the target's pump sends them paced by
    /// `KmnetMs`. Sending the whole vector in one burst makes the crosshair jump
    /// once per inference frame — at 30–45 fps that is the visible stutter. Here
    /// the sub-steps spread over `duration_ms` (at most half the frame interval),
    /// so the game samples a short glide instead of a teleport.
    ///
    /// The backend has no duration parameter, so pacing is done by sleeping
    /// between sub-steps on absolute deadlines. `duration_ms <= 0` keeps the old
    /// burst behavior.
    pub(crate) fn move_aim_bezier(&mut self, dx: i32, dy: i32, duration_ms: i32) {
        const RELAXED: std::sync::atomic::Ordering = std::sync::atomic::Ordering::Relaxed;
        // A new pull starts from a clean cancel state; only a release or a
        // stop request set this flag while the curve is running.
        self.curve_cancel.store(false, RELAXED);
        let duration = duration_ms.clamp(0, 16);
        let steps = self.bezier.build_steps(
            dx,
            dy,
            bezier::DEFAULT_STRENGTH,
            duration.max(1),
            bezier::DEFAULT_MODE,
        );
        let total: u64 = steps.iter().map(|(_, _, ms)| (*ms).max(0) as u64).sum();
        if duration <= 0 || total == 0 {
            for (step_x, step_y, _) in steps {
                if self.curve_cancel.load(RELAXED) {
                    break;
                }
                self.move_rel_once(step_x, step_y, 0);
            }
            return;
        }
        // Absolute deadlines: a sleep overshoot on one step is absorbed by the
        // next instead of adding up, so the whole vector still lands inside the
        // frame even with 1 ms Windows timer granularity.
        let started = std::time::Instant::now();
        let scale = f64::from(duration) / total as f64;
        let mut due_ms = 0.0f64;
        for (step_x, step_y, ms) in steps {
            // `CommandPump.CancelPendingAimMoves`: after the aim key is
            // released the remaining sub-steps are dropped, so the crosshair
            // does not keep gliding for another frame.
            if self.curve_cancel.load(RELAXED) {
                break;
            }
            self.move_rel_once(step_x, step_y, 0);
            due_ms += f64::from(ms.max(0)) * scale;
            let due = started + std::time::Duration::from_secs_f64(due_ms / 1000.0);
            if let Some(wait) = due.checked_duration_since(std::time::Instant::now()) {
                std::thread::sleep(wait);
            }
        }
    }

    fn move_rel_once(&mut self, dx: i32, dy: i32, ms: i32) {
        if dx == 0 && dy == 0 {
            return;
        }
        // Hardware boxes never move the Windows cursor, so probing would mark
        // every step as swallowed. Only the system-input backends are checked.
        let probe = matches!(self.method, MOVE_SENDINPUT | MOVE_GHUB).then(cursor_pos).flatten();
        self.moves
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.move_rel_inner(dx, dy, ms);
        // A zero cursor delta after a non-zero request on the desktop means the
        // movement was dropped (anti-cheat hook, locked input). Only meaningful in
        // exclusive fullscreen games the cursor does not move either way, so this
        // counter is diagnostic, never corrective.
        if let (Some(before), Some(after)) = (probe, cursor_pos()) {
            if before == after {
                self.swallowed
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
        }
    }

    fn win32_move(&self, dx: i32, dy: i32) {
        match self.win32 {
            Win32Output::MouseEvent => mouse_event_move(dx, dy),
            Win32Output::SendInput => mouse_input(dx, dy, MOUSEEVENTF_MOVE),
        }
    }

    fn move_rel_inner(&mut self, dx: i32, dy: i32, ms: i32) {
        let moved = match self.method {
            MOVE_GHUB => self.ghub.as_ref().is_some_and(|api| api.move_rel(dx, dy)),
            MOVE_KMBOX => self
                .kmbox
                .as_mut()
                .is_some_and(|api| api.move_rel(dx, dy, ms)),
            MOVE_MAKCU => self
                .makcu
                .as_mut()
                .is_some_and(|api| api.move_rel(dx, dy, ms)),
            MOVE_GVINPUT => self
                .gvinput
                .as_mut()
                .is_some_and(|api| api.move_rel(dx, dy, ms)),
            MOVE_EXTERNAL_HID => self
                .external_hid
                .as_mut()
                .is_some_and(|api| api.move_rel(dx, dy, ms)),
            _ => false,
        };
        if !moved {
            // The reference dispatcher degrades to its Win32 fallback and
            // retries the selected device on the next command.
            self.win32_move(dx, dy);
        }
    }

    /// Left button through the hardware backend when this method supports it.
    /// The reference dispatcher routes methods 3..=5 to the backend, but the
    /// GVInput backend itself clicks through `KeyboardInjector` (Win32 here).
    fn backend_left(&mut self, down: bool) -> bool {
        match self.method {
            MOVE_KMBOX => self.kmbox.as_mut().is_some_and(|api| api.left(down)),
            MOVE_MAKCU => self.makcu.as_mut().is_some_and(|api| api.left(down)),
            _ => false,
        }
    }

    /// Whether the synthetic left button is currently held down.
    pub fn left_down(&self) -> bool {
        self.left_down
    }

    pub fn release_left(&mut self) {
        if !self.left_down {
            return;
        }
        // If the hardware device vanished, still release the Win32 fallback
        // button (the reference does the same in `LeftUp`).
        let released = self.left_backend_held && self.backend_left(false);
        if !released {
            mouse_input(0, 0, MOUSEEVENTF_LEFTUP);
        }
        self.left_down = false;
        self.left_backend_held = false;
    }

    pub fn press_left(&mut self) {
        self.left_backend_held = self.backend_left(true);
        if !self.left_backend_held {
            mouse_input(0, 0, MOUSEEVENTF_LEFTDOWN);
        }
        self.left_down = true;
    }
}
