//! UI state shared by every page.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{Context, FocusHandle, ScrollHandle};

use crate::config::Config;
use crate::engine::{CaptureSlot, Shared};

use super::jobs::{with_store, Message, Pending};
use super::page::{ClassBatch, JobResult, LogFilter, ModelFilter, Page};

pub struct IveApp {
    pub(super) shared: Arc<Shared>,
    /// 后台任务结果队列（UI 线程轮询消费）。
    pub(super) jobs: Arc<std::sync::Mutex<Vec<JobResult>>>,
    /// 已有对话框在后台运行：重复点击直接忽略，不再叠一个。
    pub(super) job_running: Arc<std::sync::atomic::AtomicBool>,
    pub(super) page: Page,
    pub(super) cfg: Config,
    pub(super) cfg_gen: u64,
    pub(super) seen_config_gen: u64,
    pub(super) seen_status_gen: u64,
    pub(super) seen_log_gen: u64,
    pub(super) seen_infer: bool,
    pub(super) seen_reload: bool,
    pub(super) ui_trace: bool,
    pub(super) ui_renders: u64, pub(super) ui_notifies: u64, pub(super) ui_cfg_clones: u64,
    pub(super) ui_window: Instant,
    pub(super) selected: Option<String>,
    pub(super) model_editor: Option<super::model_modal::ModelEditor>,
    pub(super) message: Option<Message>,
    pub(super) pending: Option<Pending>,
    pub(super) open_dropdown: Option<&'static str>,
    pub(super) log_filter: LogFilter,
    pub(super) model_filter: ModelFilter,
    pub(super) scrolls: Vec<ScrollHandle>,
    /// Hotkey slot currently waiting for a key press (mirrors the engine state so
    /// the row can show it). `Cell` keeps `hotkey_row(&self)` usable.
    pub(super) capturing: std::cell::Cell<Option<CaptureSlot>>,
    /// Frames left to keep re-rendering; also keeps the captured key visible.
    pub(super) watch_frames: u32,
    /// Clicks before this moment are ignored: the window can surface under a
    /// resting cursor, and gpui would otherwise deliver a stray click.
    pub(super) armed_at: Instant,
    /// One focus handle per inline text field: sharing one makes every field
    /// track the same focus and show focus styles at once.
    pub(super) text_focus:
        std::cell::RefCell<std::collections::HashMap<&'static str, FocusHandle>>,
    pub(super) editing: Option<&'static str>,
    pub(super) edit_buffer: String,
    pub(super) edit_error: Option<String>,
    /// Stable focus handle per dropdown field, created lazily on first render.
    pub(super) dropdown_focus:
        std::cell::RefCell<std::collections::HashMap<&'static str, FocusHandle>>,
    /// Highlighted enabled-option index inside the open dropdown.
    pub(super) dropdown_cursor: std::cell::Cell<usize>,
    /// First close attempt on a dirty model editor only arms this flag.
    pub(super) discard_armed: bool,
    /// Focus target for the model editor; focused on the next render after open.
    pub(super) modal_focus: FocusHandle,
    pub(super) focus_modal: bool,
    /// Live slider preview; committed to config on release.
    pub(super) slider_drag: Option<super::slider_spec::SliderDrag>,
    /// Per-surface adaptive glass tokens and their transition state.
    pub(super) glass: std::rc::Rc<std::cell::RefCell<super::glass_runtime::GlassEngine>>,
    pub(super) motion: std::rc::Rc<std::cell::RefCell<super::motion_state::MotionState>>,
    pub(super) glass_images: std::rc::Rc<std::cell::RefCell<super::glass_optics::SceneImages>>,
}

