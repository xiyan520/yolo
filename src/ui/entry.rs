use super::*;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

gpui::actions!(ive, [FocusNext, FocusPrevious]);

impl IveApp {
    /// Clone the config only when the engine or UI actually changed it.
    pub(super) fn sync_config(&mut self) {
        let gen = self.shared.config_gen.load(Ordering::SeqCst);
        if gen != self.cfg_gen {
            self.cfg = self.shared.config();
            self.cfg_gen = gen;
            self.ui_cfg_clones += 1;
        }
    }

    /// True when something the UI displays changed since the last poll.
    pub(super) fn poll_revision_changed(&mut self) -> bool {
        let config = self.shared.config_gen.load(Ordering::SeqCst);
        let status = self.shared.status_gen.load(Ordering::SeqCst);
        let logs = crate::log::revision();
        let infer = self.shared.inferring();
        let reload = self.shared.reloading();
        let changed = config != self.seen_config_gen
            || status != self.seen_status_gen
            || logs != self.seen_log_gen
            || infer != self.seen_infer
            || reload != self.seen_reload;
        self.seen_config_gen = config;
        self.seen_status_gen = status;
        self.seen_log_gen = logs;
        self.seen_infer = infer;
        self.seen_reload = reload;
        changed
    }

    /// Opt-in idle measurement: `IVE_UI_IDLE_TRACE=1` logs render/notify/clone counts per 5 s.
    pub(super) fn trace_ui(&mut self) {
        if !self.ui_trace {
            return;
        }
        let elapsed = self.ui_window.elapsed();
        if elapsed < Duration::from_secs(5) {
            return;
        }
        crate::logln!(
            "[ui] render {} · notify {} · cfg clone {} / {:.1}s",
            self.ui_renders,
            self.ui_notifies,
            self.ui_cfg_clones,
            elapsed.as_secs_f64()
        );
        self.ui_renders = 0;
        self.ui_notifies = 0;
        self.ui_cfg_clones = 0;
        self.ui_window = Instant::now();
    }
}

