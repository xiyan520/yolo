use super::*;

use gpui::WindowControlArea;

use super::cards::status_pill;

/// Client-drawn window controls: the platform handles minimize / maximize /
/// close and double-click-to-maximize through the drag area on the brand.
fn window_controls(compact: bool, mat: super::glass::GlassMaterial) -> Div {
    let size = if compact { 28.0 } else { 30.0 };
    let idle_border = gpui::Rgba { a: 0.16, ..mat.edge };
    let chip = |id: &'static str, area: WindowControlArea, danger: bool, glyph: Div| {
        div()
            .id(id)
            .flex().items_center().justify_center()
            .size(px(size)).rounded_full()
            .border_1().border_color(idle_border)
            .bg(if danger { rgba(0xA4_47_3F_14) } else { rgba(0xFF_FF_FF_00) })
            .text_color(mat.icon)
            .cursor_pointer()
            .hover(|style| {
                if danger {
                    style
                        .bg(rgba(0xB8_4A_41_E6))
                        .border_color(rgba(0xB8_4A_41_FF))
                        .text_color(rgb(GLINT))
                } else {
                    style.bg(mat.hover).border_color(mat.edge)
                }
            })
            .active(|style| style.border_color(mat.focus))
            .window_control_area(area)
            .child(glyph)
    };
    div().flex().flex_row().items_center().gap_1p5()
        .child(chip(
            "window-min",
            WindowControlArea::Min,
            false,
            div().w(px(10.0)).h(px(1.5)).rounded_full().bg(mat.icon),
        ))
        .child(chip(
            "window-max",
            WindowControlArea::Max,
            false,
            div().size(px(9.0)).rounded_sm().border_1().border_color(mat.icon),
        ))
        .child(chip(
            "window-close",
            WindowControlArea::Close,
            true,
            div().text_xs().font_weight(FontWeight::MEDIUM).pb(px(1.0)).child("✕"),
        ))
}

/// Empty stretch of the top bar: dragging it moves the window.
fn drag_rail() -> Div {
    div()
        .flex_1().min_w(px(8.0)).h_full()
        .window_control_area(WindowControlArea::Drag)
}

fn brand_emblem(dot_color: u32, mat: super::glass::GlassMaterial) -> Div {
    div()
        .relative()
        .flex().items_center().justify_center()
        .size(px(28.0)).rounded_full()
        .bg(mat.hover)
        .border_1().border_color(mat.edge)
        .child(
            div().size(px(12.0)).rounded_full().border_1().border_color(mat.icon)
                .flex().items_center().justify_center()
                .child(div().size(px(5.0)).rounded_full().bg(rgb(dot_color))),
        )
}

