//! GPUI front-end: model library, inference / parameter settings and live engine
//! status.

use gpui::prelude::*;
use gpui::{
    div, px, rgb, size, App, Application, Bounds, ClickEvent, Context, Div, FontWeight,
    ScrollHandle, SharedString, Window, WindowBounds, WindowOptions,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::engine::{CaptureSlot, Shared};
use crate::models::{ModelEntry, ModelStore, PRESETS};

const BG: u32 = 0x0b0e14;
const SIDEBAR: u32 = 0x0f131b;
const PANEL: u32 = 0x141923;
const PANEL_ALT: u32 = 0x1b2230;
const PANEL_ELEVATED: u32 = 0x1e2638;
const BORDER: u32 = 0x263042;
const BORDER_STRONG: u32 = 0x36445e;
const TEXT: u32 = 0xf1f5f9;
const MUTED: u32 = 0x8b98b0;
const DIM: u32 = 0x5e6b82;
const ACCENT: u32 = 0x38bdf8;
const ACCENT_SOFT: u32 = 0x132b3d;
const ON_ACCENT: u32 = 0x06131e;
const SELECTED: u32 = 0x182b3d;
const HOVER: u32 = 0x232c3e;
const ACCENT_HOVER: u32 = 0x7dd3fc;
const OK: u32 = 0x34d399;
const OK_BG: u32 = 0x102a24;
const WARN: u32 = 0xfbbf24;
const WARN_BG: u32 = 0x2c2210;
const DANGER: u32 = 0xf87171;
const DANGER_BG: u32 = 0x2e151b;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Models,
    Inference,
    Params,
    Others,
    Logs,
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Page::Models => "模型库",
            Page::Inference => "推理设置",
            Page::Params => "参数设置",
            Page::Others => "其他设置",
            Page::Logs => "运行日志",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Page::Models => "以列表视图管理 ONNX 模型文件、查看图结构与配置输出格式",
            Page::Inference => "配置抓屏管线、执行后端、自瞄范围与 FOV 灵敏度映射",
            Page::Params => "绑定全局快捷键、瞄准热键与部位微调按键",
            Page::Others => "筛选识别类别、调校扳机压枪与运动预测",
            Page::Logs => "查看与筛选引擎运行记录、导出诊断日志",
        }
    }

    const ALL: [Page; 5] = [Page::Models, Page::Inference, Page::Params, Page::Others, Page::Logs];
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogFilter {
    All,
    Info,
    Warn,
}

#[derive(Clone, Copy)]
enum ClassBatch {
    All,
    None,
    Enemy,
}

struct Message {
    text: String,
    error: bool,
}

/// Destructive actions need a second click on the same row.

#[derive(Clone, PartialEq)]
enum Pending {
    Delete(String),
}

/// Runs `f` against the model store without holding the lock across UI state
/// changes (which would double-borrow `self`).
fn with_store<T>(shared: &Shared, f: impl FnOnce(&mut ModelStore) -> T) -> Option<T> {
    shared.store.lock().ok().map(|mut store| f(&mut store))
}

/// 后台任务（文件对话框 / ONNX 探测 / 复制）完成后的结果，由 UI 轮询取回。
/// 原生模态对话框必须在**别的线程**上弹：在 GPUI 的 UI 线程上同步调用 `pick_file`
/// 会卡住窗口的消息泵，表现就是「点了添加模型，整个程序卡死」。
enum JobResult {
    ModelSaved {
        entry: ModelEntry,
    },
    ModelSaveFailed(String),
    Added {
        id: String,
        stem: String,
        detail: String,
    },
    Imported {
        dir: std::path::PathBuf,
        added: Vec<String>,
        failed: Vec<String>,
    },
    Failed(String),
    Cancelled,
}

