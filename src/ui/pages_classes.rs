use super::*;

impl IveApp {
    pub(super) fn class_row(&self, entry: &crate::classes::ClassEntry, cx: &mut Context<Self>) -> Div {
        let id = entry.id;
        let on = entry.enabled;
        div()
            .flex().flex_row().items_center().justify_between().gap_2()
            .px_2p5().py_1p5().rounded_md()
            .bg(rgb(if on { PANEL_ALT } else { BG }))
            .border_1().border_color(rgb(if on { BORDER } else { PANEL }))
            .child(
                div().flex().flex_1().flex_row().items_center().gap_2().min_w(px(0.0))
                    .child(div().size_1p5().rounded_full().bg(rgb(if on { OK } else { DIM })))
                    .child(
                        div().text_xs().truncate()
                            .text_color(rgb(if on { TEXT } else { MUTED }))
                            .child(entry.name.clone()),
                    )
                    .child(
                        div().px_1p5().py_0p5().rounded_md().bg(rgb(PANEL))
                            .text_xs().text_color(rgb(DIM)).child(format!("#{id}")),
                    )
                    .child(if entry.is_enemy {
                        div().px_1p5().py_0p5().rounded_md().bg(rgb(WARN_BG))
                            .text_xs().text_color(rgb(WARN)).child("敌方")
                    } else {
                        div().px_1p5().py_0p5().rounded_md().bg(rgb(PANEL))
                            .text_xs().text_color(rgb(MUTED)).child("非敌方")
                    }),
            )
            .child(
                self.button(
                    format!("class-toggle-{id}"),
                    if on { "已启用" } else { "停用" },
                    cx.listener(move |this, _: &ClickEvent, _w, cx| this.toggle_class(id, cx)),
                )
                .text_color(rgb(if on { OK } else { MUTED })),
            )
    }
}
