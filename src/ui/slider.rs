//! NumericSlider component and its drag / keyboard interactions.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{canvas, Bounds, MouseButton, MouseDownEvent, MouseUpEvent, Pixels};

use super::*;
use super::slider_spec::{finish_drag, setting_block, SliderDrag, SliderSpec};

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
        let drag = self.slider_drag.as_ref().filter(|drag| drag.field == field && drag.is_modal == is_modal);
        let overshoot = self.thumb_offset(format!("thumb-{is_modal}-{field}").into(), drag.map_or(0.0, |drag| drag.overshoot), drag.is_some());
        let extra_width = overshoot.abs() * 0.27;
        let editing = self.editing == Some(field);
        let error = if editing { self.edit_error.clone() } else { None };
        let edit_text = if editing { self.edit_buffer.clone() } else { String::new() };
        let scene = if is_modal { super::glass::GlassScene::Dialog } else { super::glass::GlassScene::Panel };
        let id = SharedString::from(format!("num-{is_modal}-{field}"));
        let mat = self.glass_material(scene, id.clone());
        let focus = self.focus_for(field, cx);
        let click_focus = focus.clone();
        let seed_raw = spec.raw(live);
        let blur_raw = seed_raw.clone();
        let bounds = Rc::new(Cell::new(None::<Bounds<Pixels>>));

        let input = div()
            .id(id.clone()).relative()
            .tab_stop(true)
            .focusable()
            .track_focus(&focus)
            .flex().flex_row().items_center().justify_end().gap_0p5()
            .min_w(px(98.0)).h(px(32.0)).px_3().rounded_full()
            .border_1()
            .border_color(if error.is_some() {
                rgb(DANGER)
            } else if editing {
                rgb(FOCUS)
            } else {
                rgb(BORDER_STRONG)
            })
            .bg(rgb(if editing { GLINT } else { TILE_BG }))
            .focus(|s| s.border_2().border_color(rgb(FOCUS)))
            .hover(|s| s.border_color(rgb(ACCENT)).bg(rgb(SOLID)))
            .text_sm().text_color(mat.text)
            .cursor_pointer()
            .child(self.input_focus_feedback(format!("num-focus-{is_modal}-{field}").into(), focus.clone(), rgb(FOCUS)))
            .when(!editing, |row| {
                row.child(div().flex_1().min_w(px(0.0)).truncate().text_right().child(display.clone()))
            })
            .when(editing, |row| {
                row.child(div().min_w(px(0.0)).truncate().text_right().child(edit_text))
                    .child(div().w(px(2.0)).h(px(15.0)).flex_shrink_0().rounded_full().bg(rgb(FOCUS)))
                    .when(!spec.unit.is_empty(), |r| {
                        r.child(div().text_xs().text_color(rgb(DIM)).child(spec.unit))
                    })
            })
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                if !this.armed() {
                    return;
                }
                window.focus(&click_focus);
                if this.editing == Some(field) {
                    return;
                }
                this.editing = Some(field);
                this.edit_error = None;
                this.edit_buffer = seed_raw.clone();
                cx.notify();
            }))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _window, cx| {
                this.numeric_key(field, spec, is_modal, live, event, cx);
            }))
            .on_mouse_down_out(cx.listener(move |this, _: &MouseDownEvent, _window, cx| {
                if this.editing == Some(field) {
                    if this.edit_buffer == blur_raw {
                        this.cancel_edit();
                        cx.notify();
                    } else {
                        this.commit_numeric_buffer(field, spec, is_modal, true, cx);
                    }
                }
            }));

        let canvas_bounds = bounds.clone();
        let down_bounds = bounds.clone();

        let dragging = drag.is_some();
        let track = div()
            .relative().w_full().h(px(40.0)).cursor_pointer()
            .child(
                canvas(move |b, _, _| canvas_bounds.set(Some(b)), |_, _, _, _| {})
                    .absolute().inset_0(),
            )
            .child(
                div().absolute().left_0().right_0().top(px(17.5)).h(px(5.0))
                    .rounded_full().bg(rgba(0x16_23_26_1A)),
            )
            .child(
                div().absolute().left_0().top(px(17.5)).h(px(5.0))
                    .w(gpui::relative(pct))
                    .rounded_full().bg(rgb(if dragging { ACCENT_HOVER } else { ACCENT })),
            )
            .when(dragging, |t| {
                t.child(
                    div().absolute().top(px(7.0)).left(gpui::relative(pct)).ml(px(-13.0 + overshoot - extra_width * 0.5))
                        .w(px(26.0 + extra_width)).h(px(26.0)).rounded_full()
                        .bg(rgba(0x3C_73_70_28)),
                )
            })
            .child(
                div().absolute().top(px(11.0)).left(gpui::relative(pct)).ml(px(-9.0 + overshoot - extra_width * 0.5))
                    .w(px(18.0 + extra_width)).h(px(18.0)).rounded_full()
                    .bg(rgb(GLINT)).border_2().border_color(rgb(if dragging { ACCENT_HOVER } else { ACCENT }))
                    .shadow_sm()
                    .hover(|s| s.border_color(rgb(ACCENT_HOVER))),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                cx.stop_propagation();
                if !this.armed() {
                    return;
                }
                let Some(rect) = down_bounds.get() else {
                    return;
                };
                this.slider_drag = Some(SliderDrag::start(field, is_modal, rect, spec, event.position));
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| this.sync_slider_drag(event, cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(move |this, _: &MouseUpEvent, _window, cx| {
                this.slider_finish(field, is_modal, spec, cx);
            }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(move |this, _: &MouseUpEvent, _window, cx| {
                this.slider_finish(field, is_modal, spec, cx);
            }));

        setting_block(label, div().child(input), div().child(track), spec, live, error)
    }

    pub(super) fn sync_slider_drag(&mut self, event: &gpui::MouseMoveEvent, cx: &mut Context<Self>) {
        if event.pressed_button == Some(MouseButton::Left) {
            if let Some(drag) = self.slider_drag.as_mut() {
                if drag.update(event.position) { cx.notify(); }
            }
        }
    }

    fn slider_finish(
        &mut self,
        field: &'static str,
        is_modal: bool,
        spec: SliderSpec,
        cx: &mut Context<Self>,
    ) {
        if let Some(value) = finish_drag(&mut self.slider_drag, field, is_modal) {
            self.set_number(field, value, spec, is_modal, cx);
            cx.notify();
        }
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
                if event.keystroke.modifiers.control {
                    self.edit_buffer.clear();
                } else {
                    self.edit_buffer.pop();
                }
                self.edit_error = None;
                cx.notify();
                cx.stop_propagation();
            }
            "v" if event.keystroke.modifiers.control => {
                if let Some(clip) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let clean: String = clip
                        .chars()
                        .filter(|c| c.is_ascii_digit() || *c == '-' || *c == '.')
                        .take(12usize.saturating_sub(self.edit_buffer.chars().count()))
                        .collect();
                    self.edit_buffer.push_str(&clean);
                    self.edit_error = None;
                    cx.notify();
                }
                cx.stop_propagation();
            }
            _ => {
                if !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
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
