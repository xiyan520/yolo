use super::*;

fn key_tile(role: &'static str, vk: i32) -> Div {
    let bound = vk > 0;
    div()
        .flex().flex_col().gap_0p5().px_2p5().py_2().rounded_2xl()
        .bg(rgb(if bound { TILE_BG } else { PANEL_ALT }))
        .border_1().border_color(rgb(if bound { BORDER_STRONG } else { BORDER }))
        .child(div().text_xs().truncate().text_color(rgb(DIM)).child(role))
        .child(
            div().text_xs().font_weight(FontWeight::SEMIBOLD).truncate()
                .text_color(rgb(if bound { ACCENT } else { MUTED }))
                .child(crate::input::vk_name(vk)),
        )
}

impl IveApp {
    /// 首页：集中呈现所有需一眼掌握的引擎运行态、关键配置与快捷开关。
    pub(super) fn home_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let entries =
            with_store(&self.shared, |store| store.entries().to_vec()).unwrap_or_default();
        let current = self.cfg.current_model.clone();
        let active = entries.iter().find(|entry| entry.id == current);

        let hero = self.home_hero_banner(active, entries.len(), stacked, cx);
        let left = vec![
            self.home_aim_overview_card(cx),
            self.home_hotkeys_overview_card(stacked, cx),
        ];
        let right = vec![
            self.home_combat_overview_card(stacked, cx),
            self.recent_logs_card(cx),
        ];
        let grid = self.split_columns(left, right, stacked);

        let content = div().flex().flex_col().gap_5().child(hero).child(grid);
        self.card_page("home-scroll", content).into_any_element()
    }

    fn home_hotkeys_overview_card(&self, stacked: bool, cx: &mut Context<Self>) -> Div {
        let aim2_conflict = self.cfg.key_aim2 > 0 && self.cfg.key_aim2 == self.cfg.key_aim1;
        let sniper_conflict = self.cfg.key_aim3 > 0
            && (self.cfg.key_aim3 == self.cfg.key_aim1 || self.cfg.key_aim3 == self.cfg.key_aim2);
        let has_issue = aim2_conflict || sniper_conflict;
        let cycle = match self.cfg.aim_hotkey_cycle {
            1 => "仅热键1",
            2 => "仅热键2",
            _ => "双键循环",
        };

        let keys_grid = div()
            .grid().grid_cols(if stacked { 2 } else { 4 }).gap_2()
            .child(key_tile("1 扳机", self.cfg.key_trigger))
            .child(key_tile("2 狙击", self.cfg.key_aim3))
            .child(key_tile("3 热键1", self.cfg.key_aim1))
            .child(key_tile("4 热键2", self.cfg.key_aim2))
            .child(key_tile("压枪键", self.cfg.key_recoil))
            .child(key_tile("切部位", self.cfg.key_switch_part))
            .child(key_tile("隐藏窗口", self.cfg.key_f9))
            .child(key_tile("推理开关", self.cfg.key_f10));

        let footer = div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_2().pt_0p5()
            .child(
                div().text_xs().text_color(rgb(DIM)).child(format!(
                    "退出 {} · 微调 ↑↓←→ · {cycle}",
                    crate::input::vk_name(self.cfg.key_f4)
                )),
            )
            .child(self.button(
                "home-goto-input",
                "热键设置 →",
                cx.listener(|this, _: &ClickEvent, _w, cx| this.switch_to_page(Page::Input, cx)),
            ));

        self.group_with_badge(
            "全键位绑定与冲突状态",
            Some(if has_issue { "存在重复".into() } else { "链路正常".into() }),
            if has_issue { WARN } else { OK },
            vec![keys_grid, footer],
        )
    }

    fn recent_logs_card(&self, cx: &mut Context<Self>) -> Div {
        let all = crate::log::snapshot(200);
        let warn_count = all
            .iter()
            .filter(|l| matches!(l.level, crate::log::Level::Warn))
            .count();
        let recent = &all[all.len().saturating_sub(5)..];

        let mut body = div()
            .flex().flex_col().gap_1p5().p_3().rounded_2xl()
            .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER));
        if recent.is_empty() {
            body = body.child(div().py_2().text_sm().text_color(rgb(MUTED)).child("暂无引擎运行日志"));
        }
        for line in recent {
            let is_warn = matches!(line.level, crate::log::Level::Warn);
            body = body.child(
                div().flex().flex_row().items_center().gap_2().min_w(px(0.0))
                    .child(div().flex_shrink_0().text_xs().text_color(rgb(DIM)).child(line.at.clone()))
                    .child(
                        div().flex_shrink_0().px_1p5().py_0p5().rounded_full()
                            .bg(rgb(if is_warn { WARN_BG } else { PANEL_ALT }))
                            .text_xs().font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(if is_warn { WARN } else { MUTED }))
                            .child(line.level.tag()),
                    )
                    .child(
                        div().flex_1().min_w(px(0.0)).truncate().text_xs()
                            .text_color(rgb(if is_warn { WARN } else { TEXT }))
                            .child(line.text.clone()),
                    ),
            );
        }

        let footer = div()
            .flex().flex_row().items_center().justify_between().gap_2().pt_0p5()
            .child(
                div().text_xs().text_color(rgb(if warn_count > 0 { WARN } else { DIM }))
                    .child(format!("内存共 {} 条 · WARN {warn_count} 条", all.len())),
            )
            .child(self.button(
                "home-goto-logs",
                "全部日志 →",
                cx.listener(|this, _: &ClickEvent, _w, cx| this.switch_to_page(Page::Logs, cx)),
            ));

        self.group_with_badge(
            "最近运行动态",
            (!all.is_empty()).then(|| format!("最新 {} / {} 条", recent.len(), all.len())),
            if warn_count > 0 { WARN } else { MUTED },
            vec![body, footer],
        )
    }
}
