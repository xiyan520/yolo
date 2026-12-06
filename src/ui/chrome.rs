use super::*;

use super::cards::status_pill;

impl IveApp {
    pub(super) fn sidebar(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let status = self.shared.status();
        let inferring = self.shared.inferring();
        let model_count = with_store(&self.shared, |store| store.entries().len()).unwrap_or(0);

        let mut navigation = div().flex().flex_col().gap_1().flex_1();
        for page in Page::ALL {
            let active = self.page == page;
            let badge = match page {
                Page::Models if model_count > 0 => Some((model_count.to_string(), false)),
                _ => None,
            };
            navigation = navigation.child(
                div()
                    .id(SharedString::from(format!("nav-{}", page.label())))
                    .tab_stop(true)
                    .flex().items_center().justify_between().gap_2()
                    .h(px(40.0)).px_3().rounded_lg()
                    .border_1().border_color(rgb(if active { BORDER_STRONG } else { SIDEBAR }))
                    .bg(rgb(if active { SELECTED } else { SIDEBAR }))
                    .text_color(rgb(if active { TEXT } else { MUTED }))
                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                    .text_sm().cursor_pointer()
                    .focus(|style| style.border_color(rgb(ACCENT)))
                    .hover(|style| style.bg(rgb(if active { SELECTED } else { HOVER })))
                    .active(|style| style.bg(rgb(SELECTED)).border_color(rgb(ACCENT)))
                    .child(
                        div().flex().items_center().gap_2()
                            .child(div().w(px(3.0)).h(px(16.0)).rounded_full().bg(rgb(
                                if active { ACCENT } else { SIDEBAR },
                            )))
                            .child(page.label()),
                    )
                    .when_some(badge.filter(|_| !compact), |row, (text, is_warn)| {
                        row.child(
                            div().px_1p5().py_0p5().rounded_full()
                                .bg(rgb(if is_warn { WARN_BG } else { PANEL_ALT }))
                                .text_xs()
                                .text_color(rgb(if is_warn { WARN } else { MUTED }))
                                .child(text),
                        )
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        if this.page != page {
                            this.page = page;
                            this.pending = None;
                            this.open_dropdown = None;
                            cx.notify();
                        }
                    })),
            );
        }

        let move_label = crate::config::move_method_label(status.move_method);
        let (dot_color, live_label) = if !status.running {
            (DIM, "未启动")
        } else if !inferring {
            (MUTED, "推理暂停")
        } else if status.locked {
            (ACCENT, "目标锁定")
        } else {
            (OK, "实时推理")
        };

        let mut rail = div()
            .flex().flex_col().flex_shrink_0()
            .w(px(if compact { 148.0 } else { 224.0 }))
            .h_full().gap_4().px_3().py_4()
            .border_r_1().border_color(rgb(BORDER)).bg(rgb(SIDEBAR))
            .child(
                div().flex().flex_col().gap_1().px_2().pb_3()
                    .border_b_1().border_color(rgb(BORDER))
                    .child(
                        div().flex().flex_row().items_center().justify_between()
                            .child(div().text_2xl().font_weight(FontWeight::BOLD).text_color(rgb(TEXT)).child(crate::disguise::brand(self.cfg.disguise)))
                            .when(!compact, |row| {
                                row.child(
                                    div().px_2().py_0p5().rounded_full()
                                        .bg(rgb(ACCENT_SOFT)).border_1().border_color(rgb(BORDER_STRONG))
                                        .text_xs().text_color(rgb(ACCENT)).child("v2.0"),
                                )
                            }),
                    )
                    .when(!compact, |box_| {
                        box_.child(div().text_xs().text_color(rgb(DIM)).child(crate::disguise::brand_subtitle(self.cfg.disguise)))
                    }),
            )
            .child(navigation);

        if !compact {
            let model_name = if status.model_name.is_empty() {
                "未加载模型".to_string()
            } else {
                status.model_name.clone()
            };
            let device_text = if status.device.is_empty() {
                "—".to_string()
            } else {
                format!("{} · {move_label}", status.device)
            };
            rail = rail.child(
                div().flex().flex_col().gap_2().p_3().rounded_lg()
                    .bg(rgb(PANEL)).border_1().border_color(rgb(BORDER)).shadow_sm()
                    .child(
                        div().flex().flex_row().items_center().justify_between()
                            .child(
                                div().flex().flex_row().items_center().gap_1p5()
                                    .child(div().size_2().rounded_full().bg(rgb(dot_color)))
                                    .child(
                                        div().text_xs().font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(dot_color)).child(live_label),
                                    ),
                            )
                            .child(div().text_xs().text_color(rgb(MUTED)).child(format!("{:.0} FPS", status.fps))),
                    )
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).truncate().text_color(rgb(TEXT)).child(model_name))
                    .child(div().text_xs().truncate().text_color(rgb(MUTED)).child(device_text)),
            );
        }

        rail
    }

    pub(super) fn page_header(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let status = self.shared.status();
        let inferring = self.shared.inferring();
        let (state, color, pill_bg) = if self.shared.reloading() {
            ("正在加载会话".to_string(), WARN, WARN_BG)
        } else if status.error.is_some() {
            ("引擎异常".to_string(), DANGER, DANGER_BG)
        } else if status.running && inferring {
            (format!("{:.0} FPS · {} 框", status.fps, status.boxes), OK, OK_BG)
        } else if status.running {
            ("推理已暂停".to_string(), MUTED, PANEL_ALT)
        } else {
            ("引擎未运行".to_string(), MUTED, PANEL_ALT)
        };

        div()
            .flex().flex_wrap().items_center().justify_between().gap_3().flex_shrink_0()
            .px(px(if compact { 16.0 } else { 24.0 })).py_3()
            .border_b_1().border_color(rgb(BORDER)).bg(rgb(SIDEBAR))
            .child(
                div().flex().flex_col().gap_0p5().min_w(px(0.0))
                    .child(div().text_xl().font_weight(FontWeight::BOLD).text_color(rgb(TEXT)).child(self.page.label()))
                    .when(!compact, |col| {
                        col.child(div().text_xs().truncate().text_color(rgb(MUTED)).child(self.page.subtitle()))
                    }),
            )
            .child(
                div().flex().items_center().gap_2()
                    .child(status_pill(state, color, pill_bg))
                    .child(if inferring {
                        self.stop_button(
                            "header-infer",
                            "停止推理",
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.toggle_bool("infer", cx)
                            }),
                        )
                    } else {
                        self.primary_button(
                            "header-infer",
                            "开启推理",
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.toggle_bool("infer", cx)
                            }),
                        )
                    }),
            )
    }
}