impl IveApp {
    pub(super) fn new(shared: Arc<Shared>, cx: &mut Context<Self>) -> Self {
        // Read the generation before cloning: if the engine updates the config
        // in between, the next poll sees the newer generation and resyncs.
        let seen_config_gen = shared.config_gen.load(std::sync::atomic::Ordering::SeqCst);
        let cfg = shared.config();
        let selected = if cfg.current_model.is_empty() {
            None
        } else {
            Some(cfg.current_model.clone())
        };
        let jobs = Arc::new(std::sync::Mutex::new(Vec::new()));

        // 后台补全旧模型库条目的图结构数据（类别数、输出张量），不阻塞 UI 线程。
        let probe_shared = shared.clone();
        let probe_jobs = jobs.clone();
        std::thread::spawn(move || {
            let missing: Vec<(String, std::path::PathBuf)> = with_store(&probe_shared, |store| {
                store
                    .entries()
                    .iter()
                    .filter(|e| e.output_shape.is_empty() && e.path().is_file())
                    .map(|e| (e.id.clone(), e.path()))
                    .collect()
            })
            .unwrap_or_default();
            for (id, path) in missing {
                let probe = crate::models::probe_model(&path);
                if with_store(&probe_shared, |store| store.update_probe(&id, &probe)).is_some() {
                    if let Ok(mut queue) = probe_jobs.lock() {
                        queue.push(JobResult::ProbeUpdated);
                    }
                }
            }
        });

        // 面板需要在没有点击时也能看到引擎侧的变化（热键调部位/偏移、状态数字）：
        // gpui 没有跨线程唤醒，所以每 200 ms 自轮询一次，`render` 里从 `Shared` 同步。
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                // 后台任务/引擎状态只在变化时唤醒；200 ms 定时器只做兜底。
                if this
                    .update(cx, |app, cx| {
                        app.trace_ui();
                        let changed = app.poll_revision_changed();
                        let jobs = app.drain_jobs(cx);
                        if changed || jobs || app.shared.has_capture_result() {
                            app.ui_notifies += 1;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        let seen_status_gen = shared.status_gen.load(std::sync::atomic::Ordering::SeqCst);
        let seen_log_gen = crate::log::revision();
        let seen_infer = shared.inferring();
        let seen_reload = shared.reloading();
        let scrolls = (0..Page::ALL.len()).map(|_| ScrollHandle::new()).collect();
        Self {
            shared,
            jobs,
            job_running: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            page: Page::Home,
            cfg,
            cfg_gen: seen_config_gen,
            seen_config_gen,
            seen_status_gen,
            seen_log_gen,
            seen_infer,
            seen_reload,
            ui_trace: std::env::var_os("IVE_UI_IDLE_TRACE").is_some(),
            ui_renders: 0, ui_notifies: 0, ui_cfg_clones: 0,
            ui_window: Instant::now(),
            selected,
            model_editor: None,
            message: None,
            pending: None,
            open_dropdown: None,
            log_filter: LogFilter::All,
            model_filter: ModelFilter::All,
            scrolls,
            capturing: std::cell::Cell::new(None),
            watch_frames: 0,
            armed_at: Instant::now(),
            text_focus: std::cell::RefCell::new(std::collections::HashMap::new()),
            editing: None,
            edit_buffer: String::new(),
            edit_error: None,
            dropdown_focus: std::cell::RefCell::new(std::collections::HashMap::new()),
            dropdown_cursor: std::cell::Cell::new(0),
            discard_armed: false,
            modal_focus: cx.focus_handle(),
            focus_modal: false,
            slider_drag: None,
            glass: super::glass_runtime::engine(),
            glass_images: Default::default(),
            motion: Default::default(),
        }
    }

    pub(super) fn job_active(&self) -> bool {
        self.job_running.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub(super) fn cancel_edit(&mut self) {
        self.editing = None;
        self.edit_buffer.clear();
        self.edit_error = None;
    }

    /// Escape first cancels a live slider gesture, then closes the focused editor.
    pub(super) fn escape(&mut self, cx: &mut Context<Self>) {
        if self.slider_drag.take().is_some() {
            cx.notify();
            return;
        }
        if self.open_dropdown.is_some() {
            self.open_dropdown = None;
            cx.notify();
            return;
        }
        if self.editing.is_some() {
            self.cancel_edit();
            cx.notify();
            return;
        }
        if self.model_editor.is_some() {
            self.close_model_editor(cx);
        }
    }

    pub(super) fn focus_for(&self, field: &'static str, cx: &gpui::App) -> FocusHandle {
        let mut map = self.text_focus.borrow_mut();
        map.entry(field).or_insert_with(|| cx.focus_handle()).clone()
    }

    /// False during the first moments after the window appears.
    pub(super) fn armed(&self) -> bool {
        self.armed_at.elapsed() >= Duration::from_millis(450)
    }

    pub(super) fn note(&mut self, text: impl Into<String>, error: bool, cx: &mut Context<Self>) {
        self.message = Some(Message {
            text: text.into(),
            error,
        });
        cx.notify();
    }

    pub(super) fn resolution_label(&self, active_size: usize) -> String {
        match (self.cfg.image_size, active_size) {
            (requested, _) if requested > 0 => requested.to_string(),
            (_, 0) => "自动".to_string(),
            (_, size) => format!("自动（{size}）"),
        }
    }

    pub(super) fn edit_settings(
        &mut self,
        edit: impl FnOnce(&mut Config),
        reload: bool,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = self.shared.edit_settings(edit, reload) {
            self.note(format!("保存配置失败：{err:#}"), true, cx);
        }
        cx.notify();
    }

    pub(super) fn canvas_color(&self) -> u32 {
        super::theme::parse_hex_color(&self.cfg.ui_bg_color, super::theme::CANVAS)
    }

    pub(super) fn scene_color(&self) -> u32 {
        super::theme::parse_hex_color(&self.cfg.ui_scene_color, super::theme::SCENE)
    }

    pub(super) fn scroll(&self) -> &ScrollHandle {
        &self.scrolls[self.page.index()]
    }

    /// Backend name for the active device, shared by the home hero and the
    /// capture page's backend card.
    pub(super) fn backend_label(&self) -> String {
        match crate::backend::cached()
            .backends
            .iter()
            .find(|backend| backend.device == self.cfg.device)
        {
            Some(backend) if backend.available => backend.name.to_string(),
            Some(backend) => format!("{}（不可用）", backend.name),
            None => "CPU".to_string(),
        }
    }

    pub(super) fn fov_badge(&self) -> String {
        let level = self.cfg.speed_level();
        format!(
            "{level} 档 · 1 屏幕 px ≈ {:.2} counts",
            crate::aim::edge::converge_ratio(level),
        )
    }

    pub(super) fn capture_badge(&self) -> Option<String> {
        let img_size = self.shared.status().img_size;
        (img_size > 0).then(|| {
            let screen = crate::capture::primary_size();
            let short = screen.0.min(screen.1).max(64) as usize;
            let cap = crate::engine::scaled_capture_size_for(&self.cfg, img_size, short);
            format!("视野 {cap}×{cap}px")
        })
    }

    /// Used by the class batch buttons in the combat page.
    pub(super) fn batch(&mut self, action: ClassBatch, cx: &mut Context<Self>) {
        self.class_batch(action, cx);
    }
}
