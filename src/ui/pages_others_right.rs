use super::*;

use super::cards::{metric_tile, status_pill};

impl IveApp {
    pub(super) fn others_hero(
        &self,
        model: &str,
        classes_len: usize,
        enabled: usize,
        stacked: bool,
        _cx: &mut Context<Self>,
    ) -> Div {
        let status = self.shared.status();
        let inferring = self.shared.inferring();
        let (state_text, state_fg, state_bg) = if self.shared.reloading() {
            ("正在重载会话", WARN, WARN_BG)
        } else if status.error.is_some() {
            ("引擎异常", DANGER, DANGER_BG)
        } else if status.running && inferring {
            ("辅助功能生效中", OK, OK_BG)
        } else if status.running {
            ("推理已暂停", MUTED, PANEL_ALT)
        } else {
            ("引擎未启动", MUTED, PANEL_ALT)
        };

        let trigger_text = match self.cfg.trigger_mode {
            0 => "关闭",
            1 => "按住连发",
            _ => "单发",
        };
        let recoil_text = if self.cfg.recoil_enabled {
            format!("压枪 {}", self.cfg.recoil_strength)
        } else {
            "压枪关闭".to_string()
        };
        let predict_text = match self.cfg.predict_mode {
            0 => "关闭",
            1 => "保守",
            2 => "均衡",
            _ => "激进",
        };
        let overlay_text = if self.cfg.overlay_enabled { "方框开启" } else { "方框关闭" };
        let class_summary = if !self.cfg.class_filter_on {
            "全量参与".to_string()
        } else if classes_len == 0 {
            "等待加载模型".to_string()
        } else {
            format!("{enabled}/{classes_len} 类启用")
        };

        div()
            .flex().flex_col().gap_3().p_4().rounded_lg()
            .bg(rgb(PANEL_ELEVATED)).border_1().border_color(rgb(BORDER_STRONG)).shadow_md()
            .child(
                div().flex().flex_row().flex_wrap().items_center().justify_between().gap_2()
                    .pb_3().border_b_1().border_color(rgb(BORDER))
                    .child(
                        div().flex().flex_row().flex_wrap().items_center().gap_2()
                            .child(div().w(px(3.0)).h(px(14.0)).rounded_full().bg(rgb(ACCENT)))
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child("辅助功能总览"))
                            .child(status_pill(state_text, state_fg, state_bg))
                            .when(!model.is_empty(), |row| {
                                row.child(
                                    div().px_2().py_0p5().rounded_md().bg(rgb(PANEL)).border_1().border_color(rgb(BORDER))
                                        .text_xs().text_color(rgb(MUTED)).truncate()
                                        .child(format!("模型：{model}")),
                                )
                            }),
                    ),
            )
            .child(
                div().grid().grid_cols(if stacked { 2 } else { 4 }).gap_2()
                    .child(metric_tile("类别筛选", class_summary, if self.cfg.class_filter_on { OK } else { WARN }))
                    .child(metric_tile("扳机与压枪", format!("{trigger_text} · {recoil_text}"), ACCENT))
                    .child(metric_tile("预测与叠加", format!("{predict_text} · {overlay_text}"), TEXT))
                    .child(metric_tile(
                        "瞄准抖动",
                        format!("±{} px", self.cfg.aim_jitter),
                        if self.cfg.aim_jitter > 0 { ACCENT } else { MUTED },
                    )),
            )
    }

    pub(super) fn others_logs_card(&self) -> Div {
        let recent = crate::log::snapshot(8);
        let mut log_body = div()
            .flex().flex_col().gap_1().p_2p5().rounded_md()
            .bg(rgb(BG)).border_1().border_color(rgb(BORDER));
        if recent.is_empty() {
            log_body = log_body.child(div().text_xs().text_color(rgb(MUTED)).child("暂无日志"));
        }
        for line in &recent {
            let is_warn = matches!(line.level, crate::log::Level::Warn);
            log_body = log_body.child(
                div().flex().flex_row().items_start().gap_2().min_w(px(0.0))
                    .child(div().flex_shrink_0().text_xs().text_color(rgb(DIM)).child(line.at.clone()))
                    .child(
                        div().flex_shrink_0().px_1().rounded_sm()
                            .bg(rgb(if is_warn { WARN_BG } else { PANEL_ALT }))
                            .text_xs().text_color(rgb(if is_warn { WARN } else { MUTED }))
                            .child(line.level.tag()),
                    )
                    .child(div().flex_1().min_w(px(0.0)).truncate().text_xs().text_color(rgb(line.level.color())).child(line.text.clone())),
            );
        }

        self.group_with_badge(
            "最近运行日志",
            (!recent.is_empty()).then(|| format!("{} 条", recent.len())),
            MUTED,
            vec![log_body],
        )
    }
}
