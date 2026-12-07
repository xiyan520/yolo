use super::*;

impl IveApp {
    /// 瞄准：顶部状态与手感预设条 + 范围/部位(左) 与 动力学/人味(右) 均衡双栏布局。
    pub(super) fn aim_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let forced_part = match self.cfg.switch_mode {
            1 => 4,
            2 => 0,
            3 => -5,
            _ => self.cfg.aim_part,
        };
        let part_label = if self.cfg.switch_mode != 0 {
            format!("{} · 强制", crate::aim::part_label(forced_part))
        } else {
            crate::aim::part_label(self.cfg.aim_part).to_string()
        };

        let top_bar = self.aim_top_bar(&part_label, cx);
        let range_card = self.aim_range_card(cx);
        let part_card = self.aim_part_card(&part_label, stacked, cx);
        let dynamics_card = self.aim_dynamics_card(cx);
        let humanize_card = self.aim_humanize_card(cx);

        let left = vec![range_card, part_card];
        let right = vec![dynamics_card, humanize_card];
        let columns = self.split_columns(left, right, stacked);
        let content = div().flex().flex_col().gap_5().child(top_bar).child(columns);
        self.card_page("aim-scroll", content).into_any_element()
    }

    fn aim_top_bar(&self, part_label: &str, cx: &mut Context<Self>) -> Div {
        let level = self.cfg.speed_level();
        let chip = |text: String, fg: u32, bg: u32, border: u32| {
            div()
                .px_3().py_1().rounded_full()
                .bg(rgb(bg)).border_1().border_color(rgb(border))
                .text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(fg))
                .child(text)
        };
        let profile_btn = |id: &'static str, label: &'static str, speed: i32, adsorb: i32, dz: i32, jitter: i32, sigma: i32, overshoot: i32, step: i32| {
            self.button(
                id,
                label,
                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.edit_settings(|cfg| {
                        cfg.aim_speed_level = speed;
                        cfg.speed_x = 700 + 260 * (speed - 1);
                        cfg.aim_adsorb = adsorb;
                        cfg.aim_deadzone = dz;
                        cfg.aim_jitter = jitter;
                        cfg.humanize_sigma = sigma;
                        cfg.humanize_overshoot = overshoot;
                        cfg.humanize_max_step = step;
                    }, false, cx);
                    this.note(format!("已应用「{label}」瞄准手感"), false, cx);
                }),
            )
        };

        div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_3()
            .px_4().py_3().rounded_3xl()
            .bg(rgb(SOLID)).border_1().border_color(rgb(BORDER)).shadow_sm()
            .child(
                div().flex().flex_row().flex_wrap().items_center().gap_2()
                    .child(chip(
                        format!("范围 {}", self.range_label(self.cfg.range_hotkey1)),
                        ACCENT,
                        ACCENT_SOFT,
                        BORDER_STRONG,
                    ))
                    .child(chip(
                        format!("部位 {part_label}"),
                        if self.cfg.switch_mode != 0 { WARN } else { OK },
                        if self.cfg.switch_mode != 0 { WARN_BG } else { OK_BG },
                        TILE_BORDER,
                    ))
                    .child(chip(
                        format!("{level} 档 · 吸附 {}%", self.cfg.aim_adsorb),
                        MUTED,
                        TILE_BG,
                        TILE_BORDER,
                    )),
            )
            .child(
                div().flex().flex_row().flex_wrap().items_center().gap_1p5()
                    .child(div().text_xs().text_color(rgb(DIM)).pr_1().child("手感预设"))
                    .child(profile_btn("aim-preset-raw", "零扰直跟", 8, 100, 1, 0, 0, 0, 160))
                    .child(profile_btn("aim-preset-default", "默认均衡", 5, 100, 2, 0, 20, 3, 160))
                    .child(profile_btn("aim-preset-soft", "拟真柔和", 4, 75, 3, 1, 26, 6, 110)),
            )
    }

    fn aim_range_card(&self, cx: &mut Context<Self>) -> Div {
        let range_spec = SliderSpec::percent(10, 200);
        let scope_pair = div()
            .grid().grid_cols(2).gap_2()
            .child(
                div().flex().flex_row().items_center().justify_between().px_3().py_2().rounded_2xl()
                    .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
                    .child(div().text_xs().text_color(rgb(MUTED)).child("普通半径"))
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(ACCENT)).child(self.range_label(self.cfg.range_hotkey1))),
            )
            .child(
                div().flex().flex_row().items_center().justify_between().px_3().py_2().rounded_2xl()
                    .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
                    .child(div().text_xs().text_color(rgb(MUTED)).child("狙击半径"))
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child(self.range_label(self.cfg.sniper_range))),
            );

        self.group_with_badge(
            "搜索视野范围",
            Some(self.range_label(self.cfg.range_hotkey1)),
            ACCENT,
            vec![
                scope_pair,
                self.quick_number_row(
                    "常用半径",
                    "range1",
                    range_spec,
                    self.cfg.range_hotkey1 as f32,
                    &[(30.0, "30%"), (50.0, "50%"), (80.0, "80%"), (120.0, "120%")],
                    cx,
                ),
                self.slider_row("自瞄范围", "range1", self.cfg.range_hotkey1 as f32, range_spec, false, cx),
                self.slider_row("狙击范围", "sniper_range", self.cfg.sniper_range as f32, range_spec, false, cx),
            ],
        )
    }

    fn aim_part_card(&self, part_label: &str, stacked: bool, cx: &mut Context<Self>) -> Div {
        let quick_parts = self.pill_grid(
            "aim-part-chip",
            if stacked { 3 } else { 5 },
            if self.cfg.switch_mode == 0 { self.cfg.aim_part } else { i32::MIN },
            &[(4, "头部"), (3, "颈部"), (1, "胸部"), (0, "中心"), (-5, "腿部")],
            |part, this, cx| this.select_choice("aim_part", part, cx),
            cx,
        );

        let mut force_grid = div().grid().grid_cols(if stacked { 2 } else { 4 }).gap_1p5();
        for (mode, name) in [(0, "关闭强制"), (1, "强制头"), (2, "强制中心"), (3, "强制腿")] {
            let active = self.cfg.switch_mode == mode;
            let id = SharedString::from(format!("aim-force-{mode}"));
            let fg = if active && mode != 0 { WARN } else if active { ACCENT } else { MUTED };
            let bg = if active && mode != 0 { WARN_BG } else if active { ACCENT_SOFT } else { TILE_BG };
            let border = if active && mode != 0 { WARN } else if active { ACCENT } else { TILE_BORDER };
            let chip = div()
                .id(id.clone()).tab_stop(true).focusable()
                .flex().items_center().justify_center()
                .py_1p5().rounded_full()
                .border_1().border_color(rgb(border)).bg(rgb(bg))
                .text_xs()
                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                .text_color(rgb(fg))
                .cursor_pointer()
                .hover(|s| s.border_color(rgb(ACCENT)))
                .focus(|s| s.border_2().border_color(rgb(FOCUS)));
            force_grid = force_grid.child(
                self.tactile(
                    chip,
                    id,
                    rgba(0x3C_73_70_1E),
                    false,
                    cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.select_choice("switch_mode", mode, cx);
                    }),
                )
                .child(name),
            );
        }

        self.group_with_badge(
            "瞄准部位与精准偏移",
            Some(part_label.to_string()),
            if self.cfg.switch_mode != 0 { WARN } else { OK },
            vec![
                quick_parts,
                self.select_row(
                    "精确部位",
                    "aim_part",
                    self.cfg.aim_part,
                    dropdown::part_value_label(self.cfg.aim_part),
                    dropdown::part_options(),
                    cx,
                ),
                self.select_row(
                    "狙击部位",
                    "sniper_part",
                    self.cfg.sniper_part,
                    dropdown::part_value_label(self.cfg.sniper_part),
                    dropdown::part_options(),
                    cx,
                ),
                self.toggle_row("狙击部位跟随", "sniper_follow", self.cfg.sniper_follow, cx),
                force_grid,
                self.slider_row("水平偏移", "offset_x", self.cfg.offset_x as f32, SliderSpec::new(-5.0, 5.0, 1.0, 0, " px"), false, cx),
            ],
        )
    }

    fn aim_dynamics_card(&self, cx: &mut Context<Self>) -> Div {
        let level = self.cfg.speed_level();
        let predict_text = match self.cfg.predict_mode {
            0 => "关闭",
            1 => "保守",
            2 => "均衡",
            _ => "激进",
        };
        let strip = div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_2()
            .px_3p5().py_2().rounded_2xl()
            .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
            .child(
                div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(ACCENT))
                    .child(format!("{level} 档 · 收敛比 {:.2}×", crate::aim::edge::converge_ratio(level))),
            )
            .child(
                div().text_xs().text_color(rgb(MUTED))
                    .child(format!("死区 {}px · 预测 {predict_text}", self.cfg.aim_deadzone)),
            );

        self.group_with_badge(
            "拉枪速度与跟踪动力学",
            Some(format!("{level} 档")),
            ACCENT,
            vec![
                strip,
                self.slider_row("拉枪档位", "aim_speed", level as f32, SliderSpec::integer(1, 20, " 档"), false, cx),
                self.slider_row("吸附强度", "adsorb", self.cfg.aim_adsorb as f32, SliderSpec::percent(0, 100), false, cx),
                self.slider_row("瞄准死区", "deadzone", self.cfg.aim_deadzone as f32, SliderSpec::integer(0, 32, " px"), false, cx),
                self.slider_row("最大步长", "max_step", self.cfg.aim_max_step as f32, SliderSpec::new(0.0, 400.0, 10.0, 0, " px").with_zero_label("不限"), false, cx),
            ],
        )
    }

    fn aim_humanize_card(&self, cx: &mut Context<Self>) -> Div {
        let has_humanize = self.cfg.aim_jitter > 0
            || self.cfg.humanize_sigma > 0
            || self.cfg.humanize_overshoot > 0;
        let badge = if has_humanize {
            format!("±{}px · {}% 过冲", self.cfg.aim_jitter, self.cfg.humanize_overshoot)
        } else {
            "零扰动".to_string()
        };
        let mut rows = vec![
            self.slider_row("瞄准抖动", "jitter", self.cfg.aim_jitter as f32, SliderSpec::integer(0, 8, " px").with_prefix("±"), false, cx),
            self.slider_row("人味抖动", "humanize_sigma", self.cfg.humanize_sigma as f32, SliderSpec::percent(0, 40), false, cx),
            self.slider_row("人味过冲", "humanize_overshoot", self.cfg.humanize_overshoot as f32, SliderSpec::percent(0, 20), false, cx),
            self.slider_row("人味步长", "humanize_step", self.cfg.humanize_max_step as f32, SliderSpec::new(0.0, 200.0, 10.0, 0, " px"), false, cx),
        ];
        if has_humanize {
            rows.push(
                div().flex().flex_row().items_center().justify_end().pt_1()
                    .child(self.button(
                        "aim-clear-humanize",
                        "归零抖动与过冲",
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.edit_settings(|cfg| {
                                cfg.aim_jitter = 0;
                                cfg.humanize_sigma = 0;
                                cfg.humanize_overshoot = 0;
                            }, false, cx);
                            this.note("已归零瞄准抖动与人味过冲", false, cx);
                        }),
                    )),
            );
        }
        self.group_with_badge(
            "人味曲线与微扰控制",
            Some(badge),
            if has_humanize { ACCENT } else { OK },
            rows,
        )
    }
}
