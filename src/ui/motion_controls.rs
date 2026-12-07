//! Paint-only feedback for controls. Event targets and layout stay in GPUI.
use std::time::{Duration, Instant};

use gpui::{canvas, point, ContentMask, Corners, FocusHandle, MouseButton, Pixels, Rgba};

use super::motion_spring::{RESPONSIVE, SNAPPY};
use super::*;

impl IveApp {
    pub(super) fn tactile(
        &self,
        button: gpui::Stateful<Div>,
        id: SharedString,
        highlight: Rgba,
        magnetic: bool,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> gpui::Stateful<Div> {
        if self
            .model_editor
            .as_ref()
            .is_some_and(|editor| editor.saving)
            && matches!(id.as_ref(), "modal-save" | "modal-cancel")
        {
            return button.on_click(handler);
        }
        let state = self.motion.clone();
        let painted = id.clone();
        let down = id.clone();
        let up = id.clone();
        let outside = id.clone();
        let layer = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                if !visible(bounds, window) {
                    return;
                }
                let mut state = state.borrow_mut();
                if magnetic {
                    state.primary_bounds = Some(bounds);
                }
                let inside = bounds.contains(&window.mouse_position());
                let hovered = state.enabled && state.mouse_hover && inside;
                let pressed = state.pressed(&painted);
                let p = state
                    .advance(
                        painted.clone(),
                        0,
                        0.0,
                        if pressed { 1.0 } else { 0.0 },
                        &SNAPPY,
                    )
                    .0
                    .clamp(0.0, 1.0);
                let follows = magnetic && hovered && !pressed;
                let center = bounds.center();
                let delta = window.mouse_position() - center;
                let tx = if follows {
                    (f32::from(delta.x) * 0.11).clamp(-4.0, 4.0)
                } else {
                    0.0
                };
                let ty = if follows {
                    (f32::from(delta.y) * 0.13).clamp(-2.0, 2.0)
                } else {
                    0.0
                };
                let x = state.advance(painted.clone(), 1, 0.0, tx, &RESPONSIVE).0;
                let y = state.advance(painted.clone(), 2, 0.0, ty, &RESPONSIVE).0;
                let glow = state
                    .advance(
                        painted.clone(),
                        3,
                        0.0,
                        if hovered && !pressed { 1.0 } else { 0.0 },
                        &SNAPPY,
                    )
                    .0
                    .clamp(0.0, 1.0);
                if p <= 0.001 && glow <= 0.001 {
                    return;
                }

                let scale = 1.0 - p * motion::PRESS_COMPRESSION;
                let face = Bounds::new(
                    center
                        + point(
                            px(x) - bounds.size.width * scale / 2.0,
                            px(y) - bounds.size.height * scale / 2.0,
                        ),
                    size(bounds.size.width * scale, bounds.size.height * scale),
                );
                let color = Rgba {
                    a: highlight.a * (p.max(glow * 0.45)),
                    ..highlight
                };
                let clip = bounds.inset(px(1.0));
                let radius = if face.size.height > px(44.0) {
                    (face.size.height / 2.0).min(px(16.0))
                } else {
                    face.size.height / 2.0
                };
                window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
                    window.paint_quad(
                        gpui::fill(face, color).corner_radii(Corners::all(radius)),
                    );
                });
            },
        )
        .absolute()
        .inset_0();

        let state = self.motion.clone();
        let down_state = state.clone();
        let up_state = state.clone();
        let outside_state = state.clone();
        button
            .relative()
            .child(layer)
            .on_mouse_down(MouseButton::Left, move |_, window, _| {
                down_state.borrow_mut().press(down.clone(), None);
                window.on_next_frame(|window, _| window.refresh());
            })
            .on_mouse_up(MouseButton::Left, move |_, window, _| {
                up_state.borrow_mut().release(&up);
                window.on_next_frame(|window, _| window.refresh());
            })
            .on_mouse_up_out(MouseButton::Left, move |_, window, _| {
                outside_state.borrow_mut().release(&outside);
                window.on_next_frame(|window, _| window.refresh());
            })
            .on_click(move |event, window, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    state.borrow_mut().press(
                        id.clone(),
                        Some(Instant::now() + Duration::from_millis(motion::MICRO_MS)),
                    );
                    window.on_next_frame(|window, _| window.refresh());
                }
                handler(event, window, cx);
            })
    }

    pub(super) fn switch_thumb(&self, field: &'static str, value: bool) -> impl IntoElement {
        let state = self.motion.clone();
        let id: SharedString = format!("switch-thumb-{field}").into();
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                if !visible(bounds, window) {
                    return;
                }
                let mut state = state.borrow_mut();
                let target = if value { 1.0 } else { 0.0 };
                let (phase, speed) = state.advance(id.clone(), 0, target, target, &SNAPPY);
                let phase = phase.clamp(0.0, 1.0);
                let stretch = if state.enabled {
                    speed.abs().min(10.0) * 0.12
                } else {
                    0.0
                };
                let inset = px(3.0);
                let travel = bounds.size.width - px(18.0) - inset * 2.0;
                let width = px(18.0 + stretch);
                let left = bounds.origin.x + inset;
                let right = (bounds.right() - inset - width).max(left);
                let x = (left + travel * phase - px(stretch * 0.5)).clamp(left, right);
                let thumb =
                    Bounds::new(point(x, bounds.center().y - px(9.0)), size(width, px(18.0)));
                let track = blend(rgb(PANEL_ALT), rgb(ACCENT_SOFT), phase);
                window.paint_quad(
                    gpui::fill(bounds, track).corner_radii(Corners::all(bounds.size.height / 2.0)),
                );
                let tint: Rgba = blend(rgb(BORDER_STRONG), rgb(ACCENT), phase);
                window.paint_quad(gpui::fill(thumb, tint).corner_radii(Corners::all(px(9.0))));
            },
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn input_focus_feedback(
        &self,
        id: SharedString,
        focus: FocusHandle,
        tint: Rgba,
    ) -> impl IntoElement {
        let state = self.motion.clone();
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                if !visible(bounds, window) {
                    return;
                }
                let focused = focus.is_focused(window);
                let phase = state
                    .borrow_mut()
                    .advance(id.clone(), 0, 0.0, if focused { 1.0 } else { 0.0 }, &SNAPPY)
                    .0
                    .clamp(0.0, 1.0);
                if phase > 0.0 {
                    // Secondary inner line; the immediate accessible focus border
                    // remains on the input itself.
                    let length = bounds.size.width * (0.3 + 0.15 * phase);
                    let line = Bounds::new(
                        point(bounds.center().x - length / 2.0, bounds.bottom() - px(3.0)),
                        size(length, px(1.0)),
                    );
                    window.paint_quad(gpui::fill(
                        line,
                        Rgba {
                            a: tint.a * phase * 0.4,
                            ..tint
                        },
                    ));
                }
            },
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn thumb_offset(&self, id: SharedString, desired: f32, dragging: bool) -> f32 {
        let mut state = self.motion.borrow_mut();
        if dragging && state.enabled {
            // Direct manipulation, including the bounded edge resistance.
            state.snap(id, 0, desired);
            desired
        } else {
            state.advance(id, 0, 0.0, 0.0, &RESPONSIVE).0
        }
    }

    pub(super) fn loading_dot(&self) -> impl IntoElement {
        let state = self.motion.clone();
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let mut state = state.borrow_mut();
                let alpha = if state.enabled && visible(bounds, window) {
                    let t = state.animation_phase(motion::LOADING_MS);
                    state.request();
                    0.72 + 0.23 * (t * std::f32::consts::TAU).cos()
                } else {
                    1.0
                };
                window.paint_quad(
                    gpui::fill(
                        bounds,
                        Rgba {
                            a: alpha,
                            ..rgb(ACCENT)
                        },
                    )
                    .corner_radii(Corners::all(px(3.0))),
                );
            },
        )
        .size(px(6.0))
    }

    pub(super) fn motion_probe(&self) -> impl IntoElement {
        let state = self.motion.clone();
        gpui::deferred(
            canvas(
                |_, _, _| (),
                move |_, (), window, _| state.borrow_mut().finish_paint(window),
            )
            .absolute()
            .inset_0(),
        )
        .with_priority(100)
    }
}

pub(super) fn visible(bounds: Bounds<Pixels>, window: &Window) -> bool {
    let visible = bounds.intersect(&window.content_mask().bounds);
    visible.size.width > px(0.0) && visible.size.height > px(0.0)
}

pub(super) fn blend(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let mix = |a, b| a + (b - a) * t;
    Rgba {
        r: mix(a.r, b.r),
        g: mix(a.g, b.g),
        b: mix(a.b, b.b),
        a: mix(a.a, b.a),
    }
}
