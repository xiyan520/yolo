use super::*;

impl IveApp {
    /// 瞄准：范围、部位、吸附、拉枪与人味。
    pub(super) fn aim_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let range_card = self.group_with_badge(
            "自瞄搜索范围",
            Some(self.range_label(self.cfg.range_hotkey1)),
            MUTED,
            vec![
                self.slider_row("热键1范围", "range1", self.cfg.range_hotkey1 as f32, SliderSpec::percent(10, 200), false, cx),
                self.slider_row("热键2范围", "range2", self.cfg.range_hotkey2 as f32, SliderSpec::percent(10, 200), false, cx),
                self.slider_row("狙击范围", "sniper_range", self.cfg.sniper_range as f32, SliderSpec::percent(10, 200), false, cx),
                self.select_row(
                    "瞄准热键循环",
                    "aim_hotkey_cycle",
                    self.cfg.aim_hotkey_cycle,
                    match self.cfg.aim_hotkey_cycle {
                        1 => "仅热键1",
                        2 => "仅热键2",
                        _ => "热键1 + 热键2",
                    },
                    vec![
                        dropdown::SelectOption::new(1, "仅热键1"),
                        dropdown::SelectOption::new(2, "仅热键2"),
                        dropdown::SelectOption::new(3, "热键1 + 热键2"),
                    ],
                    cx,
                ),
            ],
        );

        let forced_part = match self.cfg.switch_mode {
            1 => 4,
            2 => 0,
            3 => -5,
            _ => self.cfg.aim_part,
        };
        let part_badge = if self.cfg.switch_mode != 0 {
            format!("强制 {} · 覆盖单独设置", crate::aim::part_label(forced_part))
        } else if self.cfg.dual_aim && self.cfg.aim_part2_follow {
            format!("{} · 热键2 跟随热键1", crate::aim::part_label(self.cfg.aim_part))
        } else {
            crate::aim::part_label(self.cfg.aim_part).to_string()
        };
        let tracking_card = self.group_with_badge(
            "部位与跟踪动力学",
            Some(part_badge),
            OK,
            vec![
                self.slider_row("瞄准部位", "aim_part", self.cfg.aim_part as f32, SliderSpec::part(), false, cx),
                self.slider_row("瞄准部位2", "aim_part2", self.cfg.aim_part2 as f32, SliderSpec::part(), false, cx),
                self.slider_row("狙击部位", "sniper_part", self.cfg.sniper_part as f32, SliderSpec::part(), false, cx),
                self.toggle_row("瞄准部位2跟随", "aim_part2_follow", self.cfg.aim_part2_follow, cx),
                self.toggle_row("狙击部位跟随", "sniper_follow", self.cfg.sniper_follow, cx),
                self.select_row(
                    "强制部位",
                    "switch_mode",
                    self.cfg.switch_mode,
                    match self.cfg.switch_mode {
                        1 => "强制头",
                        2 => "强制中心",
                        3 => "强制腿",
                        _ => "关闭",
                    },
                    vec![
                        dropdown::SelectOption::new(0, "关闭"),
                        dropdown::SelectOption::new(1, "强制头"),
                        dropdown::SelectOption::new(2, "强制中心"),
                        dropdown::SelectOption::new(3, "强制腿"),
                    ],
                    cx,
                ),
                self.slider_row("瞄准死区", "deadzone", self.cfg.aim_deadzone as f32, SliderSpec::integer(0, 32, " px"), false, cx),
                self.slider_row("最大步长", "max_step", self.cfg.aim_max_step as f32, SliderSpec::new(0.0, 400.0, 10.0, 0, " px").with_zero_label("不限"), false, cx),
                self.slider_row("水平偏移", "offset_x", self.cfg.offset_x as f32, SliderSpec::new(-5.0, 5.0, 1.0, 0, " px"), false, cx),
            ],
        );

        let predict_text = match self.cfg.predict_mode {
            0 => "关闭",
            1 => "保守",
            2 => "均衡",
            _ => "激进",
        };
        let shaping_card = self.group_with_badge(
            "拉枪曲线与人味",
            Some(format!("叠加预测 {predict_text}")),
            ACCENT,
            vec![
                self.slider_row(
                    "拉枪档位",
                    "aim_speed",
                    self.cfg.speed_level() as f32,
                    SliderSpec::integer(1, 20, " 档"),
                    false,
                    cx,
                ),
                self.slider_row("吸附强度", "adsorb", self.cfg.aim_adsorb as f32, SliderSpec::percent(0, 100), false, cx),
                self.slider_row("瞄准抖动", "jitter", self.cfg.aim_jitter as f32, SliderSpec::integer(0, 8, " px").with_prefix("±"), false, cx),
                self.slider_row("人味抖动", "humanize_sigma", self.cfg.humanize_sigma as f32, SliderSpec::percent(0, 40), false, cx),
                self.slider_row("人味过冲", "humanize_overshoot", self.cfg.humanize_overshoot as f32, SliderSpec::percent(0, 20), false, cx),
                self.slider_row("人味步长", "humanize_step", self.cfg.humanize_max_step as f32, SliderSpec::new(0.0, 200.0, 10.0, 0, " px"), false, cx),
            ],
        );

        let left = vec![range_card, tracking_card];
        let right = vec![shaping_card];
        let columns = self.split_columns(left, right, stacked);
        let content = div().flex().flex_col().gap_6().child(columns);
        self.card_page("aim-scroll", content).into_any_element()
    }
}
