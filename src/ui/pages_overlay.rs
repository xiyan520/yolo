use super::*;

const BOX_COLOR_PRESETS: [(&str, &str, &str); 4] = [
    ("红 / 绿", "#FF3B30", "#34C759"),
    ("青 / 白", "#2CE6D0", "#FFFFFF"),
    ("琥珀 / 冰蓝", "#FFB020", "#58B8FF"),
    ("玫红 / 翠绿", "#FF2E7E", "#3EE68A"),
];

impl IveApp {
    /// 叠加伪装：顶部状态条 + 叠加/配色/伪装(左) 与 顶部与背景配色/液态玻璃(右)。
    pub(super) fn overlay_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let style_label = match self.cfg.overlay_style {
            1 => "5/5 虚线",
            2 => "2/2 点线",
            _ => "实线",
        };
        let scene_hex = self.scene_color();
        let canvas_hex = self.canvas_color();

        let top_bar = self.overlay_top_bar(style_label, scene_hex, canvas_hex, cx);
        let overlay_card = self.overlay_render_card(stacked, cx);
        let color_card = self.overlay_color_card(stacked, cx);
        let disguise_card = self.overlay_disguise_card(stacked, cx);
        let theme_card = self.overlay_theme_card(scene_hex, canvas_hex, stacked, cx);
        let glass = self.glass_card(cx);