pub struct IveApp {
    shared: Arc<Shared>,
    /// 后台任务结果队列（UI 线程轮询消费）。
    jobs: Arc<std::sync::Mutex<Vec<JobResult>>>,
    /// 已有对话框在后台运行：重复点击直接忽略，不再叠一个。
    job_running: Arc<std::sync::atomic::AtomicBool>,
    page: Page,
    cfg: Config,
    selected: Option<String>,
    model_editor: Option<model_modal::ModelEditor>,
    message: Option<Message>,
    pending: Option<Pending>,
    open_dropdown: Option<&'static str>,
    log_filter: LogFilter,
    models_scroll: ScrollHandle,
    inference_scroll: ScrollHandle,
    params_scroll: ScrollHandle,
    others_scroll: ScrollHandle,
    logs_scroll: ScrollHandle,
    /// Hotkey slot currently waiting for a key press (mirrors the engine state so
    /// the row can show it). `Cell` keeps `hotkey_row(&self)` usable.
    capturing: std::cell::Cell<Option<CaptureSlot>>,
    /// Frames left to keep re-rendering. Used while waiting for a hotkey so the
    /// captured key (written by the engine thread) shows up without a manual click.
    watch_frames: u32,
    /// Clicks before this moment are ignored: the window can surface under a
    /// resting cursor, and gpui would otherwise deliver a stray click on the
    /// first frame.
    armed_at: Instant,
}

impl IveApp {
    fn new(shared: Arc<Shared>, cx: &mut Context<Self>) -> Self {
        let cfg = shared.config();
        let selected = if cfg.current_model.is_empty() {
            None
        } else {
            Some(cfg.current_model.clone())
        };


        // 后台补全旧模型库条目的图结构数据（类别数、输出张量），不阻塞 UI 线程。
        let probe_shared = shared.clone();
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
                let _ = with_store(&probe_shared, |store| store.update_probe(&id, &probe));
            }
        });

        // 面板需要在没有点击时也能看到引擎侧的变化（热键调部位/偏移、状态数字）：
        // gpui 没有跨线程唤醒，所以每 200 ms 自轮询一次，`render` 里从 `Shared` 同步。
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                // 后台的对话框/探测任务在这里收口：一次 update 里取结果并通知重绘。
                if this
                    .update(cx, |app, cx| {
                        app.drain_jobs(cx);
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        Self {
            shared,
            jobs: Arc::new(std::sync::Mutex::new(Vec::new())),
            job_running: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            page: Page::Models,
            cfg,
            selected,
            model_editor: None,
            message: None,
            pending: None,
            open_dropdown: None,
            log_filter: LogFilter::All,
            models_scroll: ScrollHandle::new(),
            inference_scroll: ScrollHandle::new(),
            params_scroll: ScrollHandle::new(),
            others_scroll: ScrollHandle::new(),
            logs_scroll: ScrollHandle::new(),
            capturing: std::cell::Cell::new(None),
            watch_frames: 0,
            armed_at: Instant::now(),
        }
    }

    /// False during the first moments after the window appears.
    fn armed(&self) -> bool {
        self.armed_at.elapsed() >= Duration::from_millis(1200)
    }

    fn note(&mut self, text: impl Into<String>, error: bool, cx: &mut Context<Self>) {
        self.message = Some(Message {
            text: text.into(),
            error,
        });
        cx.notify();
    }

    fn resolution_label(&self, active_size: usize) -> String {
        match (self.cfg.image_size, active_size) {
            (requested, _) if requested > 0 => requested.to_string(),
            (_, 0) => "自动".to_string(),
            (_, size) => format!("自动（{size}）"),
        }
    }

    fn edit_settings(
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
}

mod actions_library;
mod actions_model;
mod actions_tune;
mod cards;
mod chrome;
mod dialogs;
mod dropdown;
mod entry;
mod footer;
mod model_modal;
mod model_modal_view;
mod pages_classes;
mod pages_inference;
mod pages_inference_hero;
mod pages_logs;
mod pages_models;
mod pages_models_hero;
mod pages_others;
mod pages_others_right;
mod pages_params;
mod widgets;

pub use entry::run;
