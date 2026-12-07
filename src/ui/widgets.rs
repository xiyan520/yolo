use super::*;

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
        let scene = super::glass::GlassScene::Panel;
        let id = id.into();
        let mat = self.glass_material(scene, id.clone());
        let button = div()
            .id(id.clone()).relative()
            .tab_stop(true)
            .focusable()
            .flex().items_center().justify_center()
            .min_h(px(34.0)).px_4().rounded_full()
            .border_1().border_color(mat.control_edge)
            .bg(mat.fill).text_color(mat.text).text_sm()
            .cursor_pointer()
            .child(self.glass_geometry(scene, id.clone()))
            .hover(|style| style.bg(mat.fill_hover).border_color(mat.focus))
            .active(|style| style.border_color(mat.focus))
            .focus(|style| style.border_2().border_color(mat.focus));
        let ink = gpui::Rgba { a: 0.09, ..mat.text };
        self.tactile(button, id, ink, false, handler).child(label.into())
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
        let id = id.into();
        let button = div()
            .id(id.clone())
            .tab_stop(true)
            .focusable()
            .flex().items_center().justify_center()
            .min_h(px(34.0)).px_4().rounded_full()
            .border_1().border_color(rgb(ACCENT))
            .bg(rgb(ACCENT)).text_color(rgb(ON_ACCENT))
            .text_sm().font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|style| style.bg(rgb(ACCENT_HOVER)))
            .active(|style| style.border_color(rgb(TEXT)))
            .focus(|style| style.border_2().border_color(rgb(TEXT)));
        self.tactile(button, id.clone(), rgba(0x20_29_29_27), id.as_ref() == "models-add", handler)
            .child(label.into())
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
        let id = id.into();
        let button = div()
            .id(id.clone())
            .tab_stop(true)
            .focusable()
            .flex().items_center().justify_center().gap_1p5()
            .min_h(px(34.0)).px_4().rounded_full()
            .border_1().border_color(rgba(0xA4_47_3F_66))
            .bg(rgb(DANGER_BG)).text_color(rgb(DANGER))
            .text_sm().font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|style| style.bg(rgba(0xFF_FF_FF_FF)))
            .active(|style| style.border_color(rgb(DANGER)))
            .focus(|style| style.border_2().border_color(rgb(DANGER)));
        self.tactile(button, id, rgba(0xA4_47_3F_18), false, handler)
            .child(div().size_1p5().rounded_full().bg(rgb(DANGER)))
            .child(label.into())
    }

    pub(super) fn glass_action_button<F>(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        handler: F,
    ) -> gpui::Stateful<Div>
    where
        F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    {
        let id = id.into();
        let button = div()
            .id(id.clone())
            .tab_stop(true)
            .focusable()
            .flex().items_center().justify_center()
            .min_h(px(34.0)).px_4().rounded_full()
            .border_1().border_color(rgba(0xE4_EF_EB_38))
            .bg(rgba(0xE4_EF_EB_16)).text_color(rgb(MIST))
            .text_sm().font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(|style| style.bg(rgba(0xE4_EF_EB_28)).border_color(rgba(0xEC_F8_F5_70)))
            .active(|style| style.border_color(rgb(MIST)))
            .focus(|style| style.border_2().border_color(rgb(MIST)));
        self.tactile(button, id, rgba(0xE4_EF_EB_24), false, handler).child(label.into())
    }

    pub(super) fn setting_row(&self, label: &'static str, control: impl IntoElement) -> Div {
        div()
            .flex().flex_row().items_center().justify_between().gap_3()
            .min_h(px(44.0)).px_3().py_1p5().rounded_2xl()
            .hover(|s| s.bg(rgba(0xDF_F0_EC_77)))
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
            .id(SharedString::from(format!("keycap-{label}")))
            .min_w(px(96.0)).px_3().py_1p5().rounded_xl()
            .border_1().when(!capturing && !unset, |cap| cap.border_b_2())
            .when(unset && !capturing, |cap| cap.border_dashed())
            .border_color(rgb(if capturing {
                ACCENT
            } else if unset {
                BORDER
            } else {
                BORDER_STRONG
            }))
            .bg(rgb(if capturing { ACCENT_SOFT } else { TILE_BG }))
            .flex().items_center().justify_center().text_sm().cursor_pointer()
            .when(!unset || capturing, |cap| cap.font_weight(FontWeight::SEMIBOLD))
            .text_color(rgb(if capturing { ACCENT } else if unset { DIM } else { TEXT }))
            .hover(|s| s.border_color(rgb(ACCENT)))
            .child(if capturing { "等待按键…".to_string() } else { crate::input::vk_name(vk) })
            .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                this.start_hotkey_capture(slot, cx);
            }));

        let bind_btn = if capturing {
            self.button(
                format!("cancel-{label}"),
                "取消",
                cx.listener(|this, _: &ClickEvent, _w, cx| {
                    this.cancel_hotkey_capture(cx);
                }),
            )
            .text_color(rgb(DANGER))
        } else {
            self.button(
                format!("set-{label}"),
                "设置",
                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.start_hotkey_capture(slot, cx);
                }),
            )
        };

        let controls = div()
            .flex().flex_row().items_center().gap_1p5()
            .child(keycap)
            .child(bind_btn)
            .when(!unset && !capturing, |row| {
                row.child(
                    self.button(
                        format!("clear-{label}"),
                        "清空",
                        cx.listener(move |this, _: &ClickEvent, _w, cx| {
                            this.clear_hotkey(slot, cx);
                        }),
                    )
                    .text_color(rgb(MUTED)),
                )
            });

        self.setting_row(label, controls)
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
                .active(|s| s.border_color(rgb(FOCUS)))
                .focus(|s| s.border_2().border_color(rgb(FOCUS)))
                .child(
                    div().text_sm().text_color(rgb(if value { ACCENT } else { DIM }))
                        .child(if value { "已开启" } else { "已关闭" }),
                )
                .child(
                    div()
                        .relative().w(px(42.0)).h(px(24.0)).rounded_full()
                        .border_1().border_color(rgb(if value { ACCENT } else { BORDER }))
                        .bg(rgb(if value { ACCENT_SOFT } else { PANEL_ALT }))
                        .child(self.switch_thumb(field, value)),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.toggle_bool(field, cx);
                })),
        )
    }
}
