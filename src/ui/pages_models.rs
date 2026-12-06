use super::*;

use crate::models::format_bytes;

impl IveApp {
    pub(super) fn models_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let entries =
            with_store(&self.shared, |store| store.entries().to_vec()).unwrap_or_default();
        let current = self.cfg.current_model.clone();
        let total_bytes: u64 = entries.iter().map(|e| e.file_bytes).sum();

        let actions = if self.job_active() {
            div()
                .flex().flex_row().items_center().gap_2()
                .px_3().py_1p5().rounded_full()
                .bg(rgb(PANEL_ALT)).border_1().border_color(rgb(BORDER))
                .child(super::widgets::loading_dot("models-job"))
                .child(div().text_sm().text_color(rgb(MUTED)).child("正在处理…"))
                .into_any_element()
        } else {
            div().flex().flex_row().flex_wrap().items_center().gap_2()
                .child(self.primary_button(
                    "models-add",
                    "＋ 添加模型",
                    cx.listener(|this, _: &ClickEvent, _w, cx| this.add_model(cx)),
                ))
                .child(self.button(
                    "models-import-folder",
                    "导入文件夹",
                    cx.listener(|this, _: &ClickEvent, _w, cx| this.import_folder(cx)),
                ))
                .child(self.button(
                    "models-scan-presets",
                    "扫描内置",
                    cx.listener(|this, _: &ClickEvent, _w, cx| this.import_presets(cx)),
                ))
                .child(self.button(
                    "models-scan-orphans",
                    "扫描导入",
                    cx.listener(|this, _: &ClickEvent, _w, cx| this.import_orphans(cx)),
                ))
                .into_any_element()
        };

        let toolbar = div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_3()
            .child(actions)
            .child(
                div().px_3().py_1().rounded_full().bg(rgb(PANEL)).border_1().border_color(rgb(BORDER))
                    .text_xs().text_color(rgb(MUTED))
                    .child(format!("共 {} 个模型 · {}", entries.len(), format_bytes(total_bytes))),
            );

