use super::*;

use super::cards::status_pill;

fn modal_row(label: &'static str, ctrl: impl IntoElement) -> Div {
    div()
        .flex().flex_row().items_center().justify_between().gap_3()
        .px_2p5().py_1().rounded_xl().hover(|s| s.bg(rgba(0xE4_EF_EB_45)))
        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(rgb(MUTED)).child(label))
        .child(ctrl)
}

fn section_card(title: &'static str, rows: Vec<Div>) -> Div {
    div()
        .flex().flex_col().gap_1p5().p_4().rounded_3xl()
        .bg(rgb(PANEL_ELEVATED)).border_1().border_color(rgb(BORDER)).shadow_sm()
        .child(
            div().flex().flex_row().items_center().gap_2().pb_1p5().mb_0p5()
                .border_b_1().border_color(rgb(BORDER))
                .child(div().w(px(3.0)).h(px(13.0)).rounded_full().bg(rgb(ACCENT)))
                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child(title)),
        )
        .children(rows)
}

impl IveApp {
    pub(super) fn render_model_modal(&self, phase: f32, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(ed) = &self.model_editor else {
            return div().into_any_element();
        };

        let kind_index = model_modal::MODAL_KINDS
            .iter()
            .position(|k| *k == ed.model_type)
            .unwrap_or(0) as i32;
        let kind_options: Vec<dropdown::SelectOption> = model_modal::MODAL_KINDS
            .iter()
            .enumerate()
            .map(|(i, k)| dropdown::SelectOption::new(i as i32, k.label()))
            .collect();
        let format_index = crate::models::OutputFormat::OPTIONS
            .iter()
            .position(|f| *f == ed.output_format)
            .unwrap_or(0) as i32;
        let format_options: Vec<dropdown::SelectOption> = crate::models::OutputFormat::OPTIONS
            .iter()
            .enumerate()
            .map(|(i, f)| dropdown::SelectOption::new(i as i32, f.label()))
            .collect();

        let source_badge = if ed.dirty {
            ("有未保存修改", WARN, WARN_BG)
        } else if ed.has_saved_params {
            ("专属参数", OK, OK_BG)
        } else {
            ("沿用全局", MUTED, PANEL_ALT)
        };

        let editing_remark = self.editing == Some("modal_description");
        let remark_focus = self.focus_for("modal_description", cx);
        let remark_click_focus = remark_focus.clone();
        let remark_empty = ed.description.is_empty();
        let remark_input = div()
            .id("modal-remark-input").relative()
            .tab_stop(true).focusable().track_focus(&remark_focus)
            .flex_1().min_w(px(0.0)).h(px(34.0)).px_3().rounded_full()
            .flex().flex_row().items_center().justify_between().gap_2()
            .border_1()
            .border_color(rgb(if editing_remark { FOCUS } else { BORDER_STRONG }))
            .bg(rgb(if editing_remark { GLINT } else { TILE_BG }))
            .cursor_pointer()
            .focus(|s| s.border_2().border_color(rgb(FOCUS)))
            .hover(|s| s.border_color(rgb(ACCENT)).bg(rgb(SOLID)))
            .child(self.input_focus_feedback("modal-remark-focus".into(), remark_focus.clone(), rgb(FOCUS)))
            .child(
                div().flex().flex_row().items_center().gap_1().flex_1().min_w(px(0.0))
                    .child(
                        div().text_sm().truncate()
                            .text_color(rgb(if remark_empty && !editing_remark { DIM } else { TEXT }))
                            .child(if remark_empty && !editing_remark {
                                "输入模型备注（留空显示原模型名称 · 支持 Ctrl+V 粘贴）".to_string()
                            } else {
                                ed.description.clone()
                            }),
                    )
                    .when(editing_remark, |row| {
                        row.child(div().w(px(2.0)).h(px(15.0)).rounded_full().bg(rgb(FOCUS)))
                    }),
            )
            .child(
                div().text_xs().flex_shrink_0().text_color(rgb(DIM))
                    .child(format!("{}/40", ed.description.chars().count())),
            )
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |this, _: &gpui::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                window.focus(&remark_click_focus);
                if this.editing == Some("modal_description") {
                    return;
                }
                this.editing = Some("modal_description");
                this.discard_armed = false;
                cx.notify();
            }))
            .on_mouse_down_out(cx.listener(|this, _: &gpui::MouseDownEvent, _window, cx| {
                if this.editing == Some("modal_description") {
                    this.editing = None;
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _w, cx| {
                this.modal_remark_key(event, cx);
            }));

        let remark_bar = div()
            .flex().flex_row().items_center().justify_between().gap_3()
            .p_3().rounded_2xl().bg(rgb(PANEL_ELEVATED)).border_1().border_color(rgb(BORDER))
            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(MUTED)).flex_shrink_0().child("模型备注"))
            .child(remark_input)
            .when(!remark_empty && !ed.saving, |row| {
                row.child(self.button(
                    "modal-clear-remark",
                    "清空",
                    cx.listener(|this, _: &ClickEvent, _w, cx| this.clear_modal_remark(cx)),
                ))
            });

        let left_col = section_card(
            "模型结构与推理",
            vec![
                modal_row("模型架构", self.select_control(
                    "modal_kind", kind_index, ed.model_type.label(), kind_options, 168.0, true, cx,
                )),
                modal_row("输出格式", self.select_control(
                    "modal_format", format_index, ed.output_format.label(), format_options, 168.0, true, cx,
                )),
                modal_row("捕获倍率", self.select_control(
                    "modal_capture_scale",
                    dropdown::scale_value(ed.params.capture_scale),
                    dropdown::scale_label(ed.params.capture_scale),
                    dropdown::scale_options(),
                    168.0,
                    true,
                    cx,
                )),
                self.slider_row(
                    "置信度", "confidence", ed.params.confidence,
                    SliderSpec::new(0.05, 0.95, 0.05, 2, ""), true, cx,
                ),
            ],
        );

        let right_col = section_card(
            "专属瞄准参数",
            vec![
                modal_row("瞄准部位", self.select_control(
                    "aim_part", ed.params.aim_part, dropdown::part_value_label(ed.params.aim_part),
                    dropdown::part_options(), 168.0, true, cx,
                )),
                modal_row("狙击部位", self.select_control(
                    "sniper_part", ed.params.sniper_part, dropdown::part_value_label(ed.params.sniper_part),
                    dropdown::part_options(), 168.0, true, cx,
                )),
                modal_row("扳机部位", self.select_control(
                    "trigger_part", ed.params.trigger_part, dropdown::part_value_label(ed.params.trigger_part),
                    dropdown::part_options(), 168.0, true, cx,
                )),
                self.slider_row("瞄准死区", "deadzone", ed.params.aim_deadzone as f32, SliderSpec::integer(0, 32, " px"), true, cx),
                self.slider_row(
                    "最大步长", "max_step", ed.params.aim_max_step as f32,
                    SliderSpec::new(0.0, 400.0, 10.0, 0, " px").with_zero_label("不限"), true, cx,
                ),
            ],
        );

        let body = div()
            .id("model-modal-body")
            .flex().flex_col().gap_3().overflow_y_scroll().max_h(px(520.0)).p_5()
            .child(remark_bar)
            .child(div().grid().grid_cols(2).gap_4().items_start().child(left_col).child(right_col));

        let discard_banner = self.discard_armed.then(|| {
            div()
                .flex().flex_row().items_center().justify_between().gap_3()
                .mx_5().mb_3().px_3p5().py_2().rounded_2xl()
                .bg(rgb(WARN_BG)).border_1().border_color(rgba(0x8A_61_1C_66))
                .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(rgb(WARN)).child("当前修改尚未保存，确定放弃更改吗？"))
                .child(
                    div().flex().flex_row().items_center().gap_1p5()
                        .child(self.button("modal-keep-editing", "继续编辑", cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.discard_armed = false;
                            cx.notify();
                        })))
                        .child(self.stop_button("modal-confirm-discard", "放弃更改", cx.listener(|this, _: &ClickEvent, _w, cx| {
                            this.force_close_model_editor(cx);
                        }))),
                )
        });

        let cancel = self.button("modal-cancel", "取消", cx.listener(|this, _: &ClickEvent, _w, cx| this.close_model_editor(cx)));
        let save = self.primary_button(
            "modal-save",
            if ed.saving { "正在校验保存…" } else { "保存参数" },
            cx.listener(|this, _: &ClickEvent, _w, cx| this.save_model_editor(cx)),
        );
        let footer = div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_2().px_5().py_3p5()
            .rounded_b(px(23.0)).bg(rgb(SIDEBAR)).border_t_1().border_color(rgb(BORDER))
            .child(
                div().flex().flex_row().items_center().gap_1p5()
                    .child(self.button("modal-sync-global", "从全局同步", cx.listener(|this, _: &ClickEvent, _w, cx| this.sync_modal_from_global(cx))))
                    .when(ed.dirty && !ed.saving, |row| {
                        row.child(self.button("modal-revert", "撤销修改", cx.listener(|this, _: &ClickEvent, _w, cx| this.revert_model_editor(cx))))
                    }),
            )
            .child(
                div().flex().flex_row().items_center().gap_2()
                    .when(ed.saving, |row| row.child(self.loading_dot()))
                    .child(if ed.saving { cancel.opacity(0.6) } else { cancel })
                    .child(if ed.saving { save.opacity(0.6) } else { save }),
            );

        let scene_hex = self.scene_color();
        let (hdr_fg, hdr_sub, hdr_badge_bg, hdr_border) = super::theme::hero_palette(scene_hex);
        let dialog = div()
            .id("model-modal-card")
            .track_focus(&self.modal_focus)
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| this.sync_slider_drag(event, cx)))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _w, cx| {
                if event.keystroke.modifiers.control && matches!(event.keystroke.key.as_str(), "s" | "enter") {
                    this.save_model_editor(cx);
                    cx.stop_propagation();
                }
            }))
            .flex().flex_col().w(px(700.0)).max_w(px(760.0)).rounded_3xl()
            .bg(rgb(CANVAS)).border_1().border_color(rgba(0xE4_EF_EB_44)).shadow_lg()
            .child(
                div().flex().flex_col().gap_1().px_5().py_4().rounded_t(px(23.0))
                    .bg(rgb(scene_hex)).border_b_1().border_color(hdr_border)
                    .child(
                        div().flex().flex_row().items_center().justify_between().gap_2()
                            .child(
                                div().flex().flex_row().items_center().gap_2().min_w(px(0.0))
                                    .child(div().text_lg().font_weight(FontWeight::BOLD).truncate().text_color(rgb(hdr_fg)).child(ed.display_title().to_string()))
                                    .child(
                                        div().flex_shrink_0().px_2().py_0p5().rounded_full()
                                            .bg(hdr_badge_bg).border_1().border_color(hdr_border)
                                            .text_xs().text_color(rgb(hdr_fg))
                                            .child(if ed.is_encrypted { ".mbonx" } else { ".onnx" }),
                                    ),
                            )
                            .child(status_pill(source_badge.0, source_badge.1, source_badge.2)),
                    )
                    .child(
                        div().text_xs().truncate().text_color(hdr_sub)
                            .child(format!("原名：{} · {} · {}", ed.name, ed.file_name, if ed.probed_shape.is_empty() { "待探测" } else { &ed.probed_shape })),
                    ),
            )
            .child(body)
            .when_some(ed.error.as_ref(), |card, err| {
                card.child(
                    div().mx_5().mb_2p5().px_3().py_2().rounded_xl().bg(rgb(DANGER_BG)).border_1().border_color(rgb(DANGER))
                        .text_xs().text_color(rgb(DANGER)).child(err.clone()),
                )
            })
            .when_some(discard_banner, |card, banner| card.child(banner))
            .child(footer);

        div()
            .id("model-modal-backdrop")
            .occlude()
            .absolute().top_0().left_0().right_0().bottom_0()
            .flex().items_center().justify_center().p_6()
            .bg(gpui::Rgba { a: phase * 0.72, ..rgb(0x09_13_16) })
            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| this.close_model_editor(cx)))
            .child(self.modal_offset(dialog, phase))
            .into_any_element()
    }
}
