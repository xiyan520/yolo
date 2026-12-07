//! Inline text field: click to edit, paste/type into buffer, click-away or
//! Enter commits, Esc cancels.

use gpui::{KeyDownEvent, MouseButton, MouseDownEvent};

use super::*;

impl IveApp {
    pub(super) fn text_field(
        &self,
        label: &'static str,
        field: &'static str,
        value: &str,
        placeholder: &'static str,
        cx: &mut Context<Self>,
    ) -> Div {
        let editing = self.editing == Some(field);
        let error = if editing { self.edit_error.clone() } else { None };
        let seed = value.to_string();
        let key_seed = seed.clone();
        let blur_seed = seed.clone();
        let focus = self.focus_for(field, cx);
        let click_focus = focus.clone();
        let shown = if editing {
            self.edit_buffer.clone()
        } else if value.is_empty() {
            placeholder.to_string()
        } else {
            value.to_string()
        };
        let empty = value.is_empty();

        let input = div()
            .id(SharedString::from(format!("text-{field}"))).relative()
            .tab_stop(true)
            .focusable()
            .track_focus(&focus)
            .flex().flex_row().items_center().gap_1()
            .min_w(px(150.0)).max_w(px(240.0)).h(px(32.0)).px_3().rounded_full()
            .border_1()
            .border_color(rgb(if error.is_some() {
                DANGER
            } else if editing {
                FOCUS
            } else {
                BORDER_STRONG
            }))
            .bg(rgb(if editing { GLINT } else { TILE_BG }))
            .text_sm()
            .text_color(rgb(if editing {
                TEXT
            } else if empty {
                DIM
            } else {
                TEXT
            }))
            .cursor_pointer()
            .focus(|s| s.border_2().border_color(rgb(FOCUS)))
            .hover(|s| s.border_color(rgb(ACCENT)).bg(rgb(SOLID)))
            .child(self.input_focus_feedback(format!("text-focus-{field}").into(), focus.clone(), rgb(FOCUS)))
            .child(div().min_w(px(0.0)).truncate().child(shown))
            .when(editing, |row| {
                row.child(div().w(px(2.0)).h(px(15.0)).flex_shrink_0().rounded_full().bg(rgb(FOCUS)))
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
                this.edit_buffer = seed.clone();
                cx.notify();
            }))
            .on_mouse_down_out(cx.listener(move |this, _: &MouseDownEvent, _window, cx| {
                if this.editing == Some(field) {
                    let value = std::mem::take(&mut this.edit_buffer);
                    // Blur always closes the editor; validation feedback is
                    // surfaced by set_text's footer note, not by keeping focus.
                    if value != blur_seed {
                        this.set_text(field, &value, cx);
                    }
                    this.editing = None;
                    this.edit_error = None;
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(
                move |this, event: &KeyDownEvent, _window, cx| {
                    if this.editing != Some(field)
                        && matches!(event.keystroke.key.as_str(), "enter" | "space")
                    {
                        this.editing = Some(field);
                        this.edit_error = None;
                        this.edit_buffer = key_seed.clone();
                        cx.notify();
                        cx.stop_propagation();
                        return;
                    }
                    this.text_key(field, event, cx);
                },
            ));

        let right = match &error {
            Some(err) => div()
                .flex().flex_col().items_end().gap_0p5()
                .child(input)
                .child(div().text_xs().text_color(rgb(DANGER)).child(err.clone())),
            None if editing => div()
                .flex().flex_row().items_center().gap_2()
                .child(input)
                .child(div().text_xs().text_color(rgb(ACCENT)).child("回车保存")),
            None => div().flex().flex_row().items_center().child(input),
        };
        self.setting_row(label, right)
    }

    fn text_key(&mut self, field: &'static str, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.editing != Some(field) {
            return;
        }
        match event.keystroke.key.as_str() {
            "escape" => {
                self.cancel_edit();
                cx.notify();
                cx.stop_propagation();
            }
            "enter" => {
                let value = std::mem::take(&mut self.edit_buffer);
                if self.set_text(field, &value, cx) {
                    self.editing = None;
                } else {
                    // Keep the invalid text so the user can correct it.
                    self.edit_buffer = value;
                }
                cx.notify();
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
                        .filter(|c| !c.is_control())
                        .take(120usize.saturating_sub(self.edit_buffer.chars().count()))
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
                        let clean: String = text.chars().filter(|c| !c.is_control()).collect();
                        if !clean.is_empty() {
                            for ch in clean.chars() {
                                if self.edit_buffer.chars().count() >= 120 {
                                    break;
                                }
                                self.edit_buffer.push(ch);
                            }
                            self.edit_error = None;
                            cx.notify();
                            cx.stop_propagation();
                        }
                    }
                }
            }
        }
    }
}
