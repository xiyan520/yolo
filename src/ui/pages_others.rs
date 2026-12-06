use super::*;

use super::cards::ratio;

impl IveApp {
    pub(super) fn others_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let (model_name, classes) = self
            .shared
            .classes
            .lock()
            .map(|filter| (filter.model.clone(), filter.entries.clone()))
            .unwrap_or_default();
        let enabled = classes.iter().filter(|entry| entry.enabled).count();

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
                self.stepper_bar("扳机范围", "trigger_range", format!("{}%", self.cfg.trigger_range), 10, ratio(self.cfg.trigger_range as f32, 10.0, 200.0), cx),
                self.stepper_bar("单发间隔", "trigger_delay", format!("{} ms", self.cfg.sniper_trigger_delay), 10, ratio(self.cfg.sniper_trigger_delay as f32, 10.0, 500.0), cx),
                self.stepper_bar(
                    "扳机部位",
                    "trigger_part",
                    format!("{} · {}", self.cfg.trigger_part, crate::aim::part_label(self.cfg.trigger_part)),
                    1,
                    ratio(self.cfg.trigger_part as f32, -5.0, 5.0),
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
                self.stepper_bar("压枪强度", "recoil", format!("{}", self.cfg.recoil_strength), 5, ratio(self.cfg.recoil_strength as f32, 1.0, 200.0), cx),
            ],
        );

        let predict_label = match self.cfg.predict_mode {
            0 => "关闭",
            1 => "保守",
            2 => "均衡",
            _ => "激进",
        };
        let predict_card = self.group_with_badge(
            "锁定吸附与叠加平滑",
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
                self.stepper_bar("叠加预测强度", "predict_strength", format!("{}%", self.cfg.predict_strength), 10, ratio(self.cfg.predict_strength as f32, 0.0, 100.0), cx),
                self.stepper_bar("叠加平滑度", "smooth", format!("{}%", self.cfg.smooth), 10, ratio(self.cfg.smooth as f32, 1.0, 100.0), cx),
                // 原版 `AimSettings.Humanize*`：形状阶段的速度抖动 / 过冲 / 单帧上限。
                self.stepper_bar("人味抖动", "humanize_sigma", format!("{}%", self.cfg.humanize_sigma), 1, ratio(self.cfg.humanize_sigma as f32, 0.0, 40.0), cx),
                self.stepper_bar("人味过冲", "humanize_overshoot", format!("{}%", self.cfg.humanize_overshoot), 1, ratio(self.cfg.humanize_overshoot as f32, 0.0, 20.0), cx),
                self.stepper_bar("人味步长", "humanize_step", format!("{}px", self.cfg.humanize_max_step), 10, ratio(self.cfg.humanize_max_step as f32, 0.0, 200.0), cx),
            ],
        );

        let overlay_card = self.group_with_badge(
            "画面叠加渲染",
            Some(if self.cfg.overlay_enabled { "已显示" } else { "已隐藏" }.into()),
            if self.cfg.overlay_enabled { OK } else { MUTED },
            vec![
                self.toggle_row("显示叠加方框", "overlay", self.cfg.overlay_enabled, cx),
                self.toggle_row("只画锁定目标", "overlay_only_target", self.cfg.overlay_only_target, cx),
                self.toggle_row("显示估算距离", "overlay_distance", self.cfg.overlay_show_distance, cx),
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
            ],
        );

        let mut class_list = div()
            .id("others-class-list")
            .flex().flex_col().gap_1().p_2().rounded_md()
            .bg(rgb(BG)).border_1().border_color(rgb(BORDER))
            .max_h(px(260.0)).overflow_y_scroll();
        if classes.is_empty() {
            class_list = class_list.child(
                div().py_3().px_2().text_xs().text_color(rgb(MUTED))
                    .child("还没有类别信息：引擎加载模型后将自动列出模型内嵌类别。"),
            );
        } else {
            for entry in &classes {
                class_list = class_list.child(self.class_row(entry, cx));
            }
        }

        let mut class_rows = vec![
            self.toggle_row("类别筛选启用", "class_filter", self.cfg.class_filter_on, cx),
            div()
                .flex().flex_row().gap_1p5().flex_wrap().p_1p5().rounded_md()
                .bg(rgb(BG)).border_1().border_color(rgb(BORDER))
                .child(self.button("class-all", "全开", cx.listener(|this, _: &ClickEvent, _w, cx| this.class_batch(ClassBatch::All, cx))))
                .child(self.button("class-none", "全关", cx.listener(|this, _: &ClickEvent, _w, cx| this.class_batch(ClassBatch::None, cx))))
                .child(self.button("class-enemy", "仅敌方", cx.listener(|this, _: &ClickEvent, _w, cx| this.class_batch(ClassBatch::Enemy, cx))))
                .child(self.button("class-reapply", "重新应用", cx.listener(|this, _: &ClickEvent, _w, cx| this.refresh_classes(cx)))),
        ];
        if !self.cfg.class_filter_on {
            class_rows.push(
                div().px_2p5().py_1p5().rounded_md().bg(rgb(WARN_BG)).border_1().border_color(rgb(WARN))
                    .text_xs().text_color(rgb(WARN))
                    .child("类别筛选已关闭：当前模型输出的所有类别都将参与瞄准。"),
            );
        }
        class_rows.push(div().child(class_list));

        let class_badge = (!classes.is_empty()).then(|| format!("{enabled}/{}", classes.len()));
        let class_card = self.group_with_badge("识别类型筛选", class_badge, OK, class_rows);

        let left = vec![trigger_card, recoil_card, predict_card, overlay_card];
        let right = vec![class_card, self.others_logs_card()];
        let columns = self.split_columns(left, right, stacked);

        let hero = self.others_hero(&model_name, classes.len(), enabled, stacked, cx);
        let content = div().flex().flex_col().gap_4().child(hero).child(columns);
        self.card_page("others-scroll", &self.others_scroll, content)
            .into_any_element()
    }
}
