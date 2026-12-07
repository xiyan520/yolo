use super::*;

use super::cards::metric_tile;

impl IveApp {
    /// 首页左栏上卡：瞄准参数总览 + 一键部位切换。
    pub(super) fn home_aim_overview_card(&self, cx: &mut Context<Self>) -> Div {
        let forced = match self.cfg.switch_mode {
            1 => Some(4),
            2 => Some(0),
            3 => Some(-5),
            _ => None,
        };
        let eff_part = forced.unwrap_or(self.cfg.aim_part);
        let part_label = if forced.is_some() {
            format!("{} · 强制", crate::aim::part_label(eff_part))
        } else {
            crate::aim::part_label(eff_part).to_string()
        };
        let level = self.cfg.speed_level();

        let tiles = div()
            .grid().grid_cols(2).gap_2()
            .child(metric_tile(
                "有效部位",
                format!("{part_label} · 偏移 {}px", self.cfg.offset_x),
                if forced.is_some() { WARN } else { OK },
            ))
            .child(metric_tile(
                "搜索视野",
                format!("{} · 狙 {}%", self.range_label(self.cfg.range_hotkey1), self.cfg.sniper_range),
                ACCENT,
            ))
            .child(metric_tile(
                "拉枪与吸附",
                format!("{level} 档 · 吸附 {}%", self.cfg.aim_adsorb),
                TEXT,
            ))
            .child(metric_tile(
                "死区 / 扰动",
                format!("死区 {}px · 抖动 ±{}px", self.cfg.aim_deadzone, self.cfg.aim_jitter),
                MUTED,
            ));

        let quick_parts = self.pill_grid(
            "home-part-chip",
            4,
            if forced.is_none() { self.cfg.aim_part } else { i32::MIN },
            &[(4, "头部"), (3, "颈部"), (1, "胸部"), (0, "中心")],
            |part, this, cx| this.select_choice("aim_part", part, cx),
            cx,
        );

        let footer = div()
            .flex().flex_row().items_center().justify_between().gap_2().pt_0p5()
            .child(
                div().text_xs().text_color(rgb(DIM)).child(format!(
                    "狙击部位：{} · {}",
                    crate::aim::part_label(self.cfg.sniper_part),
                    if self.cfg.sniper_follow { "跟随主部位" } else { "独立部位" }
                )),
            )
            .child(self.button(
                "home-goto-aim",
                "瞄准调优 →",
                cx.listener(|this, _: &ClickEvent, _w, cx| this.switch_to_page(Page::Aim, cx)),
            ));

        self.group_with_badge(
            "瞄准状态与部位速切",
            Some(part_label),
            if forced.is_some() { WARN } else { ACCENT },
            vec![tiles, quick_parts, footer],
        )
    }

    /// 首页右栏上卡：压枪/叠加/扳机/预测一目了然并支持高频直控。
    pub(super) fn home_combat_overview_card(&self, stacked: bool, cx: &mut Context<Self>) -> Div {
        let trigger_label = match self.cfg.trigger_mode {
            0 => "关闭",
            1 => "连发",
            _ => "单发",
        };
        let predict_label = match self.cfg.predict_mode {
            0 => "关闭",
            1 => "保守",
            2 => "均衡",
            _ => "激进",
        };
        let style_label = match self.cfg.overlay_style {
            1 => "虚线",
            2 => "点线",
            _ => "实线",
        };

        let mini_tiles = div()
            .grid().grid_cols(if stacked { 1 } else { 3 }).gap_2()
            .child(metric_tile(
                "自动扳机",
                format!("{trigger_label} · {}", crate::aim::part_label(self.cfg.trigger_part)),
                if self.cfg.trigger_mode > 0 { OK } else { MUTED },
            ))
            .child(metric_tile(
                "预测与平滑",
                format!("{predict_label} · {}% / {}%", self.cfg.predict_strength, self.cfg.smooth),
                if self.cfg.predict_mode > 0 { ACCENT } else { MUTED },
            ))
            .child(metric_tile(
                "压枪 / 叠加线",
                format!("强度 {} · {style_label} {}px", self.cfg.recoil_strength, self.cfg.overlay_thickness),
                TEXT,
            ));

        let footer = div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_2().pt_0p5()
            .child(
                div().text_xs().text_color(rgb(DIM)).child(format!(
                    "采集窗口：{}",
                    if self.cfg.window_title.trim().is_empty() {
                        "主屏中心"
                    } else {
                        self.cfg.window_title.trim()
                    }
                )),
            )
            .child(
                div().flex().flex_row().items_center().gap_1p5()
                    .child(self.button(
                        "home-goto-combat",
                        "战斗 →",
                        cx.listener(|this, _: &ClickEvent, _w, cx| this.switch_to_page(Page::Combat, cx)),
                    ))
                    .child(self.button(
                        "home-goto-overlay",
                        "叠加伪装 →",
                        cx.listener(|this, _: &ClickEvent, _w, cx| this.switch_to_page(Page::Overlay, cx)),
                    )),
            );

        self.group_with_badge(
            "战斗与叠加快捷总览",
            Some(format!("扳机 {trigger_label} · 压枪 {}", if self.cfg.recoil_enabled { "开" } else { "关" })),
            if self.cfg.trigger_mode > 0 || self.cfg.recoil_enabled { OK } else { MUTED },
            vec![
                self.toggle_row("后坐力压枪", "recoil", self.cfg.recoil_enabled, cx),
                self.toggle_row("叠加透视方框", "overlay", self.cfg.overlay_enabled, cx),
                self.toggle_row("仅绘制锁定目标", "overlay_only_target", self.cfg.overlay_only_target, cx),
                mini_tiles,
                footer,
            ],
        )
    }

