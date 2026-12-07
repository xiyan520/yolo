//! Inline text settings: window title, KMBox network fields, overlay colours.

use super::*;

/// `#RRGGBB` or `RRGGBB` (the original also accepts 8 hex digits).
fn valid_color(text: &str) -> bool {
    let body = text.trim().trim_start_matches('#');
    matches!(body.len(), 6 | 8) && body.chars().all(|c| c.is_ascii_hexdigit())
}

/// Integer within `min..=max`, used by the manually typed backend fields.
fn int_in(value: &str, min: i32, max: i32) -> Option<i32> {
    value.parse::<i32>().ok().filter(|v| (min..=max).contains(v))
}

impl IveApp {
    /// Returns `false` on invalid input: the caller keeps the editor open so
    /// the user can correct the value; nothing is persisted.
    pub(super) fn set_text(
        &mut self,
        field: &'static str,
        raw: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let value = raw.trim().to_string();
        let mut parsed_ip: Option<String> = None;
        let invalid = match field {
            "kmnet_ip" => match value.parse::<std::net::Ipv4Addr>() {
                Ok(ip) => {
                    parsed_ip = Some(ip.to_string());
                    None
                }
                Err(_) => Some(format!("KMBox 地址无效：{value}（需要 IPv4）")),
            },
            "kmnet_uuid" if value.is_empty() => {
                Some("KMBox 授权码不能为空".to_string())
            }
            "kmnet_port" if int_in(&value, 1, 65535).is_none() => {
                Some("KMBox 端口需要 1–65535 的整数".to_string())
            }
            "kmnet_ms" if int_in(&value, 1, 50).is_none() => {
                Some("发送延时需要 1–50 的整数（ms）".to_string())
            }
            "makcu_com" if int_in(&value, 1, 256).is_none() => {
                Some("MAKCU 串口需要 1–256 的整数".to_string())
            }
            "overlay_target_color" | "overlay_normal_color" | "ui_bg_color" | "ui_scene_color"
                if !valid_color(&value) =>
            {
                Some("颜色需要 #RRGGBB 或 RRGGBB".to_string())
            }
            _ => None,
        };
        if let Some(text) = invalid {
            self.edit_error = Some(text.clone());
            self.note(text, true, cx);
            return false;
        }

        self.edit_error = None;
        self.edit_settings(
            |cfg| match field {
                "window_title" => cfg.window_title = value.chars().take(120).collect(),
                "kmnet_ip" => cfg.kmnet_ip = parsed_ip.clone().unwrap_or_default(),
                "kmnet_port" => cfg.kmnet_port = int_in(&value, 1, 65535).unwrap_or(cfg.kmnet_port),
                "kmnet_ms" => cfg.kmnet_ms = int_in(&value, 1, 50).unwrap_or(cfg.kmnet_ms),
                "kmnet_uuid" => cfg.kmnet_uuid = value.chars().take(64).collect(),
                "makcu_com" => cfg.makcu_com_port = int_in(&value, 1, 256).unwrap_or(cfg.makcu_com_port),
                "overlay_target_color" => cfg.overlay_target_color = value.clone(),
                "overlay_normal_color" => cfg.overlay_normal_color = value.clone(),
                "ui_bg_color" => {
                    let body = value.trim().trim_start_matches('#');
                    cfg.ui_bg_color = format!("#{}", body.chars().take(6).collect::<String>().to_ascii_uppercase());
                }
                "ui_scene_color" => {
                    let body = value.trim().trim_start_matches('#');
                    cfg.ui_scene_color = format!("#{}", body.chars().take(6).collect::<String>().to_ascii_uppercase());
                }
                _ => {}
            },
            false,
            cx,
        );
        crate::logln!("[ui] 文本设置 {field}");
        true
    }

    pub(super) fn clear_modal_remark(&mut self, cx: &mut Context<Self>) {
        self.discard_armed = false;
        if let Some(ed) = self.model_editor.as_mut() {
            if !ed.saving {
                ed.description.clear();
                ed.refresh_dirty();
                cx.notify();
            }
        }
    }

    pub(super) fn modal_remark_key(&mut self, event: &gpui::KeyDownEvent, cx: &mut Context<Self>) {
        let Some(ed) = self.model_editor.as_mut() else {
            return;
        };
        if ed.saving {
            return;
        }
        let key = event.keystroke.key.as_str();
        if self.editing != Some("modal_description") {
            if matches!(key, "enter" | "space") {
                self.editing = Some("modal_description");
                cx.notify();
                cx.stop_propagation();
            }
            return;
        }
        match key {
            "escape" => {
                self.editing = None;
                cx.notify();
                cx.stop_propagation();
            }
            "enter" if !event.keystroke.modifiers.control => {
                self.editing = None;
                cx.notify();
                cx.stop_propagation();
            }
            "backspace" => {
                if event.keystroke.modifiers.control {
                    ed.description.clear();
                } else {
                    ed.description.pop();
                }
                ed.refresh_dirty();
                cx.notify();
                cx.stop_propagation();
            }
            "v" if event.keystroke.modifiers.control => {
                if let Some(clip) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let clean: String = clip
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(40usize.saturating_sub(ed.description.chars().count()))
                        .collect();
                    ed.description.push_str(&clean);
                    ed.refresh_dirty();
                    cx.notify();
                }
                cx.stop_propagation();
            }
            _ => {
                if let Some(text) = event.keystroke.key_char.as_deref() {
                    if !text.is_empty() && !event.keystroke.modifiers.control {
                        for ch in text.chars().filter(|c| !c.is_control()) {
                            if ed.description.chars().count() >= 40 {
                                break;
                            }
                            ed.description.push(ch);
                        }
                        ed.refresh_dirty();
                        cx.notify();
                        cx.stop_propagation();
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::valid_color;

    #[test]
    fn colours_accept_6_or_8_hex_digits() {
        assert!(valid_color("#FF0000"));
        assert!(valid_color("00ff88"));
        assert!(valid_color("FF000080"));
        assert!(!valid_color("red"));
        assert!(!valid_color("#F00"));
        assert!(!valid_color(""));
    }
}