impl IveApp {
    pub(super) fn switch_to_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page != page {
            self.motion.borrow_mut().switch_page(page.index());
            self.page = page;
            self.pending = None;
            self.open_dropdown = None;
            self.editing = None;
            crate::logln!("[ui] 页面 {}", page.label());
            cx.notify();
        }
    }

    /// Floating glass navigation capsule (60 px, 44 px hit targets).
    pub(super) fn nav_bar(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let model_count = with_store(&self.shared, |store| store.entries().len()).unwrap_or(0);
        let mat = self.nav_material();
        let status = self.shared.status();
        let inferring = self.shared.inferring();
        let dot_color = if self.shared.reloading() {
            WARN
        } else if status.error.is_some() {
            DANGER
        } else if status.running && inferring {
            OK
        } else {
            FOCUS
        };

        let dark_nav = super::glass_scene::luminance(super::glass_scene::channels(mat.text)) > 0.5;
        let track_bg = if dark_nav {
            rgba(0x0E_20_25_24)
        } else {
            rgba(0x20_29_29_0C)
        };
        let track_edge = if dark_nav {
            rgba(0xE8_F5_F2_26)
        } else {
            rgba(0x20_29_29_18)
        };
        let idle_hover = if dark_nav {
            rgba(0xE4_EF_EB_18)
        } else {
            rgba(0x20_29_29_10)
        };

        // Clear Liquid Glass segmented groove; the liquid pill glides behind tab labels.
        let mut tabs = div()
            .relative().flex().flex_row().items_center().gap_0p5()
            .p_1().rounded_full()
            .bg(track_bg).border_1().border_color(track_edge)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _w, cx| {
                let step = match event.keystroke.key.as_str() {
                    "left" => -1isize,
                    "right" => 1isize,
                    _ => return,
                };
                let count = Page::ALL.len() as isize;
                let next = (this.page.index() as isize + step).rem_euclid(count) as usize;
                this.switch_to_page(Page::ALL[next], cx);
                cx.stop_propagation();
            }))
            .child(self.nav_indicator(mat));
        for page in Page::ALL {
            let active = self.page == page;
            let label = if compact { page.short_label() } else { page.label() };
            let badge = match page {
                Page::Models if model_count > 0 => Some(()),
                _ => None,
            };
            let inactive_text = gpui::Rgba { a: 0.84, ..mat.text };
            tabs = tabs.child(
                div()
                    .id(SharedString::from(format!("nav-{}", page.label())))
                    .tab_stop(true)
                    .focusable().relative()
                    .flex().flex_row().items_center().justify_center().gap_1p5()
                    .h(px(38.0)).px(if compact { px(9.0) } else { px(13.0) }).rounded_full()
                    .border_1()
                    .border_color(rgba(0xFF_FF_FF_00))
                    .bg(rgba(0xFF_FF_FF_00))
                    .text_color(if active { mat.pill_text } else { inactive_text })
                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                    .text_sm().cursor_pointer()
                    .focus(|style| style.border_2().border_color(if active { mat.pill_focus } else { mat.focus }))
                    .hover(|style| {
                        if active {
                            style.bg(rgba(0xFF_FF_FF_00))
                        } else {
                            style.bg(idle_hover).text_color(mat.text)
                        }
                    })
                    .active(|style| style.border_color(if active { mat.pill_focus } else { mat.focus }))
                    .child(self.nav_tab_geometry(page))
                    .child(label)
                    .when_some(badge, |row, _| {
                        row.child(div().size_1p5().rounded_full().bg(if active {
                            mat.pill_focus
                        } else {
                            rgb(FOCUS)
                        }))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.switch_to_page(page, cx);
                    })),
            );
        }

        let brand = if compact {
            div().flex().flex_row().items_center().flex_shrink_0().pl_1()
                .window_control_area(WindowControlArea::Drag)
                .child(brand_emblem(dot_color, mat))
        } else {
            div()
                .flex().flex_row().items_center().gap_2p5().flex_shrink_0().pl_1p5()
                .window_control_area(WindowControlArea::Drag)
                .child(brand_emblem(dot_color, mat))
                .child(
                    div().flex().flex_col().gap_0p5()
                        .child(
                            div().text_sm().font_weight(FontWeight::BOLD).text_color(mat.text)
                                .child(crate::disguise::brand(self.cfg.disguise)),
                        )
                        .child(
                            div().text_xs().text_color(mat.icon)
                                .child(crate::disguise::brand_subtitle(self.cfg.disguise)),
                        ),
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
                    .relative().rounded_full()
                    .bg(mat.fill)
                    .border_1().border_color(mat.edge)
                    .child(self.nav_optics(mat))
                    .child(brand)
                    .child(drag_rail())
                    .child(tabs)
                    .child(drag_rail())
                    .child(div().w(px(1.0)).h(px(22.0)).bg(mat.edge))
                    .child(window_controls(compact, mat)),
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

        let (title_fg, sub_fg, rule_fg) = super::theme::header_palette(self.scene_color(), self.canvas_color());
        let title_col = div()
            .flex().flex_row().items_center().gap_3().min_w(px(0.0))
            .window_control_area(WindowControlArea::Drag)
            .child(div().w(px(4.0)).h(px(if compact { 24.0 } else { 32.0 })).rounded_full().bg(rgb(ACCENT)))
            .child(
                div().flex().flex_col().gap_0p5().min_w(px(0.0))
                    .child(div().text_3xl().font_weight(FontWeight::SEMIBOLD).text_color(rgb(title_fg)).child(self.page.label()))
                    .when(!compact, |col| {
                        col.child(div().text_sm().text_color(sub_fg).child(self.page.subtitle()))
                    }),
            );

        div()
            .flex_shrink_0()
            .flex().justify_center().px_6().pt_2p5().pb_1()
            .child(
                div()
                    .w_full().max_w(px(1120.0)).pb_3()
                    .border_b_1().border_color(rule_fg)
                    .flex().flex_row().items_center().gap_4()
                    .child(self.header_transition(title_col))
                    .child(
                        // Empty run between the title and the controls drags too.
                        div().flex_1().h_full()
                            .window_control_area(WindowControlArea::Drag),
                    )
                    .child(
                        div().flex().items_center().gap_2p5().flex_shrink_0()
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
