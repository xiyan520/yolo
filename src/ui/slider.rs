//! NumericSlider component and its drag / keyboard interactions.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{canvas, Bounds, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels};

use super::*;
use super::slider_spec::{setting_block, value_at, SliderDrag, SliderSpec};
impl IveApp {
    pub(super) fn slider_value(&self, field: &'static str, is_modal: bool, fallback: f32) -> f32 {
        match &self.slider_drag {
            Some(drag) if drag.field == field && drag.is_modal == is_modal => drag.value,
            _ => fallback,
        }
    }

    pub(super) fn slider_row(
        &self,
        label: &'static str,
        field: &'static str,
        value: f32,
        spec: SliderSpec,
        is_modal: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let live = spec.clamp_value(self.slider_value(field, is_modal, value));
        let pct = spec.ratio(live);
        let display = spec.format(live);
        let editing = self.editing == Some(field);
        let error = if editing { self.edit_error.clone() } else { None };
        let edit_text = if editing { self.edit_buffer.clone() } else { String::new() };
        let mat = self.glass_material(super::glass::GlassScene::Panel);
        let focus = self.focus_for(field, cx);
        let click_focus = focus.clone();
        let bounds = Rc::new(Cell::new(None::<Bounds<Pixels>>));

        let input = div()
            .id(SharedString::from(format!("num-{is_modal}-{field}")))
            .tab_stop(true)
            .focusable()
            .track_focus(&focus)
            .flex().flex_row().items_center().justify_end().gap_1()
            .min_w(px(96.0)).h(px(30.0)).px_2p5().rounded_full()
            .border_1()
            .border_color(if error.is_some() {
                rgba(0xA4_47_3F_FF)
            } else if editing {
                mat.focus
            } else {
                mat.edge
            })
            .bg(if editing { rgba(0xFF_FF_FF_FF) } else { mat.fill })
            .focus(|s| s.border_2().border_color(mat.focus))
            .hover(|s| s.border_color(rgb(BORDER_STRONG)))
            .text_sm().text_color(if editing { mat.text } else { mat.icon })
            .cursor_pointer()
            .child(
                div().flex_1().min_w(px(0.0)).truncate().text_right()
                    .child(if editing {
                        format!("{edit_text}{}", spec.unit)
                    } else {
                        display.clone()
                    }),
            )
            .when(editing, |row| {
                row.child(div().w(px(2.0)).h(px(15.0)).rounded_full().bg(rgb(FOCUS)))
            })
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                if !this.armed() {
                    return;
                }
                this.editing = Some(field);
                this.edit_error = None;
                this.edit_buffer = spec.raw(live);
                window.focus(&click_focus);
                cx.notify();
            }))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _window, cx| {
                this.numeric_key(field, spec, is_modal, live, event, cx);
            }))
            .on_mouse_down_out(cx.listener(move |this, _: &MouseDownEvent, _window, cx| {
                if this.editing == Some(field) {
                    this.commit_numeric_buffer(field, spec, is_modal, true, cx);
                }
            }));

        let canvas_bounds = bounds.clone();
        let down_bounds = bounds.clone();
        let move_bounds = bounds.clone();

        let track = div()
            .relative().w_full().h(px(44.0))
            .child(
                canvas(move |b, _, _| canvas_bounds.set(Some(b)), |_, _, _, _| {})
                    .absolute().inset_0(),
            )
            .child(
                div().absolute().left_0().right_0().top(px(19.5)).h(px(5.0))
                    .rounded_full().bg(rgba(0x20_29_29_1F)),
            )
            .child(
                div().absolute().left_0().top(px(19.5)).h(px(5.0))
                    .w(gpui::relative(pct))
                    .rounded_full().bg(rgb(ACCENT)),
            )
            .child(
                div().absolute().top(px(13.0)).left(gpui::relative(pct)).ml(px(-9.0))
                    .size(px(18.0)).rounded_full()
                    .bg(rgb(GLINT)).border_2().border_color(rgb(ACCENT))
                    .shadow_sm()
                    .hover(|s| s.border_color(rgb(ACCENT_HOVER))),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                if !this.armed() {
                    return;
                }
                let Some(rect) = down_bounds.get() else {
                    return;
                };
                this.slider_drag = Some(SliderDrag {
                    field,
                    is_modal,
                    value: value_at(event.position, rect, spec),
                });
                cx.notify();
            }))
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _window, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                let Some(rect) = move_bounds.get() else {
                    return;
                };
                if let Some(drag) = this.slider_drag.as_mut() {
                    if drag.field == field && drag.is_modal == is_modal {
                        drag.value = value_at(event.position, rect, spec);
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(move |this, _: &MouseUpEvent, _window, cx| {
                this.slider_finish(field, is_modal, spec, cx);
            }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(move |this, _: &MouseUpEvent, _window, cx| {
                this.slider_finish(field, is_modal, spec, cx);
            }));

        setting_block(label, div().child(input), div().child(track), spec, live, error)
    }

    fn slider_finish(
        &mut self,
        field: &'static str,
        is_modal: bool,
        spec: SliderSpec,
        cx: &mut Context<Self>,
    ) {
        if let Some(drag) = self.slider_drag.take() {
            if drag.field == field && drag.is_modal == is_modal {
                self.set_number(field, drag.value, spec, is_modal, cx);
            }
        }
        cx.notify();
    }

    fn numeric_key(
        &mut self,
        field: &'static str,
        spec: SliderSpec,
        is_modal: bool,
        live: f32,
        event: &gpui::KeyDownEvent,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        if self.editing != Some(field) {
            let next = match key {
                "left" | "down" => Some(live - spec.step),
                "right" | "up" => Some(live + spec.step),
                "home" => Some(spec.min),
                "end" => Some(spec.max),
                "enter" | "space" => {
                    self.editing = Some(field);
                    self.edit_error = None;
                    self.edit_buffer = spec.raw(live);
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                _ => None,
            };
            if let Some(value) = next {
                self.set_number(field, spec.sanitize(value), spec, is_modal, cx);
                cx.stop_propagation();
            }
            return;
        }
        match key {
            "escape" => {
                self.cancel_edit();
                cx.notify();
                cx.stop_propagation();
            }
            "enter" => {
                self.commit_numeric_buffer(field, spec, is_modal, false, cx);
                cx.stop_propagation();
            }
            "backspace" => {
                self.edit_buffer.pop();
                self.edit_error = None;
                cx.notify();
                cx.stop_propagation();
            }
            _ => {
                if let Some(text) = event.keystroke.key_char.as_deref() {
                    if !text.is_empty()
                        && text.chars().all(|c| c.is_ascii_digit() || c == '-' || c == '.')
                        && self.edit_buffer.chars().count() < 12
                    {
                        self.edit_buffer.push_str(text);
                        self.edit_error = None;
                        cx.notify();
                        cx.stop_propagation();
                    }
                }
            }
        }
    }

    fn commit_numeric_buffer(
        &mut self,
        field: &'static str,
        spec: SliderSpec,
        is_modal: bool,
        blur: bool,
        cx: &mut Context<Self>,
    ) {
        let text = std::mem::take(&mut self.edit_buffer);
        match text.trim().parse::<f32>() {
            Ok(value) => {
                self.editing = None;
                self.edit_error = None;
                self.set_number(field, spec.sanitize(value), spec, is_modal, cx);
            }
            Err(_) if blur => {
                self.editing = None;
                self.edit_error = None;
                self.note("数值无效，已恢复原值", true, cx);
            }
            Err(_) => {
                self.edit_buffer = text;
                self.edit_error = Some("请输入有效数字".to_string());
                cx.notify();
            }
        }
    }
}
