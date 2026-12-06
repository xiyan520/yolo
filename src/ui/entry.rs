use gpui::AnimationExt;

use super::*;

gpui::actions!(ive, [FocusNext, FocusPrevious]);

/// Deep-sea scene band behind the floating nav; contour rings stand in for the
/// reference's refraction layer (GPUI has no SVG displacement filter).
fn scene_band() -> Div {
    let ring = |size: f32, top: f32, right: f32| {
        div()
            .absolute().top(px(top)).right(px(right)).size(px(size))
            .rounded_full().border_1().border_color(rgba(0xFF_FF_FF_12))
    };
    div()
        .absolute().top_0().left_0().right_0().h(px(120.0))
        .overflow_hidden()
        .bg(scene_backdrop())
        .child(ring(420.0, -190.0, 90.0))
        .child(ring(300.0, -130.0, 150.0))
        .child(ring(180.0, -70.0, 210.0))
}

impl Render for IveApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 引擎侧热键（部位上/下、偏移左/右、速度、压枪、叠加层）会把结果写回 `Shared`，
        // 面板以它为准：每帧同步一次，避免用上一帧的旧值把实机刚调出来的设置盖回去。
        self.cfg = self.shared.config();
        self.sync_glass(window, cx);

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
            self.cfg = self.shared.config();
            self.note(
                format!("{} = {}", slot.label(), crate::input::vk_name(vk)),
                false,
                cx,
            );
        }

        if self.watch_frames > 0 {
            self.watch_frames -= 1;
            self.cfg = self.shared.config();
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
            Page::Hotkeys => self.params_page(stacked, cx),
            Page::Logs => self.logs_page(cx),
        };
        let body = if super::motion::on() {
            div()
                .size_full()
                .child(body)
                .with_animation(
                    gpui::ElementId::NamedInteger("page".into(), self.page.index() as u64),
                    super::motion::enter(super::motion::TRANSITION_MS),
                    |body, delta| body.opacity(delta),
                )
                .into_any_element()
        } else {
            body
        };

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(CANVAS))
            .text_color(rgb(TEXT))
            .on_action(|_: &FocusNext, window, _| window.focus_next())
            .on_action(|_: &FocusPrevious, window, _| window.focus_prev())
            .on_key_down(cx.listener(
                |this, event: &gpui::KeyDownEvent, _window, cx| {
                    if event.keystroke.key == "escape" {
                        this.escape(cx);
                    }
                },
            ))
            .child(scene_band())
            .child(self.nav_bar(compact, cx))
            .child(self.page_header(compact, cx))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .child(body),
            )
            .child(self.footer(cx))
            .when(self.model_editor.is_some(), |root| {
                root.child(self.render_model_modal(cx))
            })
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
