use super::*;

use super::cards::{metric_tile, status_pill};

fn pipeline_chip(label: &'static str, value: impl Into<SharedString>, accent: bool) -> Div {
    div()
        .flex().flex_row().items_center().gap_1p5()
        .px_2p5().py_1().rounded_md()
        .bg(rgb(if accent { ACCENT_SOFT } else { PANEL_ALT }))
        .border_1().border_color(rgb(if accent { BORDER_STRONG } else { BORDER }))
        .child(div().text_xs().text_color(rgb(DIM)).child(label))
        .child(
            div().text_xs().font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(if accent { ACCENT } else { TEXT }))
                .child(value.into()),
        )
}

impl IveApp {
    pub(super) fn inference_hero(
        &self,
        capture_badge: Option<&str>,
        fov_badge: Option<&str>,
        backend_name: &str,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let status = self.shared.status();
        let inferring = self.shared.inferring();
        let reloading = self.shared.reloading();

        let (state_text, state_fg, state_bg) = if reloading {
            ("正在重载会话", WARN, WARN_BG)
        } else if status.error.is_some() {
            ("引擎异常", DANGER, DANGER_BG)
        } else if status.running && inferring {
            ("实时推理中", OK, OK_BG)
        } else if status.running {
            ("推理已暂停", MUTED, PANEL_ALT)
        } else {
            ("引擎未启动", MUTED, PANEL_ALT)
        };

        let move_name = crate::config::move_method_label(self.cfg.move_method);
        let cap_name = match self.cfg.capture_method {
            1 => "DXGI",
            2 => "WGC",
            _ => "GDI",
        };

        let header = div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_2()
            .pb_3().border_b_1().border_color(rgb(BORDER))
            .child(
                div().flex().flex_row().flex_wrap().items_center().gap_2()
                    .child(div().w(px(3.0)).h(px(14.0)).rounded_full().bg(rgb(ACCENT)))
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child("推理管线总览"))
                    .child(status_pill(state_text, state_fg, state_bg))
                    .when(!status.model_name.is_empty(), |row| {
                        row.child(
                            div().px_2().py_0p5().rounded_md().bg(rgb(PANEL)).border_1().border_color(rgb(BORDER))
                                .text_xs().text_color(rgb(MUTED)).truncate()
                                .child(format!("模型：{}", status.model_name)),
                        )
                    }),
            )
            .child(if inferring {
                self.stop_button(
                    "infer-hero-toggle",
                    "暂停推理",
                    cx.listener(|this, _: &ClickEvent, _w, cx| this.toggle_bool("infer", cx)),
                )
            } else {
                self.primary_button(
                    "infer-hero-toggle",
                    "开启推理",
                    cx.listener(|this, _: &ClickEvent, _w, cx| this.toggle_bool("infer", cx)),
                )
            });

        let mut summary_strip = div()
            .flex().flex_row().flex_wrap().items_center().gap_1p5()
            .child(pipeline_chip("截屏", cap_name, false))
            .child(pipeline_chip("后端", backend_name.to_string(), true))
            .child(pipeline_chip("移动", move_name, false))
            .child(pipeline_chip("置信度", format!("{:.2}", self.cfg.confidence), false))
            .child(pipeline_chip("倍镜", dropdown::scale_label(self.cfg.capture_scale), false));
        if let Some(cap) = capture_badge {
            summary_strip = summary_strip.child(pipeline_chip("采图", cap.to_string(), true));
        }
        if let Some(fov) = fov_badge {
            summary_strip = summary_strip.child(pipeline_chip("换算", fov.to_string(), false));
        }

        let target_text = format!(
            "{} · #{}",
            status.boxes,
            status.target.map(|t| t.to_string()).unwrap_or_else(|| "-".into())
        );
        let telemetry = div()
            .grid().grid_cols(if stacked { 2 } else { 6 }).gap_2()
            .p_2p5().rounded_lg().bg(rgb(PANEL)).border_1().border_color(rgb(BORDER))
            .child(metric_tile(
                "实时帧率",
                if status.running { format!("{:.1} FPS", status.fps) } else { "—".into() },
                if status.infer_on && status.running { OK } else { MUTED },
            ))
            .child(metric_tile(
                "目标锁定",
                if status.locked { "锁定中" } else { "未锁定" },
                if status.locked { ACCENT } else { MUTED },
            ))
            .child(metric_tile("识别目标", target_text, TEXT))
            .child(metric_tile(
                "输入张量",
                if status.img_size > 0 { format!("{}×{}", status.img_size, status.img_size) } else { "—".into() },
                TEXT,
            ))
            .child(metric_tile(
                "活动设备",
                if status.device.is_empty() { "—".into() } else { status.device.clone() },
                if status.running { OK } else { MUTED },
            ))
            .child(metric_tile(
                "移动被吞",
                status.swallowed.to_string(),
                if status.swallowed > 0 { WARN } else { OK },
            ));

        div()
            .flex().flex_col().gap_3().p_4().rounded_lg()
            .bg(rgb(PANEL_ELEVATED)).border_1().border_color(rgb(BORDER_STRONG)).shadow_md()
            .child(header)
            .child(summary_strip)
            .child(telemetry)
    }

    pub(super) fn backend_probe_panel(&self, detection: &crate::backend::Detection, stacked: bool) -> Div {
        let ort_text = detection
            .ort
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "未探测到 onnxruntime".to_string());

        let mut backend_grid = div().grid().grid_cols(if stacked { 1 } else { 2 }).gap_1p5();
        for b in &detection.backends {
            backend_grid = backend_grid.child(
                div()
                    .flex().flex_row().items_center().justify_between().gap_2()
                    .px_2p5().py_1p5().rounded_md()
                    .bg(rgb(PANEL)).border_1().border_color(rgb(BORDER))
                    .child(
                        div().flex().flex_row().items_center().gap_1p5().flex_shrink_0()
                            .child(div().size_1p5().rounded_full().bg(rgb(if b.available { OK } else { DIM })))
                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(if b.available { TEXT } else { MUTED })).child(b.name)),
                    )
                    .child(div().flex_1().min_w(px(0.0)).truncate().text_right().text_xs().text_color(rgb(DIM)).child(b.detail.clone())),
            );
        }

        let gpu_summary = if detection.gpus.is_empty() {
            "未枚举到 GPU 适配器".to_string()
        } else {
            detection
                .gpus
                .iter()
                .enumerate()
                .map(|(i, n)| format!("GPU{i}: {n}"))
                .collect::<Vec<_>>()
                .join("  |  ")
        };

        div()
            .flex().flex_col().gap_2().p_3().mt_1().rounded_md()
            .bg(rgb(BG)).border_1().border_color(rgb(BORDER))
            .child(
                div().flex().flex_row().items_center().justify_between().gap_2()
                    .child(div().flex_shrink_0().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(MUTED)).child("执行后端探测"))
                    .child(div().flex_1().min_w(px(0.0)).truncate().text_right().text_xs().text_color(rgb(DIM)).child(ort_text)),
            )
            .child(backend_grid)
            .child(div().text_xs().truncate().text_color(rgb(DIM)).child(gpu_summary))
    }
}
