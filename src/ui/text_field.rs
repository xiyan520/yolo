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
        let seed = value.to_string();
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
            .track_focus(self.focus_for(field))
            .flex().flex_row().items_center().gap_1()
            .h(px(32.0)).px_3().rounded_full()
            .border_1()
            .border_color(rgba(if editing {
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
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                if !this.armed() {
                    return;
                }
                this.editing = Some(field);
                this.edit_buffer = seed.clone();
                let handle = this.focus_for(field).clone();
                window.focus(&handle);
                cx.notify();
            }))
            .on_key_down(cx.listener(
                move |this, event: &KeyDownEvent, _window, cx| {
                    this.text_key(field, event, cx);
                },
            ));

        let hint = if editing {
            div().text_xs().text_color(rgb(DIM)).child("回车保存 · Esc 取消")
        } else {
            div().text_xs().text_color(rgb(DIM)).child("点击编辑")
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
                self.editing = None;
                self.edit_buffer.clear();
                cx.notify();
                cx.stop_propagation();
            }
            "enter" => {
                let value = std::mem::take(&mut self.edit_buffer);
                self.editing = None;
                self.set_text(field, &value, cx);
                cx.stop_propagation();
            }
            "backspace" => {
                self.edit_buffer.pop();
                cx.notify();
                cx.stop_propagation();
            }
            _ => {
                if let Some(text) = event.keystroke.key_char.as_deref() {
                    if !text.is_empty() {
                        if self.edit_buffer.chars().count() < 120 {
                            self.edit_buffer.push_str(text);
                        }
                        cx.notify();
                        cx.stop_propagation();
                    }
                }
            }
        }
    }
}
