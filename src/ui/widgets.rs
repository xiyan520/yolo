use super::*;

/// 加减步进器：页面内步进与模型弹窗共用的唯一实现。
pub(super) fn step_control(
    field: &'static str,
    value: String,
    fill: Option<f32>,
    readout_width: f32,
    minus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    plus: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    fn seg(
        id: String,
        text: &'static str,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> gpui::Stateful<Div> {
        div()
            .id(SharedString::from(id))
            .tab_stop(true)
            .flex().items_center().justify_center()
            .w(px(28.0)).h(px(28.0))
            .text_xs().text_color(rgb(TEXT)).cursor_pointer()
            .hover(|s| s.bg(rgb(HOVER)))
            .active(|s| s.bg(rgb(SELECTED)).text_color(rgb(ACCENT)))
            .focus(|s| s.bg(rgb(SELECTED)))
            .child(text)
            .on_click(handler)
    }
    let readout = div()
        .relative().flex().flex_col().items_center().justify_center()
        .min_w(px(readout_width)).px_2().h(px(28.0))
        .border_l_1().border_r_1().border_color(rgb(BORDER))
        .bg(rgb(BG)).text_xs().text_color(rgb(TEXT))
        .child(value)
        .when_some(fill.map(|r| r.clamp(0.0, 1.0)), |box_, pct| {
            box_.child(
                div().absolute().left_0().right_0().bottom_0().h(px(2.0)).bg(rgb(PANEL_ALT))
                    .child(div().h_full().w(gpui::relative(pct)).bg(rgb(ACCENT))),
            )
        });

    div()
        .flex().flex_row().items_center().overflow_hidden().rounded_md()
        .border_1().border_color(rgb(BORDER)).bg(rgb(PANEL_ALT))
        .child(seg(format!("step-{field}-minus"), "－", minus))
        .child(readout)
        .child(seg(format!("step-{field}-plus"), "＋", plus))
}

impl IveApp {
    pub(super) fn button<F>(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        handler: F,
    ) -> gpui::Stateful<Div>
    where
        F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    {
        div()
            .id(id.into())
            .tab_stop(true)
            .flex().items_center().justify_center()
            .min_h(px(30.0)).px_3().rounded_md()
            .border_1().border_color(rgb(BORDER))
            .bg(rgb(PANEL_ALT)).text_color(rgb(TEXT)).text_xs()
            .cursor_pointer()
            .child(label.into())
            .hover(|style| style.bg(rgb(HOVER)).border_color(rgb(BORDER_STRONG)))
            .active(|style| style.bg(rgb(SELECTED)).border_color(rgb(ACCENT)))
            .focus(|style| style.border_color(rgb(ACCENT)))
            .on_click(handler)
    }

    pub(super) fn primary_button<F>(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        handler: F,
    ) -> gpui::Stateful<Div>
    where
        F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    {
        div()
            .id(id.into())
            .tab_stop(true)
            .flex().items_center().justify_center()
            .min_h(px(32.0)).px_4().rounded_md()
            .border_1().border_color(rgb(ACCENT))
            .bg(rgb(ACCENT)).text_color(rgb(ON_ACCENT))
            .text_xs().font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .child(label.into())
            .hover(|style| style.bg(rgb(ACCENT_HOVER)))
            .active(|style| style.opacity(0.85))
            .focus(|style| style.border_color(rgb(TEXT)))
            .on_click(handler)
    }

    pub(super) fn stop_button<F>(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        handler: F,
    ) -> gpui::Stateful<Div>
    where
        F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    {
        div()
            .id(id.into())
            .tab_stop(true)
            .flex().items_center().justify_center().gap_1p5()
            .min_h(px(32.0)).px_4().rounded_md()
            .border_1().border_color(rgb(DANGER))
            .bg(rgb(DANGER_BG)).text_color(rgb(DANGER))
            .text_xs().font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .child(div().size_1p5().rounded_full().bg(rgb(DANGER)))
            .child(label.into())
            .hover(|style| style.bg(rgb(PANEL_ELEVATED)))
            .active(|style| style.opacity(0.85))
            .focus(|style| style.border_color(rgb(TEXT)))
            .on_click(handler)
    }

