use super::*;

use super::select::{enabled_values, option_index, SelectOption};

impl IveApp {
    /// Keyboard access for the trigger: Up/Down move the highlight, Enter
    /// commits, Escape closes. No value changes until Enter, so a GPU/model
    /// reload only happens once.
    pub(super) fn dropdown_key(
        &mut self,
        field: &'static str,
        is_modal: bool,
        current: i32,
        options: &[SelectOption],
        event: &gpui::KeyDownEvent,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        if self.open_dropdown != Some(field) {
            if matches!(key, "enter" | "space") {
                self.open_dropdown = Some(field);
                self.dropdown_cursor.set(option_index(current, options));
                cx.notify();
                cx.stop_propagation();
            }
            return;
        }
        match key {
            "escape" => {
                self.open_dropdown = None;
                cx.notify();
                cx.stop_propagation();
            }
            "enter" | "space" => {
                let values = enabled_values(options);
                if let Some(value) = values.get(self.dropdown_cursor.get()).copied() {
                    if is_modal {
                        self.modal_select(field, value, cx);
                    } else {
                        self.select_choice(field, value, cx);
                    }
                }
                self.open_dropdown = None;
                cx.notify();
                cx.stop_propagation();
            }
            "down" | "up" => {
                let count = enabled_values(options).len();
                if count == 0 {
                    return;
                }
                let at = self.dropdown_cursor.get().min(count - 1);
                let next = if key == "down" {
                    (at + 1) % count
                } else {
                    (at + count - 1) % count
                };
                self.dropdown_cursor.set(next);
                cx.notify();
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}
