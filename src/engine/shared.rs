use super::*;
use super::session_settings::ConfigState;

/// Snapshot the UI polls for the status page.
#[derive(Clone, Debug)]
pub struct Status {
    pub running: bool,
    pub fps: f64,
    pub boxes: usize,
    pub target: Option<usize>,
    pub locked: bool,
    pub model_name: String,
    pub model_path: String,
    pub device: String,
    pub img_size: usize,
    pub move_method: i32,
    pub error: Option<String>,
    pub frames: u64,
    pub class_enabled: usize,
    pub class_total: usize,
    pub model_format: String,
    pub num_classes: i32,
    pub infer_on: bool,
    /// Movements the cursor did not follow (input eaten by a hook).
    pub swallowed: u64,
}

impl Default for Status {
    fn default() -> Self {
        Self {
            running: false,
            fps: 0.0,
            boxes: 0,
            target: None,
            locked: false,
            model_name: String::new(),
            model_path: String::new(),
            device: String::new(),
            img_size: 0,
            move_method: 0,
            error: None,
            frames: 0,
            class_enabled: 0,
            class_total: 0,
            model_format: String::new(),
            num_classes: 0,
            infer_on: true,
            swallowed: 0,
        }
    }
}

/// Which hotkey the next captured key press should be written to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CaptureSlot {
    Aim1,
    Aim2,
    Aim3,
    Trigger,
    Recoil,
    SwitchPart,
    KeyF9,
    KeyF10,
    KeyF4,
    KeyPartUp,
    KeyPartDown,
    KeyOffsetLeft,
    KeyOffsetRight,
    SpeedUp,
    SpeedDown,
}

impl CaptureSlot {
    pub fn label(self) -> &'static str {
        match self {
            CaptureSlot::Aim1 => "自瞄热键1",
            CaptureSlot::Aim2 => "自瞄热键2",
            CaptureSlot::Aim3 => "自瞄热键3",
            CaptureSlot::Trigger => "扳机热键",
            CaptureSlot::Recoil => "压枪热键",
            CaptureSlot::SwitchPart => "切换部位热键",
            CaptureSlot::KeyF9 => "窗口隐藏热键",
            CaptureSlot::KeyF10 => "推理开关热键",
            CaptureSlot::KeyF4 => "保存退出热键",
            CaptureSlot::KeyPartUp => "部位上切换热键",
            CaptureSlot::KeyPartDown => "部位下切换热键",
            CaptureSlot::KeyOffsetLeft => "偏移左热键",
            CaptureSlot::KeyOffsetRight => "偏移右热键",
            CaptureSlot::SpeedUp => "速度增加热键",
            CaptureSlot::SpeedDown => "速度减少热键",
        }
    }
}

/// State shared between the GPUI window and the engine thread.
pub struct Shared {
    pub(super) config_state: Mutex<ConfigState>,
    pub(super) config_path: std::path::PathBuf,
    pub store: Mutex<ModelStore>,
    pub status: Mutex<Status>,
    pub classes: Mutex<ClassFilter>,
    /// Inference on/off, driven by F10 and the UI button.
    pub infer_on: AtomicBool,
    /// Bumped on every `update_config`; the engine re-reads the live settings
    /// when it changes, without rebuilding the session.
    pub config_gen: AtomicU64,
    /// Bumped on every status write so the UI can skip idle repaints.
    pub status_gen: AtomicU64,
    /// Set by the UI; the engine consumes it on the next key press.
    pub(super) capture: Mutex<Option<CaptureSlot>>,
    /// First capture frame only records the key state as a baseline, so the
    /// click that pressed 设置 never binds itself.
    capture_primed: AtomicBool,
    /// Key state from the previous capture frame.
    pub(super) capture_prev: Mutex<[bool; 256]>,
    /// Filled by the engine when a capture completes; the UI drains it.
    pub(super) capture_result: Mutex<Option<(CaptureSlot, i32)>>,
    /// Set by the UI when the session must be rebuilt (model / device change).
    pub(super) reload: AtomicBool,
    pub(super) stop: AtomicBool,
}

