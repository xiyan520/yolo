use super::*;

impl IveApp {
    /// 识别类别过滤卡片：进度指示 + 批量操作栏 + 自适应两列点击网格。
    pub(super) fn class_card(
        &self,
        classes: &[crate::classes::ClassEntry],
        enabled: usize,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let total = classes.len();
        let ratio = if total > 0 { enabled as f32 / total as f32 } else { 0.0 };

        let actions = div()
            .flex().flex_col().gap_2p5().p_3().rounded_2xl()
            .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
            .child(
                div().flex().flex_row().flex_wrap().items_center().justify_between().gap_2()
                    .child(
                        div().flex().flex_row().flex_wrap().gap_1p5()
                            .child(self.button("class-all", "全开", cx.listener(|this, _: &ClickEvent, _w, cx| this.batch(ClassBatch::All, cx))))
                            .child(self.button("class-none", "全关", cx.listener(|this, _: &ClickEvent, _w, cx| this.batch(ClassBatch::None, cx))))
                            .child(self.button("class-enemy", "仅敌方", cx.listener(|this, _: &ClickEvent, _w, cx| this.batch(ClassBatch::Enemy, cx)))),
                    )
                    .child(self.button(
                        "class-reapply",
                        "重新应用",
                        cx.listener(|this, _: &ClickEvent, _w, cx| this.refresh_classes(cx)),
                    )),
            )
            .child(
                div().flex().flex_row().items_center().gap_2()
                    .child(
                        div().relative().flex_1().h(px(6.0)).rounded_full().bg(rgb(PANEL_ALT))
                            .child(div().h_full().w(gpui::relative(ratio)).rounded_full().bg(rgb(OK))),
                    )
                    .child(
                        div().text_xs().font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(if enabled > 0 { OK } else { MUTED }))
                            .child(if total == 0 { "无类别".to_string() } else { format!("{enabled}/{total}") }),
                    ),
            );

        let list_body: gpui::AnyElement = if classes.is_empty() {
            div()
                .py_8().px_4().rounded_2xl()
                .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
                .flex().flex_col().items_center().gap_1()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child("等待加载模型类别"))
                .child(div().text_xs().text_color(rgb(DIM)).child("引擎加载 ONNX / MBONX 模型后会自动列出内嵌类别"))
                .into_any_element()
        } else {
            let mut grid = div().grid().grid_cols(if stacked { 1 } else { 2 }).gap_2();
            for entry in classes {
                grid = grid.child(self.class_row(entry, cx));
            }
            div()
                .p_2().rounded_2xl().bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
                .child(
                    div()
                        .id("capture-class-list")
                        .p_0p5().max_h(px(280.0)).overflow_y_scroll()
                        .child(grid),
                )
                .into_any_element()
        };

        let badge = (total > 0).then(|| format!("{enabled}/{total} 已启用"));
        self.group_with_badge("识别类别筛选（点击卡片切换）", badge, OK, vec![actions, div().child(list_body)])
    }

    /// 可整卡点击切换的识别类别磁贴。
    pub(super) fn class_row(
        &self,
        entry: &crate::classes::ClassEntry,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let id = entry.id;
        let on = entry.enabled;
        let row_id = SharedString::from(format!("class-row-{id}"));
        let row = div()
            .id(row_id.clone())
            .tab_stop(true)
            .focusable()
            .flex().flex_row().items_center().justify_between().gap_2()
            .px_3().py_2().rounded_2xl()
            .border_1()
            .border_color(rgb(if on { ACCENT } else { TILE_BORDER }))
            .bg(rgb(if on { SOLID } else { PANEL_ALT }))
            .cursor_pointer()
            .hover(|s| s.border_color(rgb(ACCENT)).bg(rgb(SOLID)))
            .focus(|s| s.border_2().border_color(rgb(FOCUS)))
            .child(
                div().flex().flex_1().flex_row().items_center().gap_2().min_w(px(0.0))
                    .child(div().size_2().flex_shrink_0().rounded_full().bg(rgb(if on { OK } else { DIM })))
                    .child(
                        div().text_xs().font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                            .truncate()
                            .text_color(rgb(if on { TEXT } else { MUTED }))
                            .child(entry.name.clone()),
                    ),
            )
            .child(
                div().flex().flex_row().items_center().gap_1().flex_shrink_0()
                    .child(
                        div().px_1p5().py_0p5().rounded_full().bg(rgb(TILE_BG))
                            .text_xs().text_color(rgb(DIM)).child(format!("#{id}")),
                    )
                    .child(if entry.is_enemy {
                        div().px_2().py_0p5().rounded_full().bg(rgb(WARN_BG))
                            .text_xs().font_weight(FontWeight::MEDIUM).text_color(rgb(WARN)).child("敌")
                    } else {
                        div().px_2().py_0p5().rounded_full().bg(rgb(PANEL_ALT))
                            .text_xs().text_color(rgb(MUTED)).child("友")
                    }),
            );

        self.tactile(
            row,
            row_id,
            rgba(0x3C_73_70_1A),
            false,
            cx.listener(move |this, _: &ClickEvent, _w, cx| this.toggle_class(id, cx)),
        )
    }
}
