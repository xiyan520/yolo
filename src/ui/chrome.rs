use super::*;

use super::cards::status_pill;

impl IveApp {
    /// Floating glass navigation capsule (60 px, 44 px hit targets).
    pub(super) fn nav_bar(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let inferring = self.shared.inferring();
        let model_count = with_store(&self.shared, |store| store.entries().len()).unwrap_or(0);

        let mut tabs = div().flex().flex_row().items_center().gap_1();
        for page in Page::ALL {
            let active = self.page == page;
            let label = if compact { page.short_label() } else { page.label() };
            let badge = match page {
                Page::Models if model_count > 0 => Some(()),
                _ => None,
            };
            tabs = tabs.child(
                div()
                    .id(SharedString::from(format!("nav-{}", page.label())))
                    .tab_stop(true)
                    .flex().flex_row().items_center().justify_center().gap_1p5()
                    .h(px(44.0)).px_3().rounded_full()
                    .border_1()
                    .border_color(rgba(0xFF_FF_FF_00))
                    .bg(if active { glass_tint() } else { rgba(0xFF_FF_FF_00) })
                    .text_color(if active { rgb(INK) } else { on_scene() })
                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                    .text_sm().cursor_pointer()
                    .focus(|style| style.border_2().border_color(rgb(FOCUS)))
                    .hover(|style| {
                        style.bg(if active { glass_tint() } else { rgba(0xFF_FF_FF_14) })
                    })
                    .active(|style| style.opacity(0.82))
                    .child(label)
                    .when_some(badge, |row, _| {
                        row.child(div().size_1p5().rounded_full().bg(rgb(FOCUS)))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        if this.page != page {
                            this.page = page;
                            this.pending = None;
                            this.open_dropdown = None;
                            this.editing = None;
                            crate::logln!("[ui] 页面 {}", page.label());
                            cx.notify();
                        }
                    })),
            );
        }

        let brand = if compact {
            div().flex_shrink_0().pl_1()
                .child(div().text_base().text_color(rgb(GLINT)).child("◆"))
        } else {
            div()
                .flex().flex_col().gap_0p5().flex_shrink_0().pl_2()
                .child(
                    div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(rgb(GLINT))
                        .child(crate::disguise::brand(self.cfg.disguise)),
                )
                .child(
                    div().text_xs().text_color(on_scene())
                        .child(crate::disguise::brand_subtitle(self.cfg.disguise)),
                )
        };

        let infer_btn = if inferring {
            self.stop_button(
                "nav-infer",
                if compact { "停" } else { "停止推理" },
                cx.listener(|this, _: &ClickEvent, _window, cx| this.toggle_bool("infer", cx)),
            )
        } else {
            self.primary_button(
                "nav-infer",
                if compact { "推理" } else { "开启推理" },
                cx.listener(|this, _: &ClickEvent, _window, cx| this.toggle_bool("infer", cx)),
            )
        }
        .h(px(40.0));

        div()
            .flex_shrink_0()
            .flex().justify_center().px_4().pt_3().pb_2()
            .child(
                div()
                    .flex().flex_row().items_center().gap_3()
                    .w_full().max_w(px(1120.0)).h(px(60.0)).px_3()
                    .rounded_full()
                    .bg(glass_clear())
                    .border_1().border_color(glint_edge())
                    .shadow_md()
                    .child(brand)
                    .child(div().flex_1().min_w(px(0.0)).flex().justify_center().child(tabs))
                    .child(infer_btn),
            )
    }

    pub(super) fn page_header(&self, compact: bool, _cx: &mut Context<Self>) -> Div {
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
            .flex_shrink_0()
            .flex().justify_center().px_6().pt_3().pb_2()
            .child(
                div()
                    .w_full().max_w(px(1120.0))
                    .flex().flex_row().items_end().justify_between().gap_4()
                    .child(
                        div().flex().flex_col().gap_1().min_w(px(0.0))
                            .child(
                                div().text_3xl().font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(INK)).child(self.page.label()),
                            )
                            .when(!compact, |col| {
                                col.child(
                                    div().text_sm().text_color(rgb(MUTED))
                                        .child(self.page.subtitle()),
                                )
                            }),
                    )
                    .when(!compact, |row| {
                        row.child(
                            div().flex().items_center().gap_2().flex_shrink_0()
                                .child(status_pill(state, color, pill_bg)),
                        )
                    }),
            )
    }
}
