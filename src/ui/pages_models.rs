use super::*;

use crate::models::format_bytes;

impl IveApp {
    pub(super) fn models_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let all_entries =
            with_store(&self.shared, |store| store.entries().to_vec()).unwrap_or_default();
        let current = self.cfg.current_model.clone();
        let total_bytes: u64 = all_entries.iter().map(|e| e.file_bytes).sum();
        let configured_count = all_entries.iter().filter(|e| e.params.is_some()).count();

        let filtered: Vec<ModelEntry> = all_entries
            .iter()
            .filter(|entry| match self.model_filter {
                ModelFilter::All => true,
                ModelFilter::Configured => entry.params.is_some(),
                ModelFilter::Builtin => entry.is_builtin || entry.id == "sjz1" || entry.id == "v26m",
            })
            .cloned()
            .collect();
        self.mark_model_order(filtered.iter().map(|entry| entry.id.clone()));

        let actions = if self.job_active() {
            div()
                .flex().flex_row().items_center().gap_2()
                .px_3().py_1p5().rounded_full()
                .bg(rgb(PANEL_ALT)).border_1().border_color(rgb(BORDER))
                .child(self.loading_dot())
                .child(div().text_sm().text_color(rgb(MUTED)).child("正在后台处理模型…"))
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

        let filter_pill = |id: &'static str, label: &'static str, mode: ModelFilter| {
            let active = self.model_filter == mode;
            self.tactile(
                div()
                    .id(id).tab_stop(true).focusable()
                    .px_3().py_1().rounded_full()
                    .border_1().border_color(rgb(if active { ACCENT } else { BORDER }))
                    .bg(rgb(if active { ACCENT_SOFT } else { PANEL }))
                    .text_xs().font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                    .text_color(rgb(if active { ACCENT } else { MUTED }))
                    .cursor_pointer()
                    .hover(|s| s.border_color(rgb(ACCENT)).text_color(rgb(TEXT))),
                id.into(),
                rgba(0x55_7B_79_1E),
                false,
                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.model_filter = mode;
                    this.pending = None;
                    cx.notify();
                }),
            )
            .child(label)
        };

        let toolbar = div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_3()
            .p_3p5().rounded_3xl().bg(rgb(PANEL_ELEVATED)).border_1().border_color(rgb(BORDER)).shadow_sm()
            .child(actions)
            .child(
                div().flex().flex_row().flex_wrap().items_center().gap_2()
                    .child(filter_pill("models-filter-all", "全部", ModelFilter::All))
                    .child(filter_pill("models-filter-cfg", "已配参数", ModelFilter::Configured))
                    .child(filter_pill("models-filter-builtin", "内置", ModelFilter::Builtin))
                    .child(
                        div().px_2p5().py_1().rounded_full().bg(rgb(PANEL_ALT)).border_1().border_color(rgb(BORDER))
                            .text_xs().text_color(rgb(MUTED))
                            .child(format!(
                                "{} 个 · {} 已配置 · {}",
                                all_entries.len(),
                                configured_count,
                                format_bytes(total_bytes)
                            )),
                    ),
            );

        let grid = if filtered.is_empty() {
            div()
                .p_8().rounded_3xl().bg(rgb(PANEL_ELEVATED)).border_1().border_color(rgb(BORDER)).shadow_sm()
                .flex().flex_col().items_center().gap_2()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child(
                    if all_entries.is_empty() { "模型库为空" } else { "当前筛选条件下没有模型" }
                ))
                .child(div().text_xs().text_color(rgb(MUTED)).child(
                    if all_entries.is_empty() {
                        "点击「＋ 添加模型」或「扫描内置」导入 .onnx / .mbonx 模型"
                    } else {
                        "切换到「全部」即可查看完整模型列表"
                    }
                ))
        } else {
            div()
                .relative()
                .grid().grid_cols(if stacked { 1 } else { 2 }).gap_4()
                .children(filtered.iter().enumerate().map(|(idx, entry)| {
                    self.model_row_motion(
                        entry.id.clone(),
                        idx,
                        self.model_card(entry, &current, cx),
                    )
                }))
        };

        let content = div()
            .relative().flex().flex_col().gap_5()
            .child(toolbar)
            .child(grid)
            .child(self.model_rows_exit());
        self.card_page("models-scroll", content).into_any_element()
    }
}
