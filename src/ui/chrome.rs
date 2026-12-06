use super::*;

use gpui::WindowControlArea;

use super::cards::status_pill;

/// Client-drawn window controls: the platform handles minimize / maximize /
/// close and double-click-to-maximize through the drag area on the brand.
fn window_controls(compact: bool) -> Div {
    let size = if compact { 26.0 } else { 30.0 };
    let chip = |id: &'static str, area: WindowControlArea, danger: bool, glyph: Div| {
        div()
            .id(id)
            .flex().items_center().justify_center()
            .size(px(size)).rounded_full()
            .bg(rgba(if danger { 0xA4_47_3F_33 } else { 0xFF_FF_FF_14 }))
            .border_1().border_color(rgba(0xFF_FF_FF_1F))
            .window_control_area(area)
            .child(glyph)
    };
    div().flex().flex_row().items_center().gap_1()
        .child(chip(
            "window-min",
            WindowControlArea::Min,
            false,
            div().w(px(10.0)).h(px(2.0)).rounded_full().bg(rgb(MIST)),
        ))
        .child(chip(
            "window-max",
            WindowControlArea::Max,
            false,
            div().size(px(9.0)).rounded_sm().border_1().border_color(rgb(MIST)),
        ))
        .child(chip(
            "window-close",
            WindowControlArea::Close,
            true,
            div().text_sm().text_color(rgb(0xFFE8E4)).child("✕"),
        ))
}

/// Empty stretch of the top bar: dragging it moves the window.
fn drag_rail() -> Div {
    div()
        .flex_1().min_w(px(8.0)).h_full()
        .window_control_area(WindowControlArea::Drag)
}

impl IveApp {
    /// Floating glass navigation capsule (60 px, 44 px hit targets).
    pub(super) fn nav_bar(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let model_count = with_store(&self.shared, |store| store.entries().len()).unwrap_or(0);
        let mat = self.glass_material(super::glass::GlassScene::Scene);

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
                    .focusable()
                    .flex().flex_row().items_center().justify_center().gap_1p5()
                    .h(px(44.0)).px(if compact { px(8.0) } else { px(12.0) }).rounded_full()
                    .border_1()
                    .border_color(rgba(0xFF_FF_FF_00))
                    .bg(if active { mat.pill } else { rgba(0xFF_FF_FF_00) })
                    .text_color(if active { rgb(mat.pill_text) } else { mat.text })
                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                    .text_sm().cursor_pointer()
                    .focus(|style| style.border_2().border_color(mat.focus))
                    .hover(|style| style.bg(if active { mat.pill } else { mat.hover }))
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
                .window_control_area(WindowControlArea::Drag)
                .child(div().text_base().text_color(rgb(GLINT)).child("◆"))
        } else {
            div()
                .flex().flex_col().gap_0p5().flex_shrink_0().pl_2()
                .window_control_area(WindowControlArea::Drag)
                .child(
                    div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(mat.text)
                        .child(crate::disguise::brand(self.cfg.disguise)),
                )
                .child(
                    div().text_xs().text_color(mat.icon)
                        .child(crate::disguise::brand_subtitle(self.cfg.disguise)),
                )
        };

        div()
            .flex_shrink_0().relative()
            .flex().justify_center().px_4().pt_3().pb_2()
            // The padding strip above the capsule also drags the window.
            .child(div().absolute().top_0().left_0().right_0().h(px(12.0))
                .window_control_area(WindowControlArea::Drag))
            .child(
                div()
                    .flex().flex_row().items_center().gap_2p5()
                    .w_full().max_w(px(1120.0)).h(px(60.0)).px_3()
                    .rounded_full()
                    .bg(mat.fill)
                    .border_1().border_color(mat.edge)
                    .shadow(mat.shadows())
                    .child(brand)
                    .child(drag_rail())
                    .child(tabs)
                    .child(drag_rail())
                    .child(div().w(px(1.0)).h(px(24.0)).bg(rgba(0xFF_FF_FF_26)))
                    .child(window_controls(compact)),
            )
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
            .flex_shrink_0()
            .flex().justify_center().px_6().pt_3().pb_2()
            .child(
                div()
                    .w_full().max_w(px(1120.0))
                    .flex().flex_row().gap_4()
                    .child(
                        div().flex().flex_col().gap_1().min_w(px(0.0))
                            .window_control_area(WindowControlArea::Drag)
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
                    .child(
                        // Empty run between the title and the controls drags too.
                        div().flex_1()
                            .window_control_area(WindowControlArea::Drag),
                    )
                    .child(
                        div().flex().items_center().gap_2().flex_shrink_0()
                            .when(!compact, |row| row.child(status_pill(state, color, pill_bg)))
                            .child(if inferring {
                                self.stop_button(
                                    "header-infer",
                                    if compact { "停止" } else { "暂停推理" },
                                    cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.toggle_bool("infer", cx)
                                    }),
                                )
                            } else {
                                self.primary_button(
                                    "header-infer",
                                    if compact { "推理" } else { "开启推理" },
                                    cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.toggle_bool("infer", cx)
                                    }),
                                )
                            }),
                    ),
            )
    }
}
