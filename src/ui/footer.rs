use super::*;

impl IveApp {
    pub(super) fn footer(&self, cx: &mut Context<Self>) -> Div {
        let status = self.shared.status();
        let notice = match (&self.message, &status.error) {
            (Some(msg), Some(err)) => Some((format!("{} · 引擎：{err}", msg.text), true, true)),
            (Some(msg), None) => Some((msg.text.clone(), msg.error, true)),
            (None, Some(err)) => Some((format!("引擎：{err}"), true, false)),
            (None, None) => None,
        };

        let move_label = crate::config::move_method_label(status.move_method);
        let left_info = if status.running {
            format!(
                "{} · 识别 {} 框 · 目标 {} · 类别 {}/{}",
                if self.shared.inferring() { "推理运行中" } else { "推理已停止" },
                status.boxes,
                status.target.map(|t| t.to_string()).unwrap_or_else(|| "-".to_string()),
                status.class_enabled,
                status.class_total,
            )
        } else {
            "引擎等待加载模型".to_string()
        };
        let right_info = if status.running {
            format!(
                "设备 {} · 输入 {}×{} · 后端 {move_label} · {} 帧",
                status.device, status.img_size, status.img_size, status.frames
            )
        } else {
            "就绪".to_string()
        };

        let mut bar = div().flex().flex_col().flex_shrink_0();
        if let Some((text, is_err, dismissible)) = notice {
            let (bg, fg, border) = if is_err {
                (WARN_BG, WARN, WARN)
            } else {
                (OK_BG, OK, OK)
            };
            let success = if is_err { 0.0 } else { self.motion.borrow_mut().success_mix() };
            let dot = px(6.0 + success * 1.5);
            bar = bar.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .px_6()
                    .py_1p5()
                    .border_t_1()
                    .border_color(rgb(border))
                    .bg(rgb(bg))
                    .child(
                        div().flex().flex_row().items_center().gap_2().flex_1().min_w(px(0.0))
                            .child(div().size_1p5().relative().flex_shrink_0()
                                .child(div().absolute().left((px(6.0) - dot) / 2.0).top((px(6.0) - dot) / 2.0)
                                    .size(dot).rounded_full().bg(rgb(fg))))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .truncate()
                                    .text_xs()
                                    .text_color(rgb(fg))
                                    .child(text),
                            ),
                    )
                    .when(dismissible, |row| {
                        row.child(
                            div()
                                .id("notice-dismiss")
                                .tab_stop(true)
                                .focusable()
                                .px_2()
                                .py_0p5()
                                .rounded_md()
                                .text_xs()
                                .text_color(rgb(fg))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(PANEL_ALT)))
                                .child("✕")
                                .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| {
                                    this.message = None;
                                    cx.notify();
                                })),
                        )
                    }),
            );
        }

        bar.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_4()
                .px_6()
                .py_2()
                .border_t_1()
                .border_color(rgb(BORDER))
                .bg(rgb(SIDEBAR))
                .text_xs()
                .child(
                    div()
                        .min_w(px(0.0))
                        .truncate()
                        .text_color(rgb(if status.running { TEXT } else { MUTED }))
                        .child(left_info),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_color(rgb(MUTED))
                        .child(right_info),
                ),
        )
    }
}
