//! Inline text settings: window title, KMBox network fields, overlay colours.

use super::*;

/// `#RRGGBB` or `RRGGBB` (the original also accepts 8 hex digits).
fn valid_color(text: &str) -> bool {
    let body = text.trim().trim_start_matches('#');
    matches!(body.len(), 6 | 8) && body.chars().all(|c| c.is_ascii_hexdigit())
}

impl IveApp {
    pub(super) fn set_text(&mut self, field: &'static str, raw: &str, cx: &mut Context<Self>) {
        let value = raw.trim().to_string();
        crate::logln!("[ui] 文本设置 {field}");
        let mut invalid: Option<String> = None;
        self.edit_settings(
            |cfg| match field {
                "window_title" => cfg.window_title = value.chars().take(120).collect(),
                "kmnet_ip" => match value.parse::<std::net::Ipv4Addr>() {
                    Ok(ip) => cfg.kmnet_ip = ip.to_string(),
                    Err(_) => invalid = Some(format!("KMBox 地址无效：{value}")),
                },
                "kmnet_uuid" => cfg.kmnet_uuid = value.chars().take(64).collect(),
                "overlay_target_color" => {
                    if valid_color(&value) {
                        cfg.overlay_target_color = value.clone();
                    } else {
                        invalid = Some("目标颜色需要 #RRGGBB 或 RRGGBB".to_string());
                    }
                }
                "overlay_normal_color" => {
                    if valid_color(&value) {
                        cfg.overlay_normal_color = value.clone();
                    } else {
                        invalid = Some("普通颜色需要 #RRGGBB 或 RRGGBB".to_string());
                    }
                }
                _ => {}
            },
            false,
            cx,
        );
        if let Some(text) = invalid {
            self.note(text, true, cx);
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