        let list = if entries.is_empty() {
            div().p_8().rounded_lg().bg(rgb(PANEL)).border_1().border_color(rgb(BORDER)).shadow_sm()
                .flex().flex_col().items_center().gap_2()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child("模型库为空"))
                .child(div().text_xs().text_color(rgb(MUTED)).child("点击上方「＋ 添加模型」或「扫描内置」导入 .onnx / .mbonx 模型"))
        } else {
            let header = div()
                .flex().flex_row().items_center().justify_between().gap_4()
                .px_4().py_2p5().bg(rgb(PANEL_ALT)).border_b_1().border_color(rgb(BORDER))
                .text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(MUTED))
                .child(div().flex_1().min_w(px(0.0)).child("模型名称与配置"))
                .when(!stacked, |row| {
                    row.child(
                        div().flex().flex_row().items_center().gap_2().flex_shrink_0()
                            .child(div().w(px(62.0)).text_center().child("架构"))
                            .child(div().w(px(72.0)).text_center().child("输入尺寸"))
                            .child(div().w(px(54.0)).text_center().child("类别"))
                            .child(div().w(px(110.0)).text_center().child("输出张量"))
                            .child(div().w(px(90.0)).text_center().child("参数状态"))
                            .child(div().w(px(66.0)).text_right().child("体积")),
                    )
                })
                .child(div().w(px(if stacked { 160.0 } else { 196.0 })).text_right().flex_shrink_0().child("操作"));

            div()
                .flex().flex_col().rounded_3xl().overflow_hidden()
                .bg(rgb(PANEL)).border_1().border_color(rgb(BORDER)).shadow_sm()
                .child(header)
                .children(entries.iter().enumerate().map(|(idx, entry)| {
                    self.model_row(entry, idx, &current, stacked, cx)
                }))
        };

        let content = div().flex().flex_col().gap_6().child(toolbar).child(list);
        self.card_page("models-scroll", content).into_any_element()
    }

    fn model_row(
        &self,
        entry: &ModelEntry,
        index: usize,
        current: &str,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_current = entry.id == *current;
        let confirming_delete = matches!(&self.pending, Some(Pending::Delete(p)) if *p == entry.id);
        let (id_use, id_remove, id_edit) = (entry.id.clone(), entry.id.clone(), entry.id.clone());

        let subtitle = {
            let mut parts = Vec::new();
            if let Some(p) = &entry.params {
                parts.push(format!(
                    "置信 {:.2} · 倍率 {:.1}x · 部位 {}",
                    p.confidence, p.capture_scale, p.aim_part
                ));
            } else if !entry.description.is_empty() {
                parts.push(entry.description.clone());
            }
            parts.push(entry.file_name());
            if !entry.modified.is_empty() {
                parts.push(entry.modified.clone());
            }
            parts.join(" · ")
        };

        let spec_cell = |width: f32, text: String, color: u32, align_right: bool| {
            div()
                .w(px(width)).flex_shrink_0().truncate()
                .when(align_right, |d| d.text_right())
                .when(!align_right, |d| d.text_center())
                .text_xs().text_color(rgb(color)).child(text)
        };
        let shape_text = if entry.output_shape.is_empty() { "—".to_string() } else { entry.output_shape.clone() };
        let param_state = if entry.params.is_some() {
            ("已配置", OK)
        } else {
            (entry.output_format.label(), MUTED)
        };

        let specs = if stacked {
            div()
                .flex().flex_row().flex_wrap().gap_2()
                .child(div().px_2().py_0p5().rounded_md().bg(rgb(BG)).text_xs().text_color(rgb(TEXT)).child(entry.kind_label()))
                .child(div().px_2().py_0p5().rounded_md().bg(rgb(BG)).text_xs().text_color(rgb(MUTED)).child(entry.size_label()))
                .child(div().px_2().py_0p5().rounded_md().bg(rgb(BG)).text_xs().text_color(rgb(MUTED)).child(entry.classes_label()))
                .child(div().px_2().py_0p5().rounded_md().bg(rgb(BG)).text_xs().text_color(rgb(ACCENT)).child(shape_text.clone()))
                .child(div().px_2().py_0p5().rounded_md().bg(rgb(BG)).text_xs().text_color(rgb(param_state.1)).child(param_state.0))
                .child(div().px_2().py_0p5().rounded_md().bg(rgb(BG)).text_xs().text_color(rgb(TEXT)).child(entry.file_size_label()))
        } else {
            div()
                .flex().flex_row().items_center().gap_2().flex_shrink_0()
                .child(spec_cell(62.0, entry.kind_label(), TEXT, false))
                .child(spec_cell(72.0, entry.size_label(), MUTED, false))
                .child(spec_cell(54.0, entry.classes_label(), MUTED, false))
                .child(spec_cell(110.0, shape_text, ACCENT, false))
                .child(spec_cell(90.0, param_state.0.to_string(), param_state.1, false))
                .child(spec_cell(66.0, entry.file_size_label(), TEXT, true))
        };

        let actions = div()
            .flex().flex_row().items_center().justify_end().gap_1p5()
            .w(px(if stacked { 160.0 } else { 196.0 })).flex_shrink_0()
            .child(if is_current {
                div().px_2p5().py_1().rounded_md().bg(rgb(OK_BG)).border_1().border_color(rgb(OK))
                    .text_color(rgb(OK)).text_xs().font_weight(FontWeight::SEMIBOLD).child("使用中")
                    .into_any_element()
            } else {
                self.primary_button(
                    format!("model-use-{}", entry.id),
                    "使用",
                    cx.listener(move |this, _: &ClickEvent, _w, cx| this.use_model(id_use.clone(), cx)),
                )
                .into_any_element()
            })
            .child(self.button(
                format!("model-edit-{}", entry.id),
                "编辑",
                cx.listener(move |this, _: &ClickEvent, _w, cx| this.open_model_editor(id_edit.clone(), cx)),
            ))
            .child(
                self.button(
                    format!("model-delete-{}", entry.id),
                    if confirming_delete { "确认" } else { "删除" },
                    cx.listener(move |this, _: &ClickEvent, _w, cx| this.remove_model(id_remove.clone(), cx)),
                )
                .text_color(rgb(if confirming_delete { DANGER } else { MUTED })),
            );

        let identity = div()
            .flex().flex_col().flex_1().min_w(px(0.0)).gap_1()
            .child(
                div().flex().flex_row().items_center().gap_2().min_w(px(0.0))
                    .child(div().size_2().rounded_full().flex_shrink_0().bg(rgb(if is_current { OK } else { DIM })))
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_sm().truncate().text_color(rgb(TEXT)).child(entry.name.clone()))
                    .child(div().flex_shrink_0().px_1p5().py_0p5().rounded_sm().bg(rgb(BG)).text_xs().text_color(rgb(MUTED)).child(entry.id.clone())),
            )
            .child(div().text_xs().truncate().text_color(rgb(MUTED)).child(subtitle));

        let main_row = if stacked {
            div()
                .flex().flex_col().gap_3().px_4().py_3()
                .child(identity)
                .child(div().flex().flex_row().items_center().justify_between().gap_2().child(specs.flex_1()).child(actions))
        } else {
            div()
                .flex().flex_row().items_center().justify_between().gap_3().px_4().py_3()
                .child(identity)
                .child(specs)
                .child(actions)
        };

        div()
            .flex().flex_col()
            .when(index > 0, |row| row.border_t_1().border_color(rgb(BORDER)))
            .bg(rgb(if is_current { SELECTED } else if index % 2 == 1 { SIDEBAR } else { PANEL }))
            .hover(|s| s.bg(rgb(if is_current { SELECTED } else { PANEL_ALT })))
            .child(main_row)
    }
}
