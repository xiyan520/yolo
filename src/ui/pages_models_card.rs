use super::*;

impl IveApp {
    /// 纯净的模型管理卡片：不展示任何运行状态或首页遥测，仅呈现备注/名称、静态规格与快捷操作。
    pub(super) fn model_card(&self, entry: &ModelEntry, current: &str, cx: &mut Context<Self>) -> Div {
        let is_current = entry.id == *current;
        let confirming = matches!(&self.pending, Some(Pending::Delete(p)) if *p == entry.id);
        let (id_use, id_remove, id_edit) = (entry.id.clone(), entry.id.clone(), entry.id.clone());
        let has_remark = !entry.description.trim().is_empty();

        let meta_line = if has_remark {
            format!(
                "{} · {} · {} · {} · {}",
                entry.name,
                entry.kind_label(),
                entry.size_label(),
                entry.classes_label(),
                entry.file_size_label()
            )
        } else {
            format!(
                "{} · {} · {} · {}",
                entry.kind_label(),
                entry.size_label(),
                entry.classes_label(),
                entry.file_size_label()
            )
        };

        let param_line = match &entry.params {
            Some(p) => format!(
                "专属参数 · 置信 {:.2} · {} · {} · 死区 {}px",
                p.confidence,
                dropdown::scale_label(p.capture_scale),
                crate::aim::part_label(p.aim_part),
                p.aim_deadzone
            ),
            None => "沿用全局参数配置".to_string(),
        };

        let footer = if confirming {
            div()
                .flex().flex_row().items_center().justify_between().gap_2()
                .px_3().py_2().rounded_2xl().bg(rgb(DANGER_BG)).border_1().border_color(rgba(0xA4_47_3F_55))
                .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(rgb(DANGER)).child("确定移除该模型？"))
                .child(
                    div().flex().flex_row().items_center().gap_1p5()
                        .child(self.button(
                            format!("model-cancel-del-{}", entry.id),
                            "取消",
                            cx.listener(|this, _: &ClickEvent, _w, cx| {
                                this.pending = None;
                                cx.notify();
                            }),
                        ))
                        .child(self.stop_button(
                            format!("model-confirm-del-{}", entry.id),
                            "确认删除",
                            cx.listener(move |this, _: &ClickEvent, _w, cx| this.remove_model(id_remove.clone(), cx)),
                        )),
                )
        } else {
            div()
                .flex().flex_row().items_center().justify_between().gap_2()
                .child(
                    div().text_xs().truncate()
                        .text_color(rgb(if entry.params.is_some() { ACCENT } else { DIM }))
                        .child(param_line),
                )
                .child(
                    div().flex().flex_row().items_center().gap_1p5().flex_shrink_0()
                        .child(self.button(
                            format!("model-edit-{}", entry.id),
                            "编辑",
                            cx.listener(move |this, event: &ClickEvent, window, cx| {
                                this.open_model_editor(id_edit.clone(), event.position(), window, cx);
                            }),
                        ))
                        .child(
                            self.button(
                                format!("model-delete-{}", entry.id),
                                "删除",
                                cx.listener(move |this, _: &ClickEvent, _w, cx| this.remove_model(id_remove.clone(), cx)),
                            )
                            .text_color(rgb(DANGER)),
                        ),
                )
        };

        div()
            .flex().flex_col().justify_between().gap_3().p_4().rounded_3xl()
            .bg(rgb(if is_current { SELECTED } else { PANEL_ELEVATED }))
            .border_1().border_color(rgb(if is_current { BORDER_STRONG } else { BORDER }))
            .shadow_sm()
            .hover(|s| s.border_color(rgb(BORDER_STRONG)))
            .child(
                div().flex().flex_row().items_start().justify_between().gap_3()
                    .child(
                        div().flex().flex_col().flex_1().min_w(px(0.0)).gap_1()
                            .child(
                                div().text_base().font_weight(FontWeight::BOLD).truncate()
                                    .text_color(rgb(TEXT)).child(entry.display_title().to_string()),
                            )
                            .child(
                                div().text_xs().truncate().text_color(rgb(MUTED)).child(meta_line),
                            ),
                    )
                    .child(if is_current {
                        div()
                            .px_2p5().py_1().rounded_full()
                            .bg(rgb(ACCENT_SOFT)).border_1().border_color(rgb(BORDER_STRONG))
                            .text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(ACCENT))
                            .child("✓ 已选用")
                            .into_any_element()
                    } else {
                        self.primary_button(
                            format!("model-use-{}", entry.id),
                            "使用",
                            cx.listener(move |this, _: &ClickEvent, _w, cx| this.use_model(id_use.clone(), cx)),
                        )
                        .into_any_element()
                    }),
            )
            .child(footer)
    }
}
