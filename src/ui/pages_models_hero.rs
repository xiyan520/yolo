use super::*;

use super::cards::{metric_tile, status_pill};

fn spec_cell(label: &'static str, value: impl Into<SharedString>, highlight: bool) -> Div {
    div()
        .flex().flex_col().gap_0p5().px_2p5().py_2().rounded_md()
        .bg(rgb(PANEL_ALT)).border_1().border_color(rgb(BORDER))
        .child(div().text_xs().text_color(rgb(DIM)).child(label))
        .child(
            div().text_xs().font_weight(FontWeight::SEMIBOLD).truncate()
                .text_color(rgb(if highlight { ACCENT } else { TEXT }))
                .child(value.into()),
        )
}

fn param_pill(text: impl Into<SharedString>) -> Div {
    div()
        .px_2().py_0p5().rounded_md().bg(rgb(PANEL))
        .border_1().border_color(rgb(BORDER))
        .text_xs().text_color(rgb(TEXT)).child(text.into())
}

impl IveApp {
    pub(super) fn model_spotlight(
        &self,
        active: Option<&ModelEntry>,
        dir: &std::path::Path,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let status = self.shared.status();
        let reloading = self.shared.reloading();

        let (state_text, state_fg, state_bg) = match active {
            None => ("未激活模型", MUTED, PANEL_ALT),
            Some(_) if reloading => ("正在切换重载", WARN, WARN_BG),
            Some(_) if status.error.is_some() => ("加载异常", DANGER, DANGER_BG),
            Some(_) if status.running => ("引擎已加载", OK, OK_BG),
            Some(_) => ("已设为默认", ACCENT, ACCENT_SOFT),
        };

        let header = div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_2()
            .pb_3().border_b_1().border_color(rgb(BORDER))
            .child(
                div().flex().flex_row().items_center().gap_2()
                    .child(div().w(px(3.0)).h(px(14.0)).rounded_full().bg(rgb(ACCENT)))
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child("当前激活模型"))
                    .child(status_pill(state_text, state_fg, state_bg)),
            )
            .when_some(active, |row, entry| {
                let id = entry.id.clone();
                row.child(self.button(
                    "spotlight-edit-model",
                    "编辑模型参数",
                    cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.open_model_editor(id.clone(), cx);
                    }),
                ))
            });

        let left = match active {
            Some(entry) => {
                let spec_grid = div()
                    .grid().grid_cols(if stacked { 2 } else { 4 }).gap_2()
                    .child(spec_cell("模型架构", entry.kind_label(), true))
                    .child(spec_cell("推理尺寸", entry.size_label(), false))
                    .child(spec_cell("类别规模", entry.classes_label(), false))
                    .child(spec_cell(
                        "输出 · 体积",
                        format!("{} · {}", entry.output_format.label(), entry.file_size_label()),
                        false,
                    ));

                let params_bar = match entry.params.as_ref() {
                    Some(p) => div()
                        .flex().flex_row().flex_wrap().items_center().gap_1p5()
                        .px_2p5().py_2().rounded_md().bg(rgb(OK_BG)).border_1().border_color(rgb(BORDER))
                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(OK)).mr_1().child("专属参数已绑定"))
                        .child(param_pill(format!("置信 {:.2}", p.confidence)))
                        .child(param_pill(format!("视野 {:.1}x", p.capture_scale)))
                        .child(param_pill(format!("部位 {}", crate::aim::part_label(p.aim_part))))
                        .child(param_pill(format!("死区 {}px", p.aim_deadzone))),
                    None => div()
                        .flex().flex_row().flex_wrap().items_center().gap_2()
                        .px_2p5().py_2().rounded_md().bg(rgb(PANEL)).border_1().border_color(rgb(BORDER))
                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(MUTED)).child("沿用全局配置"))
                        .child(div().text_xs().text_color(rgb(DIM)).child("尚未保存专属参数，可在右上角「编辑模型参数」中独立配置")),
                };

                let mut col = div()
                    .flex().flex_col().flex_1().min_w(px(0.0)).gap_3()
                    .child(
                        div().flex().flex_col().gap_1()
                            .child(
                                div().flex().flex_row().items_center().gap_2()
                                    .child(div().text_xl().font_weight(FontWeight::BOLD).truncate().text_color(rgb(TEXT)).child(entry.name.clone()))
                                    .child(
                                        div().px_2().py_0p5().rounded_md().bg(rgb(ACCENT_SOFT))
                                            .text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(ACCENT)).child("ONNX"),
                                    ),
                            )
                            .child(
                                div().text_xs().truncate().text_color(rgb(MUTED))
                                    .child(format!("文件：{} · ID：{}", entry.file_name(), entry.id)),
                            ),
                    );
                if !entry.description.is_empty() {
                    col = col.child(div().text_xs().truncate().text_color(rgb(DIM)).child(entry.description.clone()));
                }
                col.child(spec_grid).child(params_bar)
            }
            None => div()
                .flex().flex_col().flex_1().min_w(px(0.0)).justify_center().gap_2().py_2()
                .child(div().text_lg().font_weight(FontWeight::BOLD).text_color(rgb(TEXT)).child("尚未选择默认模型"))
                .child(div().text_xs().text_color(rgb(MUTED)).child("请从下方模型列表中点击「切换模型」，或点击「导入模型」添加本地 ONNX 模型文件")),
        };

        let telemetry_box = div()
            .flex().flex_col().gap_2().p_3().rounded_lg()
            .bg(rgb(PANEL)).border_1().border_color(rgb(BORDER)).flex_shrink_0()
            .map(|b| if stacked { b.w_full() } else { b.w(px(312.0)) })
            .child(
                div().flex().flex_row().items_center().justify_between().gap_2()
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(MUTED)).child("引擎实时遥测"))
                    .child(
                        div().text_xs().truncate().text_color(rgb(DIM))
                            .child(if status.model_format.is_empty() { "等待会话探测".to_string() } else { status.model_format.clone() }),
                    ),
            )
            .child(
                div().grid().grid_cols(2).gap_2()
                    .child(metric_tile("推理设备", if status.device.is_empty() { "—".into() } else { status.device.clone() }, if status.running { OK } else { MUTED }))
                    .child(metric_tile("实时帧率", if status.running { format!("{:.0} FPS", status.fps) } else { "—".into() }, ACCENT))
                    .child(metric_tile("启用类别", format!("{}/{}", status.class_enabled, status.class_total), TEXT))
                    .child(metric_tile("识别目标", format!("{} 框", status.boxes), if status.boxes > 0 { OK } else { TEXT })),
            );

        let body = div()
            .flex().gap_4()
            .map(|d| if stacked { d.flex_col() } else { d.flex_row().justify_between() })
            .child(left)
            .child(telemetry_box);

        let footer_strip = div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_2()
            .pt_2().border_t_1().border_color(rgb(BORDER))
            .child(div().text_xs().truncate().text_color(rgb(DIM)).child(format!("模型目录：{}", dir.display())))
            .when_some(active.filter(|e| !e.output_shape.is_empty()), |row, entry| {
                row.child(div().text_xs().text_color(rgb(MUTED)).child(format!("静态探测：{}", entry.output_shape)))
            });

        div()
            .flex().flex_col().gap_3().p_5().rounded_3xl()
            .bg(rgb(PANEL_ELEVATED)).border_1().border_color(rgb(BORDER_STRONG)).shadow_md()
            .child(header).child(body).child(footer_strip)
    }
}
