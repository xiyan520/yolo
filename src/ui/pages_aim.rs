use super::*;

use super::cards::ratio;

impl IveApp {
    /// 瞄准：范围、部位、吸附、拉枪与人味。
    pub(super) fn aim_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let range_card = self.group_with_badge(
            "自瞄搜索范围",
            Some(self.range_label(self.cfg.range_hotkey1)),
            MUTED,
            vec![
                self.stepper_bar("热键1范围", "range1", self.range_label(self.cfg.range_hotkey1), 1, ratio(self.cfg.range_hotkey1 as f32, 10.0, 200.0), cx),
                self.stepper_bar("热键2范围", "range2", self.range_label(self.cfg.range_hotkey2), 1, ratio(self.cfg.range_hotkey2 as f32, 10.0, 200.0), cx),
                self.stepper_bar("狙击范围", "sniper_range", self.range_label(self.cfg.sniper_range), 1, ratio(self.cfg.sniper_range as f32, 10.0, 200.0), cx),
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
                self.stepper_bar("瞄准部位", "aim_part", format!("{} · {}", self.cfg.aim_part, crate::aim::part_label(self.cfg.aim_part)), 1, ratio(self.cfg.aim_part as f32, -5.0, 5.0), cx),
                self.stepper_bar("瞄准部位2", "aim_part2", format!("{} · {}", self.cfg.aim_part2, crate::aim::part_label(self.cfg.aim_part2)), 1, ratio(self.cfg.aim_part2 as f32, -5.0, 5.0), cx),
                self.stepper_bar("狙击部位", "sniper_part", format!("{} · {}", self.cfg.sniper_part, crate::aim::part_label(self.cfg.sniper_part)), 1, ratio(self.cfg.sniper_part as f32, -5.0, 5.0), cx),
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
                self.stepper_bar("瞄准死区", "deadzone", format!("{} px", self.cfg.aim_deadzone), 1, ratio(self.cfg.aim_deadzone as f32, 0.0, 32.0), cx),
                self.stepper_bar("最大步长", "max_step", if self.cfg.aim_max_step > 0 { format!("{}", self.cfg.aim_max_step) } else { "不限".to_string() }, 10, ratio(self.cfg.aim_max_step as f32, 0.0, 400.0), cx),
                self.stepper_bar("水平偏移", "offset_x", format!("{}", self.cfg.offset_x), 1, ratio(self.cfg.offset_x as f32, -5.0, 5.0), cx),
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
                self.stepper_bar(
                    "拉枪档位",
                    "aim_speed",
                    format!("{}", self.cfg.speed_level()),
                    1,
                    ratio(self.cfg.speed_level() as f32, 1.0, 20.0),
                    cx,
                ),
                self.stepper_bar(
                    "吸附强度",
                    "adsorb",
                    format!("{}%", self.cfg.aim_adsorb),
                    10,
                    ratio(self.cfg.aim_adsorb as f32, 0.0, 100.0),
                    cx,
                ),
                self.stepper_bar("瞄准抖动", "jitter", format!("±{} px", self.cfg.aim_jitter), 1, ratio(self.cfg.aim_jitter as f32, 0.0, 8.0), cx),
                self.stepper_bar("人味抖动", "humanize_sigma", format!("{}%", self.cfg.humanize_sigma), 1, ratio(self.cfg.humanize_sigma as f32, 0.0, 40.0), cx),
                self.stepper_bar("人味过冲", "humanize_overshoot", format!("{}%", self.cfg.humanize_overshoot), 1, ratio(self.cfg.humanize_overshoot as f32, 0.0, 20.0), cx),
                self.stepper_bar("人味步长", "humanize_step", format!("{}px", self.cfg.humanize_max_step), 10, ratio(self.cfg.humanize_max_step as f32, 0.0, 200.0), cx),
            ],
        );

        let left = vec![range_card, tracking_card];
        let right = vec![shaping_card];
        let columns = self.split_columns(left, right, stacked);
        let content = div().flex().flex_col().gap_6().child(columns);
        self.card_page("aim-scroll", content).into_any_element()
    }
}