    pub(super) fn setting_row(&self, label: &'static str, control: impl IntoElement) -> Div {
        div()
            .flex().flex_row().items_center().justify_between().gap_3()
            .px_2().py_1p5().rounded_md()
            .hover(|s| s.bg(rgb(PANEL_ALT)))
            .child(div().text_xs().text_color(rgb(MUTED)).child(label))
            .child(control)
    }

    pub(super) fn hotkey_row(
        &self,
        label: &'static str,
        vk: i32,
        slot: CaptureSlot,
        cx: &mut Context<Self>,
    ) -> Div {
        let capturing = matches!(self.capturing.get(), Some(active) if active == slot);
        let unset = vk <= 0;
        let keycap = div()
            .min_w(px(96.0)).px_2p5().py_1().rounded_md()
            .border_1().when(!capturing && !unset, |cap| cap.border_b_2())
            .when(unset && !capturing, |cap| cap.border_dashed())
            .border_color(rgb(if capturing { ACCENT } else if unset { BORDER } else { BORDER_STRONG }))
            .bg(rgb(if capturing { ACCENT_SOFT } else { BG }))
            .text_center().text_xs()
            .when(!unset || capturing, |cap| cap.font_weight(FontWeight::SEMIBOLD))
            .text_color(rgb(if capturing { ACCENT } else if unset { DIM } else { TEXT }))
            .child(if capturing { "等待按键…".to_string() } else { crate::input::vk_name(vk) });

        let bind_btn = self
            .button(
                format!("set-{label}"),
                if capturing { "监听中" } else { "设置" },
                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    if !this.armed() {
                        return;
                    }
                    this.shared.request_capture(slot);
                    this.capturing.set(Some(slot));
                    this.watch_frames = 900;
                    this.note(format!("等待按键… {}（鼠标左右键也支持）", slot.label()), false, cx);
                }),
            )
            .text_color(rgb(if capturing { ACCENT } else { TEXT }));

        self.setting_row(label, div().flex().flex_row().items_center().gap_2().child(keycap).child(bind_btn))
    }

    pub(super) fn stepper(
        &self,
        label: &'static str,
        field: &'static str,
        value: String,
        step: i32,
        cx: &mut Context<Self>,
    ) -> Div {
        self.stepper_bar(label, field, value, step, None, cx)
    }

    pub(super) fn stepper_bar(
        &self,
        label: &'static str,
        field: &'static str,
        value: String,
        step: i32,
        ratio: Option<f32>,
        cx: &mut Context<Self>,
    ) -> Div {
        self.setting_row(
            label,
            step_control(
                field,
                value,
                ratio,
                94.0,
                cx.listener(move |this, _: &ClickEvent, _w, cx| this.bump(field, -step, cx)),
                cx.listener(move |this, _: &ClickEvent, _w, cx| this.bump(field, step, cx)),
            ),
        )
    }

    pub(super) fn toggle_row(
        &self,
        label: &'static str,
        field: &'static str,
        value: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        self.setting_row(
            label,
            div()
                .id(SharedString::from(format!("toggle-{field}")))
                .tab_stop(true)
                .flex().flex_row().items_center().gap_2().cursor_pointer()
                .hover(|s| s.opacity(0.92))
                .active(|s| s.opacity(0.75))
                .child(
                    div().text_xs().text_color(rgb(if value { OK } else { DIM }))
                        .child(if value { "已开启" } else { "已关闭" }),
                )
                .child(
                    div()
                        .flex().flex_row().items_center()
                        .when(value, |track| track.justify_end())
                        .when(!value, |track| track.justify_start())
                        .w(px(38.0)).h(px(20.0)).px_0p5().rounded_full()
                        .border_1().border_color(rgb(if value { OK } else { BORDER_STRONG }))
                        .bg(rgb(if value { OK_BG } else { BG }))
                        .child(div().size(px(14.0)).rounded_full().bg(rgb(if value { OK } else { MUTED }))),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.toggle_bool(field, cx);
                })),
        )
    }
}
