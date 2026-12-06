//! Minimal inline text field: click to edit, type into a buffer, Enter saves,
//! Esc cancels. GPUI 0.2 has no built-in TextInput and the example's IME
//! handler is ~400 lines; these settings only need short ASCII values.

use gpui::KeyDownEvent;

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
            .id(SharedString::from(format!("text-{field}")))
            .tab_stop(true)
            .track_focus(&focus)
            .flex().flex_row().items_center().gap_1()
            .h(px(32.0)).px_3().rounded_full()
            .border_1()
            .border_color(rgba(if error.is_some() {
                0xA4_47_3F_FF
            } else if editing {
                0x55_7B_79_FF
            } else {
                0xDD_DC_D4_FF
            }))
            .bg(rgba(if editing { 0xFF_FF_FF_FF } else { 0xFF_FF_FF_B0 }))
            .text_base().text_color(rgb(if editing {
                TEXT
            } else if empty {
                DIM
            } else {
                TEXT
            }))
            .cursor_pointer()
            .focus(|s| s.border_2().border_color(rgb(FOCUS)))
            .hover(|s| s.border_color(rgb(BORDER_STRONG)))
            .child(div().max_w(px(280.0)).truncate().child(shown))
            .when(editing, |row| {
                row.child(
                    div().w(px(2.0)).h(px(16.0)).rounded_full().bg(rgb(FOCUS)),
                )
            })
            .on_mouse_up(gpui::MouseButton::Left, cx.listener(move |this, _: &gpui::MouseUpEvent, window, cx| {
                if !this.armed() {
                    return;
                }
                this.editing = Some(field);
                this.edit_error = None;
                this.edit_buffer = seed.clone();
                window.focus(&click_focus);
                cx.notify();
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

        let hint = match &error {
            Some(err) => div().text_xs().text_color(rgb(DANGER)).child(err.clone()),
            None if editing => div().text_xs().text_color(rgb(DIM)).child("回车保存 · Esc 取消"),
            None => div().text_xs().text_color(rgb(DIM)).child("点击编辑"),
        };
        self.setting_row(
            label,
            div().flex().flex_row().items_center().gap_2().child(input).child(hint),
        )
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
                self.edit_buffer.pop();
                self.edit_error = None;
                cx.notify();
                cx.stop_propagation();
            }
            _ => {
                if let Some(text) = event.keystroke.key_char.as_deref() {
                    if !text.is_empty() {
                        if self.edit_buffer.chars().count() < 120 {
                            self.edit_buffer.push_str(text);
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
