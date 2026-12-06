use super::*;

#[derive(Clone)]
pub(super) struct SelectOption {
    pub(super) value: i32,
    pub(super) label: SharedString,
    pub(super) detail: Option<SharedString>,
    pub(super) disabled: bool,
}

impl SelectOption {
    pub(super) fn new(value: i32, label: impl Into<SharedString>) -> Self {
        Self {
            value,
            label: label.into(),
            detail: None,
            disabled: false,
        }
    }

    pub(super) fn with_detail(
        value: i32,
        label: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        disabled: bool,
    ) -> Self {
        Self {
            value,
            label: label.into(),
            detail: Some(detail.into()),
            disabled,
        }
    }
}

pub(super) const SCALE_STEPS: &[(i32, f32, &str)] = &[
    (10, 1.0, "1.0x（原版视野）"),
    (15, 1.5, "1.5x 视野"),
    (20, 2.0, "2.0x 视野"),
    (30, 3.0, "3.0x 视野"),
    (40, 4.0, "4.0x 视野"),
    (60, 6.0, "6.0x 视野"),
];

pub(super) fn scale_value(scale: f32) -> i32 {
    SCALE_STEPS
        .iter()
        .find(|(_, v, _)| (*v - scale).abs() < 0.01)
        .map(|(id, _, _)| *id)
        .unwrap_or((scale * 10.0).round() as i32)
}

pub(super) fn scale_label(scale: f32) -> String {
    if (scale - 1.0).abs() < 0.01 {
        "1.0x（原版视野）".to_string()
    } else {
        format!("{:.1}x 视野", scale)
    }
}

pub(super) fn scale_options() -> Vec<SelectOption> {
    SCALE_STEPS
        .iter()
        .map(|(id, _, label)| SelectOption::new(*id, *label))
        .collect()
}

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
        let id_prefix = if is_modal { "modal-select" } else { "select" };

        let trigger = div()
            .id(SharedString::from(format!("{id_prefix}-{field}")))
            .tab_stop(true)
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
            .border_color(rgba(if open { 0x55_7B_79_FF } else { 0x55_7B_79_40 }))
            .bg(if open { rgb(PANEL_ALT) } else { button_glass() })
            .cursor_pointer()
            .hover(|s| {
                s.bg(rgba(0xFF_FF_FF_FF))
                    .border_color(rgb(if open { ACCENT } else { BORDER_STRONG }))
            })
            .focus(|s| s.border_2().border_color(rgb(ACCENT)))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_sm()
                    .text_color(rgb(TEXT))
                    .truncate()
                    .child(current_label.into()),
            )
            .child(
                div()
                    .text_xs()
                    .flex_shrink_0()
                    .text_color(rgb(if open { ACCENT } else { MUTED }))
                    .child(if open { "▲" } else { "▼" }),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                if !this.armed() {
                    return;
                }
                this.open_dropdown = if this.open_dropdown == Some(field) {
                    None
                } else {
                    Some(field)
                };
                cx.notify();
            }));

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

                for (idx, opt) in options.into_iter().enumerate() {
                    let selected = opt.value == current_value;
                    let value = opt.value;
                    let item_bg = if selected { SELECTED } else { PANEL_ELEVATED };
                    let text_color = if opt.disabled {
                        DIM
                    } else if selected {
                        ACCENT
                    } else {
                        TEXT
                    };
                    let mut item = div()
                        .id(SharedString::from(format!("{id_prefix}-{field}-{idx}")))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .rounded_2xl()
                        .bg(rgb(item_bg))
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
