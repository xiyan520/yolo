use gpui::AnimationExt;

use super::*;

use super::motion;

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
            .focusable()
            .flex().items_center().justify_center()
            .w(px(32.0)).h(px(32.0)).rounded_full()
            .text_base().text_color(rgb(TEXT)).cursor_pointer()
            .hover(|s| s.bg(rgba(0x20_29_29_0D)))
            .active(|s| s.bg(rgb(SELECTED)).text_color(rgb(ACCENT)))
            .focus(|s| s.bg(rgb(SELECTED)))
            .child(text)
            .on_click(handler)
    }
    let readout = div()
        .relative().flex().flex_col().items_center().justify_center()
        .min_w(px(readout_width)).px_2().h(px(32.0))
        .border_l_1().border_r_1().border_color(rgba(0x20_29_29_12))
        .text_sm().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT))
        .child(value)
        .when_some(fill.map(|r| r.clamp(0.0, 1.0)), |box_, pct| {
            box_.child(
                div().absolute().left_0().right_0().bottom(px(3.0)).h(px(2.0)).rounded_full()
                    .bg(rgba(0x55_7B_79_26))
                    .child(div().h_full().w(gpui::relative(pct)).rounded_full().bg(rgb(ACCENT))),
            )
        });

    div()
        .flex().flex_row().items_center().overflow_hidden().rounded_full()
        .border_1().border_color(rgba(0x55_7B_79_33)).bg(button_glass())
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
            .focusable()
            .flex().items_center().justify_center()
            .min_h(px(34.0)).px_4().rounded_full()
            .border_1().border_color(rgba(0x55_7B_79_40))
            .bg(button_glass()).text_color(rgb(TEXT)).text_sm()
            .cursor_pointer()
            .child(label.into())
            .hover(|style| style.bg(rgba(0xFF_FF_FF_FF)).border_color(rgb(ACCENT)))
            .active(|style| style.opacity(0.82))
            .focus(|style| style.border_2().border_color(rgb(FOCUS)))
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
            .focusable()
            .flex().items_center().justify_center()
            .min_h(px(34.0)).px_4().rounded_full()
            .border_1().border_color(rgb(ACCENT))
            .bg(rgb(ACCENT)).text_color(rgb(ON_ACCENT))
            .text_sm().font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .child(label.into())
            .hover(|style| style.bg(rgb(ACCENT_HOVER)))
            .active(|style| style.opacity(0.85))
            .focus(|style| style.border_2().border_color(rgb(TEXT)))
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
            .focusable()
            .flex().items_center().justify_center().gap_1p5()
            .min_h(px(34.0)).px_4().rounded_full()
            .border_1().border_color(rgba(0xA4_47_3F_66))
            .bg(rgb(DANGER_BG)).text_color(rgb(DANGER))
            .text_sm().font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .child(div().size_1p5().rounded_full().bg(rgb(DANGER)))
            .child(label.into())
            .hover(|style| style.bg(rgba(0xFF_FF_FF_FF)))
            .active(|style| style.opacity(0.85))
            .focus(|style| style.border_2().border_color(rgb(DANGER)))
            .on_click(handler)
    }

    pub(super) fn setting_row(&self, label: &'static str, control: impl IntoElement) -> Div {
        div()
            .flex().flex_row().items_center().justify_between().gap_3()
            .min_h(px(44.0)).px_3().py_1p5().rounded_2xl()
            .hover(|s| s.bg(rgb(PANEL_ALT)))
            .child(div().text_sm().text_color(rgb(MUTED)).child(label))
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
            .min_w(px(96.0)).px_3().py_1p5().rounded_xl()
            .border_1().when(!capturing && !unset, |cap| cap.border_b_2())
            .when(unset && !capturing, |cap| cap.border_dashed())
            .border_color(rgba(if capturing {
                0x55_7B_79_FF
            } else if unset {
                0xDD_DC_D4_FF
            } else {
                0xB9_C8_C4_FF
            }))
            .bg(rgba(if capturing { 0xE4_EF_EB_FF } else { 0xF3_F2_ED_FF }))
            .text_center().text_sm()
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
                .focusable()
                .flex().flex_row().items_center().gap_2().cursor_pointer()
                .h(px(34.0))
                .border_1().border_color(rgba(0x00_00_00_00)).rounded_full()
                .hover(|s| s.opacity(0.9))
                .active(|s| s.opacity(0.75))
                .focus(|s| s.border_2().border_color(rgb(FOCUS)))
                .child(
                    div().text_sm().text_color(rgb(if value { ACCENT } else { DIM }))
                        .child(if value { "已开启" } else { "已关闭" }),
                )
                .child(
                    div()
                        .flex().flex_row().items_center()
                        .when(value, |track| track.justify_end())
                        .when(!value, |track| track.justify_start())
                        .w(px(42.0)).h(px(24.0)).px_0p5().rounded_full()
                        .border_1().border_color(rgba(if value {
                            0x55_7B_79_FF
                        } else {
                            0xD9_D8_D0_FF
                        }))
                        .bg(if value { rgb(ACCENT_SOFT) } else { rgb(0xEFEEE8) })
                        .child(div().size(px(18.0)).rounded_full().bg(rgb(if value {
                            ACCENT
                        } else {
                            0xB9B8B0
                        }))),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.toggle_bool(field, cx);
                })),
        )
    }
}

/// Soft pulsing dot for real running jobs (file dialogs, model probing, save).
pub(super) fn loading_dot(id: &'static str) -> gpui::AnyElement {
    let dot = div().size(px(6.0)).rounded_full().bg(rgb(ACCENT));
    if motion::on() {
        dot.with_animation(
            gpui::ElementId::Name(format!("pulse-{id}").into()),
            motion::pulse(),
            |dot, delta| dot.opacity(delta),
        )
        .into_any_element()
    } else {
        dot.into_any_element()
    }
}