impl Shared {
    pub fn new(cfg: Config, store: ModelStore, config_path: std::path::PathBuf) -> Arc<Self> {
        Arc::new(Self {
            config_state: Mutex::new(ConfigState::new(cfg)),
            config_path,
            store: Mutex::new(store),
            status: Mutex::new(Status::default()),
            classes: Mutex::new(ClassFilter::default()),
            infer_on: AtomicBool::new(true),
            config_gen: AtomicU64::new(1),
            status_gen: AtomicU64::new(1),
            capture: Mutex::new(None),
            capture_primed: AtomicBool::new(false),
            capture_prev: Mutex::new([false; 256]),
            capture_result: Mutex::new(None),
            reload: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        })
    }

    pub fn config(&self) -> Config {
        self.config_state.lock().map(|state| state.active.clone()).unwrap_or_default()
    }

    pub fn update_config(&self, edit: impl FnOnce(&mut Config)) {
        if let Ok(mut state) = self.config_state.lock() {
            edit(&mut state.active);
            self.config_gen.fetch_add(1, Ordering::SeqCst);
        }
    }

    pub fn persist(&self) -> Result<()> {
        let state = self.config_state.lock().map_err(|_| anyhow::anyhow!("配置状态异常"))?;
        state.active.save(&self.config_path)
    }

    pub fn status(&self) -> Status {
        let session_error = self.config_state.lock().ok().and_then(|state| state.error.clone());
        let mut status = self.status.lock().map(|s| s.clone()).unwrap_or_default();
        if session_error.is_some() {
            status.error = session_error;
        }
        status
    }

    /// Applies a status update and publishes it to the UI poll.
    pub fn update_status<R>(&self, edit: impl FnOnce(&mut Status) -> R) -> Option<R> {
        let result = self.status.lock().ok().map(|mut status| edit(&mut status));
        if result.is_some() {
            self.status_gen.fetch_add(1, Ordering::SeqCst);
        }
        result
    }

    /// Read-only check used by the UI poll; render consumes the value.
    pub fn has_capture_result(&self) -> bool {
        self.capture_result
            .lock()
            .ok()
            .is_some_and(|slot| slot.is_some())
    }

    pub fn inferring(&self) -> bool {
        self.infer_on.load(Ordering::Relaxed)
    }

    pub fn set_inferring(&self, on: bool) {
        self.infer_on.store(on, Ordering::Relaxed);
    }

    pub fn request_capture(&self, slot: CaptureSlot) {
        if let Ok(mut guard) = self.capture.lock() {
            *guard = Some(slot);
        }
        self.capture_primed.store(false, Ordering::SeqCst);
    }

    pub fn cancel_capture(&self) {
        if let Ok(mut guard) = self.capture.lock() {
            *guard = None;
        }
        self.capture_primed.store(false, Ordering::SeqCst);
    }

    pub(super) fn capture_primed(&self) -> bool {
        self.capture_primed.load(Ordering::SeqCst)
    }

    pub(super) fn mark_primed(&self) {
        self.capture_primed.store(true, Ordering::SeqCst);
    }

    /// Puts the slot back without resetting the baseline: a frame that captured
    /// nothing must not make the next frame look "first" again.
    pub(super) fn keep_capture(&self, slot: CaptureSlot) {
        if let Ok(mut guard) = self.capture.lock() {
            *guard = Some(slot);
        }
    }

    pub fn take_capture_result(&self) -> Option<(CaptureSlot, i32)> {
        self.capture_result.lock().ok().and_then(|mut g| g.take())
    }

    pub(super) fn take_capture(&self) -> Option<CaptureSlot> {
        self.capture.lock().ok().and_then(|mut g| g.take())
    }

    pub fn request_stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    pub fn stopping(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

}
