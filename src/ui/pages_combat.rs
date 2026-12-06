use super::*;

use super::cards::metric_tile;

impl IveApp {
    /// 战斗：自动扳机、压枪、目标预测。
    pub(super) fn combat_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let trigger_label = match self.cfg.trigger_mode {
            0 => "关闭",
            1 => "按住连发",
            _ => "单发",
        };
        let trigger_card = self.group_with_badge(
            "自动扳机控制",
            Some(trigger_label.to_string()),
            if self.cfg.trigger_mode > 0 { ACCENT } else { MUTED },
            vec![
                self.select_row(
                    "扳机模式",
                    "trigger_mode",
                    self.cfg.trigger_mode,
                    trigger_label,
                    vec![
                        dropdown::SelectOption::new(0, "关闭"),
                        dropdown::SelectOption::new(1, "按住连发"),
                        dropdown::SelectOption::new(2, "单发"),
                    ],
                    cx,
                ),
                self.slider_row("扳机范围", "trigger_range", self.cfg.trigger_range as f32, SliderSpec::percent(10, 200), false, cx),
                self.slider_row("单发间隔", "trigger_delay", self.cfg.sniper_trigger_delay as f32, SliderSpec::new(10.0, 500.0, 10.0, 0, " ms"), false, cx),
                self.select_row(
                    "扳机部位",
                    "trigger_part",
                    self.cfg.trigger_part,
                    dropdown::part_value_label(self.cfg.trigger_part),
                    dropdown::part_options(),
                    cx,
                ),
            ],
        );

        let recoil_card = self.group_with_badge(
            "后坐力压枪",
            Some(if self.cfg.recoil_enabled {
                format!("强度 {}", self.cfg.recoil_strength)
            } else {
                "已关闭".to_string()
            }),
            if self.cfg.recoil_enabled { OK } else { MUTED },
            vec![
                self.toggle_row("开启压枪", "recoil", self.cfg.recoil_enabled, cx),
                self.slider_row("压枪强度", "recoil", self.cfg.recoil_strength as f32, SliderSpec::integer(1, 200, ""), false, cx),
            ],
        );

        let predict_label = match self.cfg.predict_mode {
            0 => "关闭",
            1 => "保守",
            2 => "均衡",
            _ => "激进",
        };
        let predict_card = self.group_with_badge(
            "目标预测与叠加平滑",
            Some(predict_label.to_string()),
            if self.cfg.predict_mode > 0 { ACCENT } else { MUTED },
            vec![
                self.select_row(
                    "叠加预测模式",
                    "predict_mode",
                    self.cfg.predict_mode,
                    predict_label,
                    vec![
                        dropdown::SelectOption::new(0, "关闭"),
                        dropdown::SelectOption::new(1, "保守"),
                        dropdown::SelectOption::new(2, "均衡"),
                        dropdown::SelectOption::new(3, "激进"),
                    ],
                    cx,
                ),
                self.slider_row("叠加预测强度", "predict_strength", self.cfg.predict_strength as f32, SliderSpec::percent(0, 100), false, cx),
                self.slider_row("叠加平滑度", "smooth", self.cfg.smooth as f32, SliderSpec::percent(1, 100), false, cx),
            ],
        );

        let left = vec![trigger_card, recoil_card];
        let right = vec![predict_card];
        let columns = self.split_columns(left, right, stacked);
        let content = div().flex().flex_col().gap_6().child(columns);
        self.card_page("combat-scroll", content).into_any_element()
    }

    /// 首页的战斗状态摘要（原战斗页顶部条）。
    pub(super) fn combat_summary(&self, stacked: bool) -> Div {
        let trigger_label = match self.cfg.trigger_mode {
            0 => "关闭",
            1 => "按住连发",
            _ => "单发",
        };
        let predict_label = match self.cfg.predict_mode {
            0 => "关闭",
            1 => "保守",
            2 => "均衡",
            _ => "激进",
        };
        let summary = div()
            .grid().grid_cols(if stacked { 2 } else { 4 }).gap_2()
            .child(metric_tile("扳机模式", trigger_label, if self.cfg.trigger_mode > 0 { ACCENT } else { MUTED }))
            .child(metric_tile(
                "压枪",
                if self.cfg.recoil_enabled { format!("强度 {}", self.cfg.recoil_strength) } else { "关闭".into() },
                if self.cfg.recoil_enabled { OK } else { MUTED },
            ))
            .child(metric_tile("预测", predict_label, if self.cfg.predict_mode > 0 { ACCENT } else { MUTED }))
            .child(metric_tile("平滑", format!("{}%", self.cfg.smooth), TEXT));

        div().p_2().rounded_3xl().bg(rgba(0xFF_FF_FF_99))
            .border_1().border_color(rgba(0x20_29_29_10)).child(summary)
    }
}