        let left = vec![overlay_card, color_card, disguise_card];
        let right = vec![theme_card, glass];
        let columns = self.split_columns(left, right, stacked);
        let content = div().flex().flex_col().gap_5().child(top_bar).child(columns);
        self.card_page("overlay-scroll", content).into_any_element()
    }

    fn overlay_top_bar(
        &self,
        style_label: &'static str,
        scene_hex: u32,
        canvas_hex: u32,
        cx: &mut Context<Self>,
    ) -> Div {
        let glass_label = match self.cfg.glass_mode {
            crate::config::GLASS_CLEAR => "清透",
            crate::config::GLASS_TINTED => "染色",
            crate::config::GLASS_FROSTED => "磨砂",
            crate::config::GLASS_SOLID => "实心",
            crate::config::GLASS_CUSTOM => "自定义",
            _ => "自动",
        };
        let chip = |text: String, fg: u32, bg: u32, border: u32| {
            div()
                .px_3().py_1().rounded_full()
                .bg(rgb(bg)).border_1().border_color(rgb(border))
                .text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(fg))
                .child(text)
        };
        let is_default_theme = scene_hex == SCENE && canvas_hex == CANVAS;

        div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_3()
            .px_4().py_3().rounded_3xl()
            .bg(rgb(SOLID)).border_1().border_color(rgb(BORDER)).shadow_sm()
            .child(
                div().flex().flex_row().flex_wrap().items_center().gap_2()
                    .child(chip(
                        format!(
                            "叠加 {} · {style_label} · {}px",
                            if self.cfg.overlay_enabled { "已显示" } else { "已隐藏" },
                            self.cfg.overlay_thickness
                        ),
                        if self.cfg.overlay_enabled { OK } else { MUTED },
                        if self.cfg.overlay_enabled { OK_BG } else { TILE_BG },
                        TILE_BORDER,
                    ))
                    .child(chip(
                        format!("伪装 {}", crate::config::disguise_label(self.cfg.disguise)),
                        if self.cfg.disguise > 0 { ACCENT } else { MUTED },
                        if self.cfg.disguise > 0 { ACCENT_SOFT } else { TILE_BG },
                        if self.cfg.disguise > 0 { BORDER_STRONG } else { TILE_BORDER },
                    ))
                    .child(
                        div()
                            .flex().flex_row().items_center().gap_1p5().px_3().py_1().rounded_full()
                            .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
                            .child(div().size_2p5().rounded_full().bg(rgb(scene_hex)).border_1().border_color(rgb(BORDER_STRONG)))
                            .child(div().text_xs().text_color(rgb(DIM)).child("→"))
                            .child(div().size_2p5().rounded_full().bg(rgb(canvas_hex)).border_1().border_color(rgb(BORDER_STRONG)))
                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child(format!("玻璃 {glass_label}"))),
                    ),
            )
            .child(
                div().flex().flex_row().flex_wrap().items_center().gap_1p5()
                    .child(self.button(
                        "overlay-quick-toggle",
                        if self.cfg.overlay_enabled { "隐藏方框" } else { "显示方框" },
                        cx.listener(|this, _: &ClickEvent, _w, cx| this.toggle_bool("overlay", cx)),
                    ))
                    .when(!is_default_theme, |row| {
                        row.child(self.button(
                            "overlay-quick-bg-reset",
                            "恢复默认配色",
                            cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.edit_settings(|cfg| {
                                    cfg.ui_scene_color = format!("#{SCENE:06X}");
                                    cfg.ui_bg_color = format!("#{CANVAS:06X}");
                                }, false, cx);
                                this.note("界面顶部与背景颜色已恢复默认", false, cx);
                            }),
                        ))
                    }),
            )
    }

    fn overlay_render_card(&self, stacked: bool, cx: &mut Context<Self>) -> Div {
        let styles = self.pill_grid(
            "overlay-style",
            if stacked { 1 } else { 3 },
            self.cfg.overlay_style,
            &[(0, "实线框"), (1, "5/5 虚线"), (2, "2/2 点线")],
            |style, this, cx| this.select_choice("overlay_style", style, cx),
            cx,
        );

        self.group_with_badge(
            "画面叠加渲染",
            Some(if self.cfg.overlay_enabled { "已显示" } else { "已隐藏" }.into()),
            if self.cfg.overlay_enabled { OK } else { MUTED },
            vec![
                self.toggle_row("显示叠加方框", "overlay", self.cfg.overlay_enabled, cx),
                self.toggle_row("只画锁定目标", "overlay_only_target", self.cfg.overlay_only_target, cx),
                self.toggle_row("显示估算距离", "overlay_distance", self.cfg.overlay_show_distance, cx),
                styles,
                self.slider_row("线条粗细", "thickness", self.cfg.overlay_thickness as f32, SliderSpec::integer(1, 8, " px"), false, cx),
                self.slider_row("方框透明度", "opacity", self.cfg.overlay_opacity * 100.0, SliderSpec::integer(5, 100, "%"), false, cx),
            ],
        )
    }

    fn overlay_color_card(&self, stacked: bool, cx: &mut Context<Self>) -> Div {
        let target_c = super::theme::parse_hex_color(&self.cfg.overlay_target_color, 0xFF0000);
        let normal_c = super::theme::parse_hex_color(&self.cfg.overlay_normal_color, 0x00FF00);
        let preview_stage = div()
            .flex().flex_row().items_center().justify_between().gap_3()
            .p_3().rounded_2xl().bg(rgb(SCENE)).border_1().border_color(rgba(0xE2_F0_ED_33))
            .child(
                div().flex().flex_row().items_center().gap_3()
                    .child(preview_box("锁定目标", target_c, self.cfg.overlay_thickness, self.cfg.overlay_opacity, self.cfg.overlay_style))
                    .when(!self.cfg.overlay_only_target, |row| {
                        row.child(preview_box("候选框", normal_c, self.cfg.overlay_thickness, self.cfg.overlay_opacity, self.cfg.overlay_style))
                    }),
            )
            .child(
                div().flex().flex_col().items_end().gap_1()
                    .child(swatch("目标", target_c))
                    .child(swatch("普通", normal_c)),
            );

        let mut presets = div().grid().grid_cols(if stacked { 2 } else { 4 }).gap_1p5();
        for (name, t_hex, n_hex) in BOX_COLOR_PRESETS {
            let active = self.cfg.overlay_target_color.eq_ignore_ascii_case(t_hex)
                && self.cfg.overlay_normal_color.eq_ignore_ascii_case(n_hex);
            let id = SharedString::from(format!("color-preset-{name}"));
            let btn = div()
                .id(id.clone()).tab_stop(true).focusable()
                .flex().flex_row().items_center().justify_center().gap_1p5()
                .py_1p5().rounded_full()
                .border_1().border_color(rgb(if active { ACCENT } else { TILE_BORDER }))
                .bg(rgb(if active { ACCENT_SOFT } else { TILE_BG }))
                .text_xs().font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                .text_color(rgb(if active { ACCENT } else { MUTED }))
                .cursor_pointer()
                .hover(|s| s.border_color(rgb(ACCENT)).text_color(rgb(TEXT)));
            presets = presets.child(
                self.tactile(
                    btn,
                    id,
                    rgba(0x3C_73_70_1E),
                    false,
                    cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.edit_settings(|cfg| {
                            cfg.overlay_target_color = t_hex.to_string();
                            cfg.overlay_normal_color = n_hex.to_string();
                        }, false, cx);
                        this.note(format!("方框配色已切换为「{name}」"), false, cx);
                    }),
                )
                .child(div().size_2().rounded_full().bg(rgb(super::theme::parse_hex_color(t_hex, 0xFF0000))))
                .child(name),
            );
        }

        self.group_with_badge(
            "方框配色与实时预览",
            Some(format!("#{target_c:06X}")),
            ACCENT,
            vec![
                presets,
                self.text_field("目标颜色", "overlay_target_color", &self.cfg.overlay_target_color, "#FF0000", cx),
                self.text_field("普通颜色", "overlay_normal_color", &self.cfg.overlay_normal_color, "#00FF00", cx),
                preview_stage,
            ],
        )
    }

    fn overlay_disguise_card(&self, stacked: bool, cx: &mut Context<Self>) -> Div {
        let modes = self.pill_grid(
            "overlay-disguise",
            if stacked { 1 } else { 3 },
            self.cfg.disguise,
            &[(0, "关闭伪装"), (1, "System Monitor"), (2, "随机辅助工具")],
            |mode, this, cx| this.select_choice("disguise", mode, cx),
            cx,
        );

        self.group_with_badge(
            "窗口与进程伪装",
            Some(crate::config::disguise_label(self.cfg.disguise).to_string()),
            if self.cfg.disguise > 0 { ACCENT } else { MUTED },
            vec![
                modes,
                div().px_3().py_1p5().text_xs().text_color(rgb(MUTED)).child(
                    "同步修改主窗口标题、叠加层窗口类名/标题与日志文件名，并隐藏调试线程及 PEB 状态。",
                ),
            ],
        )
    }
}

fn preview_box(label: &'static str, hex: u32, thickness: i32, opacity: f32, style: i32) -> Div {
    let alpha = ((opacity * 255.0).round() as u32).clamp(20, 255);
    let border = rgba((hex << 8) | alpha);
    let dash_tag = match style {
        1 => "虚线",
        2 => "点线",
        _ => "实线",
    };
    div()
        .flex().flex_col().items_center().justify_center().gap_0p5()
        .w(px(74.0)).h(px(56.0)).rounded_lg()
        .border(px(thickness.clamp(1, 5) as f32))
        .when(style > 0, |b| b.border_dashed())
        .border_color(border)
        .bg(rgba((hex << 8) | 0x18))
        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(GLINT)).child(label))
        .child(div().text_xs().text_color(rgba(0xE2_F0_ED_AA)).child(dash_tag))
}

fn swatch(label: &'static str, color: u32) -> Div {
    div()
        .flex().flex_row().items_center().gap_1p5()
        .child(div().size_3().rounded_full().bg(rgb(color)).border_1().border_color(rgba(0xFF_FF_FF_44)))
        .child(div().text_xs().text_color(rgb(MIST)).child(format!("{label} #{color:06X}")))
}