impl Render for IveApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 引擎侧热键（部位上/下、偏移左/右、速度、压枪、叠加层）会把结果写回 `Shared`，
        // 面板以它为准：只在 config_gen 变化时同步，避免每帧克隆整份配置。
        self.sync_config();
        if self.ui_trace {
            self.ui_renders += 1;
        }
        self.motion.borrow_mut().begin(window);
        self.sync_glass(window, cx);
        let modal_open = self.model_editor.is_some();
        let modal_phase = self.motion.borrow_mut().presence("model-dialog".into(), modal_open, &super::motion_spring::SOFT);
        if !modal_open {
            if let Some(focus) = self.motion.borrow_mut().modal_return.take() {
                window.focus(&focus);
            }
        }

        // Move keyboard focus into the modal once, after it has been opened.
        if self.focus_modal && self.model_editor.is_some() {
            self.focus_modal = false;
            let handle = self.modal_focus.clone();
            window.focus(&handle);
        }

        // Self-polling: the engine thread owns the hotkey capture and the runtime
        // status, and gpui has no cross-thread notify. Re-render for a bounded
        // number of frames instead of running a background timer.
        if let Some((slot, vk)) = self.shared.take_capture_result() {
            self.capturing.set(None);
            self.watch_frames = 0;
            self.sync_config();
            self.note(
                format!("{} = {}", slot.label(), crate::input::vk_name(vk)),
                false,
                cx,
            );
        }

        if self.watch_frames > 0 {
            self.watch_frames -= 1;
            self.sync_config();
            if self.watch_frames == 0 {
                self.capturing.set(None);
            }
            cx.on_next_frame(window, |_this, _window, cx| cx.notify());
        }

        let width = window.viewport_size().width;
        let compact = width < px(830.0);
        let stacked = width < px(1090.0);
        let body = match self.page {
            Page::Home => self.home_page(stacked, cx),
            Page::Models => self.models_page(stacked, cx),
            Page::Capture => self.capture_page(stacked, cx),
            Page::Aim => self.aim_page(stacked, cx),
            Page::Combat => self.combat_page(stacked, cx),
            Page::Input => self.input_page(stacked, cx),
            Page::Overlay => self.overlay_page(stacked, cx),
            Page::Logs => self.logs_page(cx),
        };
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(self.canvas_color()))
            .text_color(rgb(TEXT))
            .on_action(|_: &FocusNext, window, _| window.focus_next())
            .on_action(|_: &FocusPrevious, window, _| window.focus_prev())
            .on_key_down(cx.listener(
                |this, event: &gpui::KeyDownEvent, _window, cx| {
                    let key = event.keystroke.key.as_str();
                    if key == "escape" {
                        this.escape(cx);
                        return;
                    }
                    if this.editing.is_none() && this.model_editor.is_none() && event.keystroke.modifiers.control {
                        let next_page = match key {
                            "tab" => {
                                let step = if event.keystroke.modifiers.shift { -1isize } else { 1isize };
                                let count = Page::ALL.len() as isize;
                                let next = (this.page.index() as isize + step).rem_euclid(count) as usize;
                                Some(Page::ALL[next])
                            }
                            "1" => Some(Page::ALL[0]),
                            "2" => Some(Page::ALL[1]),
                            "3" => Some(Page::ALL[2]),
                            "4" => Some(Page::ALL[3]),
                            "5" => Some(Page::ALL[4]),
                            "6" => Some(Page::ALL[5]),
                            "7" => Some(Page::ALL[6]),
                            "8" => Some(Page::ALL[7]),
                            _ => None,
                        };
                        if let Some(target) = next_page {
                            this.switch_to_page(target, cx);
                            cx.stop_propagation();
                        }
                    }
                },
            ))
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, window, cx| {
                this.sync_slider_drag(event, cx);
                if this.motion.borrow_mut().pointer(super::motion::mouse_supports_hover() && event.pressed_button.is_none(), event.position) {
                    window.on_next_frame(|window, _| window.refresh());
                }
            }))
            .child(self.scene_band())
            .child(self.nav_bar(compact, cx))
            .child(self.page_header(compact, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.0))
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .child(self.page_transition(body))
                    .child(self.page_reveal_veil()),
            )
            .child(self.footer(cx))
            .when(modal_open, |root| root.child(self.render_model_modal(modal_phase, cx)))
            .when(!modal_open && modal_phase > 0.001, |root| root.child(self.modal_exit_surface(modal_phase)))
            .child(self.motion_probe())
            .when(self.open_dropdown.is_some(), |root| {
                root.child(
                    div()
                        .id("dropdown-backdrop")
                        .occlude()
                        .absolute()
                        .inset_0()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|this, _: &gpui::MouseDownEvent, _window, cx| {
                                this.open_dropdown = None;
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        ),
                )
            })
    }
}

/// Boots GPUI. Blocks until the window closes.
pub fn run(shared: Arc<Shared>) -> anyhow::Result<()> {
    Application::new().run(move |cx: &mut App| {
        cx.bind_keys([
            gpui::KeyBinding::new("tab", FocusNext, None),
            gpui::KeyBinding::new("shift-tab", FocusPrevious, None),
        ]);
        // Top-left, not centred: the capture square is the middle of the screen, and
        // a centred window would be what the model looks at.
        let bounds = Bounds::new(gpui::point(px(40.0), px(40.0)), size(px(1220.0), px(780.0)));
        let title = crate::disguise::app_title(shared.config().disguise);
        let shared = shared.clone();
        let result = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(640.0), px(480.0))),
                // Client-drawn title bar: hide the native caption and keep
                // system resize/snap behaviour via GPUI's NCCALCSIZE handling.
                titlebar: None,
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title(title);
                cx.new(|cx| IveApp::new(shared.clone(), cx))
            },
        );
        if let Err(err) = result {
            crate::logwarn!("[ui] 打开窗口失败: {err}");
        }
        cx.activate(true);
    });
    Ok(())
}