    /// 采集推理页右上卡片：置信度阈值 + 可直接点击切换的计算后端矩阵 + GPU 适配器。
    pub(super) fn inference_backend_card(
        &self,
        detection: &crate::backend::Detection,
        backend_label: &str,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let gpu_label = crate::backend::gpu_label(&detection.gpus, self.cfg.gpu_index);
        let gpu_options: Vec<dropdown::SelectOption> = if detection.gpus.is_empty() {
            vec![dropdown::SelectOption::new(0, gpu_label.clone())]
        } else {
            detection
                .gpus
                .iter()
                .enumerate()
                .map(|(i, _)| {
                    dropdown::SelectOption::new(
                        i as i32,
                        crate::backend::gpu_label(&detection.gpus, i as i32),
                    )
                })
                .collect()
        };

        let ort_text = detection
            .ort
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "未探测到 onnxruntime".to_string());

        let mut backend_grid = div().grid().grid_cols(if stacked { 1 } else { 2 }).gap_2();
        for b in &detection.backends {
            let active = b.device == self.cfg.device;
            let device = b.device;
            if b.available {
                let id = SharedString::from(format!("backend-card-{device}"));
                let tile = div()
                    .id(id.clone()).tab_stop(true).focusable()
                    .flex().flex_col().gap_1().p_3().rounded_2xl()
                    .border_1()
                    .border_color(rgb(if active { ACCENT } else { TILE_BORDER }))
                    .bg(rgb(if active { ACCENT_SOFT } else { SOLID }))
                    .cursor_pointer()
                    .hover(|s| s.border_color(rgb(ACCENT)))
                    .focus(|s| s.border_2().border_color(rgb(FOCUS)))
                    .child(
                        div().flex().flex_row().items_center().justify_between().gap_2()
                            .child(
                                div().flex().flex_row().items_center().gap_1p5()
                                    .child(div().size_2().rounded_full().bg(rgb(if active { ACCENT } else { OK })))
                                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child(b.name)),
                            )
                            .when(active, |row| {
                                row.child(
                                    div().px_2().py_0p5().rounded_full().bg(rgb(SOLID))
                                        .text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(ACCENT))
                                        .child("已选用"),
                                )
                            }),
                    )
                    .child(div().text_xs().truncate().text_color(rgb(MUTED)).child(b.detail.clone()));
                backend_grid = backend_grid.child(self.tactile(
                    tile,
                    id,
                    rgba(0x3C_73_70_1E),
                    false,
                    cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.select_choice("device", device, cx);
                    }),
                ));
            } else {
                backend_grid = backend_grid.child(
                    div()
                        .flex().flex_col().gap_1().p_3().rounded_2xl()
                        .bg(rgb(PANEL_ALT)).border_1().border_color(rgb(BORDER))
                        .opacity(0.7)
                        .child(
                            div().flex().flex_row().items_center().gap_1p5()
                                .child(div().size_2().rounded_full().bg(rgb(DIM)))
                                .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(rgb(MUTED)).child(b.name)),
                        )
                        .child(div().text_xs().truncate().text_color(rgb(DIM)).child(format!("不可用 · {}", b.detail))),
                );
            }
        }

        let probe_box = div()
            .flex().flex_col().gap_2().p_3().rounded_2xl()
            .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
            .child(
                div().flex().flex_row().items_center().justify_between().gap_2()
                    .child(div().flex_shrink_0().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(MUTED)).child("计算后端（点击卡片切换）"))
                    .child(div().flex_1().min_w(px(0.0)).truncate().text_right().text_xs().text_color(rgb(DIM)).child(ort_text)),
            )
            .child(backend_grid);

        self.group_with_badge(
            "推理计算与硬件后端",
            Some(backend_label.to_string()),
            ACCENT,
            vec![
                self.slider_row(
                    "置信度阈值",
                    "confidence",
                    self.cfg.confidence,
                    SliderSpec::new(0.05, 0.95, 0.05, 2, ""),
                    false,
                    cx,
                ),
                div().px_3().text_xs().text_color(rgb(DIM)).child("短边 ≤24 像素的小目标自动按 70% 阈值召回，减少漏检。"),
                probe_box,
                self.select_row("GPU 适配器", "gpu", self.cfg.gpu_index, gpu_label, gpu_options, cx),
            ],
        )
    }
}
