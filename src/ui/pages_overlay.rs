use super::*;

use super::cards::ratio;

impl IveApp {
    /// 叠加与伪装：方框样式、颜色、透明度、窗口标题伪装。
    pub(super) fn overlay_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let overlay_card = self.group_with_badge(
            "画面叠加渲染",
            Some(if self.cfg.overlay_enabled { "已显示" } else { "已隐藏" }.into()),
            if self.cfg.overlay_enabled { OK } else { MUTED },
            vec![
                self.toggle_row("显示叠加方框", "overlay", self.cfg.overlay_enabled, cx),
                self.toggle_row("只画锁定目标", "overlay_only_target", self.cfg.overlay_only_target, cx),
                self.toggle_row("显示估算距离", "overlay_distance", self.cfg.overlay_show_distance, cx),
                self.select_row(
                    "方框样式",
                    "overlay_style",
                    self.cfg.overlay_style,
                    match self.cfg.overlay_style {
                        1 => "5/5 虚线",
                        2 => "2/2 点线",
                        _ => "实线",
                    },
                    vec![
                        dropdown::SelectOption::new(0, "实线"),
                        dropdown::SelectOption::new(1, "5/5 虚线"),
                        dropdown::SelectOption::new(2, "2/2 点线"),
                    ],
                    cx,
                ),
                self.stepper_bar("线条粗细", "thickness", format!("{} px", self.cfg.overlay_thickness), 1, ratio(self.cfg.overlay_thickness as f32, 1.0, 8.0), cx),
                self.stepper_bar("方框透明度", "opacity", format!("{:.0}%", self.cfg.overlay_opacity * 100.0), 5, ratio(self.cfg.overlay_opacity, 0.0, 1.0), cx),
            ],
        );

        let color_card = self.group_with_badge(
            "方框颜色",
            Some("十六进制".into()),
            ACCENT,
            vec![
                self.text_field("目标颜色", "overlay_target_color", &self.cfg.overlay_target_color, "#FF0000", cx),
                self.text_field("普通颜色", "overlay_normal_color", &self.cfg.overlay_normal_color, "#00FF00", cx),
                div().flex().flex_row().items_center().gap_3().px_3().py_2()
                    .child(swatch("目标", &self.cfg.overlay_target_color))
                    .child(swatch("普通", &self.cfg.overlay_normal_color)),
            ],
        );

        let disguise_card = self.group_with_badge(
            "窗口与进程伪装",
            Some(crate::config::disguise_label(self.cfg.disguise).to_string()),
            ACCENT,
            vec![
                self.select_row(
                    "伪装方式",
                    "disguise",
                    self.cfg.disguise,
                    crate::config::disguise_label(self.cfg.disguise),
                    vec![
                        dropdown::SelectOption::new(0, "关闭"),
                        dropdown::SelectOption::new(1, "System Monitor"),
                        dropdown::SelectOption::new(2, "随机辅助工具"),
                    ],
                    cx,
                ),
                div().px_3().py_2().text_sm().text_color(rgb(MUTED)).child(
                    "伪装同时作用于主窗口标题、叠加层窗口类名 / 标题、日志文件名，并隐藏调试线程、清除 PEB 与调试端口状态。",
                ),
            ],
        );

        let left = vec![overlay_card, color_card];
        let right = vec![disguise_card];
        let columns = self.split_columns(left, right, stacked);
        let content = div().flex().flex_col().gap_6().child(columns);
        self.card_page("overlay-scroll", content).into_any_element()
    }
}

/// 颜色预览：配置值是 #RRGGBB / RRGGBB，解析失败时显示品红（引擎同样回退）。
fn swatch(label: &'static str, value: &str) -> Div {
    let body = value.trim().trim_start_matches('#');
    let color = u32::from_str_radix(body, 16).unwrap_or(0xFF00FF);
    div()
        .flex().flex_row().items_center().gap_2()
        .child(div().size(px(20.0)).rounded_full().bg(rgb(color & 0xFFFFFF)).border_1().border_color(rgba(0x20_29_29_26)))
        .child(div().text_sm().text_color(rgb(MUTED)).child(format!("{label} #{:06X}", color & 0xFFFFFF)))
}
