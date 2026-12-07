use super::*;

impl IveApp {
    /// 战斗：顶部状态链与战斗预设条 + 自动扳机(左) 与 压枪/预测平滑(右) 均衡双栏。
    pub(super) fn combat_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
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

        let top_bar = self.combat_top_bar(trigger_label, predict_label, cx);
        let trigger_card = self.combat_trigger_card(trigger_label, stacked, cx);
        let rules_card = self.info_strip(
            "战斗仲裁与安全隔离",
            &[
                "• 优先级链：自动扳机 > 狙击热键 > 自瞄热键 1 > 自瞄热键 2。",
                "• 扳机程序合成左键点击已做自触发屏蔽，不会反激活绑定在左键的自瞄。",
                "• 目标预测采用 180ms 窗口稳健拟合，静止目标强制零速防止空飘。",
            ],
            ACCENT,
            TILE_BG,
        );
        let recoil_card = self.combat_recoil_card(stacked, cx);
        let predict_card = self.combat_predict_card(predict_label, stacked, cx);

        let left = vec![trigger_card, rules_card];
        let right = vec![recoil_card, predict_card];
        let columns = self.split_columns(left, right, stacked);
        let content = div().flex().flex_col().gap_5().child(top_bar).child(columns);
        self.card_page("combat-scroll", content).into_any_element()
    }

    fn combat_top_bar(
        &self,
        trigger_label: &'static str,
        predict_label: &'static str,
        cx: &mut Context<Self>,
    ) -> Div {
        let chip = |text: String, fg: u32, bg: u32, border: u32| {
            div()
                .px_3().py_1().rounded_full()
                .bg(rgb(bg)).border_1().border_color(rgb(border))
                .text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(fg))
                .child(text)
        };

        div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_3()
            .px_4().py_3().rounded_3xl()
            .bg(rgb(SOLID)).border_1().border_color(rgb(BORDER)).shadow_sm()
            .child(
                div().flex().flex_row().flex_wrap().items_center().gap_2()
                    .child(chip(
                        format!("扳机 {trigger_label} · {}", crate::aim::part_label(self.cfg.trigger_part)),
                        if self.cfg.trigger_mode > 0 { OK } else { MUTED },
                        if self.cfg.trigger_mode > 0 { OK_BG } else { TILE_BG },
                        TILE_BORDER,
                    ))
                    .child(chip(
                        if self.cfg.recoil_enabled {
                            format!("压枪 强度 {}", self.cfg.recoil_strength)
                        } else {
                            "压枪 已关闭".to_string()
                        },
                        if self.cfg.recoil_enabled { ACCENT } else { MUTED },
                        if self.cfg.recoil_enabled { ACCENT_SOFT } else { TILE_BG },
                        if self.cfg.recoil_enabled { BORDER_STRONG } else { TILE_BORDER },
                    ))
                    .child(chip(
                        format!("预测 {predict_label} · 平滑 {}%", self.cfg.smooth),
                        MUTED,
                        TILE_BG,
                        TILE_BORDER,
                    )),
            )
            .child(
                div().flex().flex_row().flex_wrap().items_center().gap_1p5()
                    .child(div().text_xs().text_color(rgb(DIM)).pr_1().child("战斗预设"))
                    .child(self.button(
                        "combat-preset-off",
                        "全关",
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.edit_settings(|cfg| {
                                cfg.trigger_mode = 0;
                                cfg.recoil_enabled = false;
                                cfg.predict_mode = 0;
                            }, false, cx);
                            this.note("已关闭扳机、压枪与目标预测", false, cx);
                        }),
                    ))
                    .child(self.button(
                        "combat-preset-rifle",
                        "步枪稳压",
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.edit_settings(|cfg| {
                                cfg.recoil_enabled = true;
                                cfg.recoil_strength = 35;
                                cfg.predict_mode = 2;
                                cfg.predict_strength = 50;
                                cfg.smooth = 80;
                            }, false, cx);
                            this.note("已应用「步枪稳压」配置", false, cx);
                        }),
                    ))
                    .child(self.button(
                        "combat-preset-sniper",
                        "单发锁头",
                        cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.edit_settings(|cfg| {
                                cfg.trigger_mode = 2;
                                cfg.trigger_part = 4;
                                cfg.sniper_trigger_delay = 60;
                                cfg.predict_mode = 3;
                                cfg.predict_strength = 65;
                            }, false, cx);
                            this.note("已应用「单发锁头」配置", false, cx);
                        }),
                    )),
            )
    }

    fn combat_trigger_card(
        &self,
        trigger_label: &'static str,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut modes = div().grid().grid_cols(if stacked { 1 } else { 3 }).gap_2();
        for (mode, title, sub) in [
            (0, "关闭扳机", "仅手动开火"),
            (1, "按住连发", "持续瞄靶点射"),
            (2, "单发点射", "按间隔冷却触发"),
        ] {
            let active = self.cfg.trigger_mode == mode;
            let id = SharedString::from(format!("combat-trig-mode-{mode}"));
            let tile = div()
                .id(id.clone()).tab_stop(true).focusable()
                .flex().flex_col().gap_1().p_3().rounded_2xl()
                .border_1()
                .border_color(rgb(if active { ACCENT } else { TILE_BORDER }))
                .bg(rgb(if active { ACCENT_SOFT } else { TILE_BG }))
                .cursor_pointer()
                .hover(|s| s.border_color(rgb(ACCENT)))
                .child(
                    div().flex().flex_row().items_center().justify_between().gap_1()
                        .child(
                            div().text_xs().font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if active { ACCENT } else { TEXT })).child(title),
                        )
                        .child(div().size_2().rounded_full().bg(rgb(if active { ACCENT } else { BORDER_STRONG }))),
                )
                .child(div().text_xs().text_color(rgb(MUTED)).child(sub));
            modes = modes.child(self.tactile(
                tile,
                id,
                rgba(0x3C_73_70_1E),
                false,
                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.select_choice("trigger_mode", mode, cx);
                }),
            ));
        }

        let part_chips = self.pill_grid(
            "combat-trig-part",
            if stacked { 2 } else { 4 },
            self.cfg.trigger_part,
            &[(4, "头部"), (3, "颈部"), (1, "胸部"), (0, "中心")],
            |part, this, cx| this.select_choice("trigger_part", part, cx),
            cx,
        );

        self.group_with_badge(
            "自动扳机控制",
            Some(format!("{trigger_label} · {}", self.range_label(self.cfg.trigger_range))),
            if self.cfg.trigger_mode > 0 { OK } else { MUTED },
            vec![
                modes,
                part_chips,
                self.select_row(
                    "精确触发部位",
                    "trigger_part",
                    self.cfg.trigger_part,
                    dropdown::part_value_label(self.cfg.trigger_part),
                    dropdown::part_options(),
                    cx,
                ),
                self.slider_row(
                    "扳机范围",
                    "trigger_range",
                    self.cfg.trigger_range as f32,
                    SliderSpec::percent(10, 200),
                    false,
                    cx,
                ),
                self.slider_row(
                    "单发间隔",
                    "trigger_delay",
                    self.cfg.sniper_trigger_delay as f32,
                    SliderSpec::new(10.0, 500.0, 10.0, 0, " ms"),
                    false,
                    cx,
                ),
            ],
        )
    }

    fn combat_recoil_card(&self, stacked: bool, cx: &mut Context<Self>) -> Div {
        let presets = self.pill_grid(
            "combat-recoil",
            if stacked { 2 } else { 4 },
            if self.cfg.recoil_enabled { self.cfg.recoil_strength } else { i32::MIN },
            &[(20, "轻度 20"), (30, "默认 30"), (60, "强力 60"), (100, "重压 100")],
            |val, this, cx| {
                this.edit_settings(|cfg| {
                    cfg.recoil_enabled = true;
                    cfg.recoil_strength = val;
                }, false, cx);
                this.note(format!("压枪已启用 · 强度 {val}"), false, cx);
            },
            cx,
        );

        self.group_with_badge(
            "后坐力压枪控制",
            Some(if self.cfg.recoil_enabled {
                format!("强度 {}", self.cfg.recoil_strength)
            } else {
                "已关闭".to_string()
            }),
            if self.cfg.recoil_enabled { OK } else { MUTED },
            vec![
                self.toggle_row("开启压枪", "recoil", self.cfg.recoil_enabled, cx),
                presets,
                self.slider_row(
                    "压枪强度",
                    "recoil",
                    self.cfg.recoil_strength as f32,
                    SliderSpec::integer(1, 200, ""),
                    false,
                    cx,
                ),
            ],
        )
    }

    fn combat_predict_card(&self, predict_label: &'static str, stacked: bool, cx: &mut Context<Self>) -> Div {
        let modes = self.pill_grid(
            "combat-predict",
            if stacked { 2 } else { 4 },
            self.cfg.predict_mode,
            &[(0, "关闭"), (1, "保守"), (2, "均衡"), (3, "激进")],
            |mode, this, cx| this.select_choice("predict_mode", mode, cx),
            cx,
        );

        self.group_with_badge(
            "目标预测与叠加平滑",
            Some(predict_label.to_string()),
            if self.cfg.predict_mode > 0 { ACCENT } else { MUTED },
            vec![
                modes,
                self.slider_row(
                    "叠加预测强度",
                    "predict_strength",
                    self.cfg.predict_strength as f32,
                    SliderSpec::percent(0, 100),
                    false,
                    cx,
                ),
                self.slider_row(
                    "叠加平滑度",
                    "smooth",
                    self.cfg.smooth as f32,
                    SliderSpec::percent(1, 100),
                    false,
                    cx,
                ),
            ],
        )
    }
}
