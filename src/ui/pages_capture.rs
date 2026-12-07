use super::*;

impl IveApp {
    /// 采集推理：顶部管线拓扑带 + 抓屏源/计算推理（上）+ FOV 换算/类别过滤（下）。
    pub(super) fn capture_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let detection = crate::backend::cached();
        let backend_label = self.backend_label();
        let (_, classes) = self
            .shared
            .classes
            .lock()
            .map(|filter| (filter.model.clone(), filter.entries.clone()))
            .unwrap_or_default();
        let enabled_classes = classes.iter().filter(|entry| entry.enabled).count();
        let capture_badge = self.capture_badge();

        let banner = self.capture_pipeline_banner(
            &backend_label,
            capture_badge.as_deref(),
            enabled_classes,
            classes.len(),
            stacked,
        );
        let capture_card = self.capture_source_card(capture_badge.as_deref(), stacked, cx);
        let inference_card = self.inference_backend_card(&detection, &backend_label, stacked, cx);
        let fov_card = self.capture_fov_card(cx);
        let class_card = self.class_card(&classes, enabled_classes, stacked, cx);

        let left = vec![capture_card, fov_card];
        let right = vec![inference_card, class_card];
        let columns = self.split_columns(left, right, stacked);

        let content = div().flex().flex_col().gap_5().child(banner).child(columns);
        self.card_page("capture-scroll", content).into_any_element()
    }

    fn capture_pipeline_banner(
        &self,
        backend_label: &str,
        capture_badge: Option<&str>,
        enabled_classes: usize,
        total_classes: usize,
        stacked: bool,
    ) -> Div {
        let cap_short = match self.cfg.capture_method {
            1 => "DXGI",
            2 => "WGC",
            _ => "GDI",
        };
        let class_text = if total_classes == 0 {
            "类别待载".to_string()
        } else {
            format!("类别 {enabled_classes}/{total_classes}")
        };
        let node = |idx: &'static str, text: String, highlight: bool| {
            div()
                .flex().flex_row().items_center().gap_2()
                .px_3().py_1p5().rounded_full()
                .bg(rgb(if highlight { ACCENT_SOFT } else { TILE_BG }))
                .border_1().border_color(rgb(if highlight { BORDER_STRONG } else { TILE_BORDER }))
                .child(
                    div().text_xs().font_weight(FontWeight::BOLD)
                        .text_color(rgb(if highlight { ACCENT } else { DIM }))
                        .child(idx),
                )
                .child(
                    div().text_xs().font_weight(FontWeight::SEMIBOLD).truncate()
                        .text_color(rgb(TEXT))
                        .child(text),
                )
        };
        let arrow = || {
            div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(DIM)).child("→")
        };

        let mut chain = div()
            .flex().flex_row().flex_wrap().items_center().gap_2()
            .child(node(
                "01",
                format!(
                    "{cap_short} · {}",
                    capture_badge.unwrap_or_else(|| "主屏视野")
                ),
                true,
            ))
            .when(!stacked, |r| r.child(arrow()))
            .child(node(
                "02",
                format!("{backend_label} · 置信 {:.2}", self.cfg.confidence),
                false,
            ))
            .when(!stacked, |r| r.child(arrow()))
            .child(node(
                "03",
                format!("FOV {:.0}° · {class_text}", self.cfg.vfov),
                false,
            ));

        if !self.cfg.window_title.trim().is_empty() {
            chain = chain.child(
                div().px_2p5().py_1().rounded_full()
                    .bg(rgb(PANEL_ALT)).border_1().border_color(rgb(TILE_BORDER))
                    .text_xs().truncate().text_color(rgb(MUTED))
                    .child(format!("窗口: {}", self.cfg.window_title.trim())),
            );
        }

        div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_3()
            .px_4().py_3().rounded_3xl()
            .bg(rgb(SOLID)).border_1().border_color(rgb(BORDER)).shadow_sm()
            .child(chain)
            .child(
                div().text_xs().text_color(rgb(DIM)).child(format!(
                    "倍率 {} · 间隔 {} ms",
                    dropdown::scale_label(self.cfg.capture_scale),
                    self.cfg.frame_interval_ms
                )),
            )
    }

    fn capture_source_card(
        &self,
        capture_badge: Option<&str>,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let methods = [
            (0, "GDI 中心", "低开销稳定"),
            (1, "DXGI 桌面", "高帧低延迟"),
            (2, "WGC 窗口", "适配指定窗口"),
        ];
        let mut method_grid = div().grid().grid_cols(if stacked { 1 } else { 3 }).gap_2();
        for (value, title, sub) in methods {
            let active = self.cfg.capture_method == value;
            let id = SharedString::from(format!("cap-method-{value}"));
            let tile = div()
                .id(id.clone()).tab_stop(true).focusable()
                .flex().flex_col().gap_1().p_3().rounded_2xl()
                .border_1()
                .border_color(rgb(if active { ACCENT } else { TILE_BORDER }))
                .bg(rgb(if active { ACCENT_SOFT } else { TILE_BG }))
                .cursor_pointer()
                .hover(|s| s.border_color(rgb(ACCENT)))
                .focus(|s| s.border_2().border_color(rgb(FOCUS)))
                .child(
                    div().flex().flex_row().items_center().justify_between().gap_1()
                        .child(
                            div().text_xs().font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if active { ACCENT } else { TEXT })).child(title),
                        )
                        .child(div().size_2().rounded_full().bg(rgb(if active { ACCENT } else { BORDER_STRONG }))),
                )
                .child(div().text_xs().text_color(rgb(MUTED)).child(sub));
            method_grid = method_grid.child(self.tactile(
                tile,
                id,
                rgba(0x3C_73_70_1E),
                false,
                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.select_choice("capture_method", value, cx);
                }),
            ));
        }

        let current_scale = dropdown::scale_value(self.cfg.capture_scale);
        let scale_grid = self.pill_grid(
            "cap-scale",
            if stacked { 3 } else { 6 },
            current_scale,
            &[(10, "1.0x"), (15, "1.5x"), (20, "2.0x"), (30, "3.0x"), (40, "4.0x"), (60, "6.0x")],
            |id_val, this, cx| this.select_choice("capture_scale", id_val, cx),
            cx,
        );

        let scale_block = div()
            .flex().flex_col().gap_2().px_3().py_2().rounded_2xl()
            .bg(rgb(SOLID)).border_1().border_color(rgb(TILE_BORDER))
            .child(
                div().flex().flex_row().items_center().justify_between().gap_2()
                    .child(div().text_sm().text_color(rgb(MUTED)).child("捕获倍率"))
                    .child(
                        div().text_xs().font_weight(FontWeight::MEDIUM).text_color(rgb(ACCENT))
                            .child(capture_badge.unwrap_or("按模型自动换算").to_string()),
                    ),
            )
            .child(scale_grid);

        self.group_with_badge(
            "屏幕采集与采样节奏",
            capture_badge.map(str::to_string),
            ACCENT,
            vec![
                method_grid,
                self.text_field("采集窗口标题", "window_title", &self.cfg.window_title, "留空 = 主屏中心", cx),
                scale_block,
                self.slider_row("帧间隔上限", "frame", self.cfg.frame_interval_ms as f32, SliderSpec::integer(0, 100, " ms"), false, cx),
                self.slider_row("线程延时", "loop_delay", self.cfg.loop_delay_ms as f32, SliderSpec::integer(0, 100, " ms"), false, cx),
            ],
        )
    }

    fn capture_fov_card(&self, cx: &mut Context<Self>) -> Div {
        let vfov_spec = SliderSpec::new(20.0, 170.0, 1.0, 1, "°");
        let overview = div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_2()
            .px_3p5().py_2p5().rounded_2xl()
            .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(ACCENT)).child(self.fov_badge()))
            .child(div().text_xs().text_color(rgb(MUTED)).child(format!("移动速率 X {} · Y {}", self.cfg.speed_x, self.cfg.speed_y)));

        self.group_with_badge(
            "FOV 换算与鼠标速率",
            Some(format!("{:.1}°", self.cfg.vfov)),
            ACCENT,
            vec![
                overview,
                self.quick_number_row(
                    "常用垂直 FOV",
                    "vfov",
                    vfov_spec,
                    self.cfg.vfov,
                    &[(74.0, "74°"), (90.0, "90°"), (103.0, "103°"), (110.0, "110°")],
                    cx,
                ),
                self.slider_row("垂直 FOV", "vfov", self.cfg.vfov, vfov_spec, false, cx),
                self.slider_row("水平速度", "speed_x", self.cfg.speed_x as f32, SliderSpec::new(50.0, 8000.0, 10.0, 0, ""), false, cx),
                self.slider_row("垂直速度", "speed_y", self.cfg.speed_y as f32, SliderSpec::new(50.0, 8000.0, 10.0, 0, ""), false, cx),
            ],
        )
    }
}
