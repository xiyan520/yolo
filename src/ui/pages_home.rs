use super::*;

impl IveApp {
    /// 首页：当前模型、推理管线、键位与战斗状态的集中总览。
    pub(super) fn home_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let dir = ModelStore::models_dir();
        let entries =
            with_store(&self.shared, |store| store.entries().to_vec()).unwrap_or_default();
        let current = self.cfg.current_model.clone();
        let active = entries.iter().find(|entry| entry.id == current);

        let spotlight = self.model_spotlight(active, &dir, stacked, cx);
        let capture_badge = self.capture_badge();
        let fov_badge = self.fov_badge();
        let backend = self.backend_label();
        let inference = self.inference_hero(
            capture_badge.as_deref(),
            Some(fov_badge.as_str()),
            &backend,
            stacked,
            cx,
        );
        let keys = self.keys_hero(stacked);
        let combat = self.combat_summary(stacked);
        let logs = self.recent_logs_card();

        let lower = self.split_columns(vec![keys], vec![combat, logs], stacked);
        let content = div().flex().flex_col().gap_6()
            .child(spotlight)
            .child(inference)
            .child(lower);
        self.card_page("home-scroll", content).into_any_element()
    }

    fn recent_logs_card(&self) -> Div {
        let recent = crate::log::snapshot(8);
        let mut body = div()
            .flex().flex_col().gap_1().p_2p5().rounded_2xl()
            .bg(rgb(0xF6F5F0)).border_1().border_color(rgb(0xE8E7E0));
        if recent.is_empty() {
            body = body.child(div().text_sm().text_color(rgb(MUTED)).child("暂无日志"));
        }
        for line in &recent {
            let is_warn = matches!(line.level, crate::log::Level::Warn);
            body = body.child(
                div().flex().flex_row().items_start().gap_2().min_w(px(0.0))
                    .child(div().flex_shrink_0().text_xs().text_color(rgb(DIM)).child(line.at.clone()))
                    .child(
                        div().flex_shrink_0().px_1().rounded_sm()
                            .bg(rgb(if is_warn { WARN_BG } else { PANEL_ALT }))
                            .text_xs().text_color(rgb(if is_warn { WARN } else { MUTED }))
                            .child(line.level.tag()),
                    )
                    .child(
                        div().flex_1().min_w(px(0.0)).truncate().text_xs()
                            .text_color(rgb(if is_warn { WARN } else { TEXT }))
                            .child(line.text.clone()),
                    ),
            );
        }

        self.group_with_badge(
            "最近运行日志",
            (!recent.is_empty()).then(|| format!("{} 条", recent.len())),
            MUTED,
            vec![body],
        )
    }
}
