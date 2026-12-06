use super::*;

use gpui::AnimationExt;

use super::motion;

pub(super) use super::select::*;

impl IveApp {
    pub(super) fn select_row(
        &self,
        label: &'static str,
        field: &'static str,
        current_value: i32,
        current_label: impl Into<SharedString>,
        options: Vec<SelectOption>,
        cx: &mut Context<Self>,
    ) -> Div {
        self.setting_row(
            label,
            self.select_control(field, current_value, current_label, options, 168.0, false, cx),
        )
    }

    pub(super) fn select_control(
        &self,
        field: &'static str,
        current_value: i32,
        current_label: impl Into<SharedString>,
        options: Vec<SelectOption>,
        width: f32,
        is_modal: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let open = self.open_dropdown == Some(field);
        let mat = self.glass_material(super::glass::GlassScene::Panel);
        let id_prefix = if is_modal { "modal-select" } else { "select" };
        let key_options = options.clone();
        let click_options = options.clone();
        let focus = {
            let mut map = self.dropdown_focus.borrow_mut();
            map.entry(field)
                .or_insert_with(|| cx.focus_handle())
                .clone()
        };
        let click_focus = focus.clone();

        let trigger = div()
            .id(SharedString::from(format!("{id_prefix}-{field}")))
            .tab_stop(true)
            .track_focus(&focus)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .min_w(px(width))
            .max_w(px(260.0))
            .h(px(34.0))
            .px_3()
            .rounded_full()
            .border_1()
            .border_color(if open { mat.focus } else { mat.edge })
            .bg(if open { rgba(0xF0_EF_E9_FF) } else { mat.fill })
            .cursor_pointer()
            .hover(|s| {
                s.bg(rgba(0xFF_FF_FF_FF))
                    .border_color(rgb(if open { ACCENT } else { BORDER_STRONG }))
            })
            .focus(|s| s.border_2().border_color(mat.focus))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_sm()
                    .text_color(mat.text)
                    .truncate()
                    .child(current_label.into()),
            )
            .child(
                div()
                    .text_xs()
                    .flex_shrink_0()
                    .text_color(if open { mat.focus } else { mat.icon })
                    .child(if open { "▲" } else { "▼" }),
            )
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(move |this, _: &gpui::MouseDownEvent, window, cx| {
                if !this.armed() {
                    return;
                }
                let next_open = this.open_dropdown != Some(field);
                this.open_dropdown = if next_open { Some(field) } else { None };
                if next_open {
                    this.dropdown_cursor
                        .set(option_index(current_value, &click_options));
                }
                window.focus(&click_focus);
                cx.notify();
            }))
            .on_key_down(cx.listener(
                move |this, event: &gpui::KeyDownEvent, _window, cx| {
                    this.dropdown_key(field, is_modal, current_value, &key_options, event, cx);
                },
            ));

        div()
            .flex()
            .flex_col()
            .items_end()
            .child(trigger)
            .when(open, |wrap| {
                let mut menu = div()
                    .id(SharedString::from(format!("{id_prefix}-menu-{field}")))
                    .occlude()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .min_w(px(width.max(188.0)))
                    .max_w(px(320.0))
                    .max_h(px(260.0))
                    .overflow_y_scroll()
                    .p_1()
                    .mt_1()
                    .rounded_3xl()
                    .bg(rgb(PANEL_ELEVATED))
                    .border_1()
                    .border_color(rgba(0x20_29_29_1A))
                    .shadow_md();

                let cursor = self.dropdown_cursor.get();
                let mut enabled_ix = 0usize;
                for (idx, opt) in options.into_iter().enumerate() {
                    let selected = opt.value == current_value;
                    let focused = !opt.disabled && enabled_ix == cursor;
                    if !opt.disabled {
                        enabled_ix += 1;
                    }
                    let value = opt.value;
                    let item_bg = if selected {
                        SELECTED
                    } else if focused {
                        HOVER
                    } else {
                        PANEL_ELEVATED
                    };
                    let text_color = if opt.disabled {
                        DIM
                    } else if selected {
                        ACCENT
                    } else {
                        TEXT
                    };
                    let mut item = div()
                        .id(SharedString::from(format!("{id_prefix}-{field}-{idx}")))
                        .tab_stop(true)
                        .focusable()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .rounded_2xl()
                        .bg(rgb(item_bg))
                        .focus(|s| s.bg(rgb(HOVER)))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w(px(0.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(if selected {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(rgb(text_color))
                                        .truncate()
                                        .child(opt.label),
                                )
                                .when_some(opt.detail, |col, detail| {
                                    col.child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(DIM))
                                            .truncate()
                                            .child(detail),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .flex_shrink_0()
                                .text_color(rgb(if selected { ACCENT } else { item_bg }))
                                .child(if selected { "✓" } else { " " }),
                        );

                    if !opt.disabled {
                        item = item
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(if selected { SELECTED } else { HOVER })))
                            .active(|s| s.bg(rgb(SELECTED)))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                                if is_modal {
                                    this.modal_select(field, value, cx);
                                } else {
                                    this.select_choice(field, value, cx);
                                }
                            }));
                    }

                    menu = menu.child(item);
                }

                let menu = if motion::on() {
                    menu.with_animation(
                        gpui::ElementId::Name(
                            format!("menu-{id_prefix}-{field}").into(),
                        ),
                        motion::enter(motion::FAST_MS),
                        |menu, delta| menu.opacity(delta),
                    )
                    .into_any_element()
                } else {
                    menu.into_any_element()
                };

                wrap.child(
                    div().relative().w_full().h(px(0.0)).child(
                        gpui::deferred(
                            gpui::anchored()
                                .anchor(gpui::Corner::TopLeft)
                                .snap_to_window_with_margin(px(8.0))
                                .child(menu),
                        )
                        .with_priority(20),
                    ),
                )
            })
    }
}
