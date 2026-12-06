use gpui::AnimationExt;

use super::*;

use super::motion;
use super::widgets::{loading_dot, step_control};

fn modal_row(label: &'static str, ctrl: impl IntoElement) -> Div {
    div()
        .flex().flex_row().items_center().justify_between().gap_3()
        .px_2().py_1().rounded_md().hover(|s| s.bg(rgb(PANEL_ALT)))
        .child(div().text_xs().text_color(rgb(MUTED)).child(label))
        .child(ctrl)
}

impl IveApp {
    pub(super) fn render_model_modal(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(ed) = &self.model_editor else {
            return div().into_any_element();
        };

        let kind_index = model_modal::MODAL_KINDS
            .iter()
            .position(|k| *k == ed.model_type)
            .unwrap_or(0) as i32;
        let kind_options: Vec<dropdown::SelectOption> = model_modal::MODAL_KINDS
            .iter()
            .enumerate()
            .map(|(i, k)| dropdown::SelectOption::new(i as i32, k.label()))
            .collect();
        let format_index = crate::models::OutputFormat::OPTIONS
            .iter()
            .position(|f| *f == ed.output_format)
            .unwrap_or(0) as i32;
        let format_options: Vec<dropdown::SelectOption> = crate::models::OutputFormat::OPTIONS
            .iter()
            .enumerate()
            .map(|(i, f)| dropdown::SelectOption::new(i as i32, f.label()))
            .collect();
        let kind_select = self.select_control(
            "modal_kind",
            kind_index,
            ed.model_type.label(),
            kind_options,
            172.0,
            true,
            cx,
        );
        let format_select = self.select_control(
            "modal_format",
            format_index,
            ed.output_format.label(),
            format_options,
            172.0,
            true,
            cx,
        );
        let scale_select = self.select_control(
            "modal_capture_scale",
            dropdown::scale_value(ed.params.capture_scale),
            dropdown::scale_label(ed.params.capture_scale),
            dropdown::scale_options(),
            172.0,
            true,
            cx,
        );
        let modal_step = |field: &'static str, value: String, step: i32| {
            step_control(
                field,
                value,
                None,
                108.0,
                cx.listener(move |this, _: &ClickEvent, _w, cx| this.modal_bump(field, -step, cx)),
                cx.listener(move |this, _: &ClickEvent, _w, cx| this.modal_bump(field, step, cx)),
            )
        };

        let size_text = if ed.image_size > 0 { format!("{}×{}", ed.image_size, ed.image_size) } else { "自动 (模型内定)".into() };
        let step_text = if ed.params.aim_max_step > 0 { format!("{}", ed.params.aim_max_step) } else { "不限".into() };
        let part2 = ed.params.aim_part2.unwrap_or(ed.params.aim_part);
        let source_badge = if ed.has_saved_params { ("已读取模型专属参数", OK, OK_BG) } else { ("未保存专属参数 · 预览当前全局配置", WARN, WARN_BG) };
        let probe_info = if ed.probed_shape.is_empty() {
            format!("文件：{}", ed.file_name)
        } else {
            format!("文件：{} · 输出 {} · {} 类", ed.file_name, ed.probed_shape, ed.probed_classes)
        };

        let body = div()
            .id("model-modal-body")
            .flex().flex_col().gap_1().px_5().py_3().overflow_y_scroll().max_h(px(450.0))
            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(ACCENT)).pb_1().child("模型结构与推理"))
            .child(modal_row("模型架构", kind_select))
            .child(modal_row("输出格式", format_select))
            .child(modal_row("推理尺寸", modal_step("image_size", size_text, 320)))
            .child(modal_row("置信度", modal_step("confidence", format!("{:.2}", ed.params.confidence), 5)))
            .child(modal_row("捕获倍率", scale_select))
            .child(div().h(px(1.0)).w_full().bg(rgb(BORDER)).my_1())
            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(ACCENT)).pb_1().child("专属瞄准参数"))
            .child(modal_row("瞄准部位", modal_step("aim_part", format!("{} · {}", ed.params.aim_part, crate::aim::part_label(ed.params.aim_part)), 1)))
            .child(modal_row("瞄准部位2（热键2）", modal_step("aim_part2", format!("{} · {}", part2, crate::aim::part_label(part2)), 1)))
            .child(modal_row("狙击部位", modal_step("sniper_part", format!("{} · {}", ed.params.sniper_part, crate::aim::part_label(ed.params.sniper_part)), 1)))
            .child(modal_row("扳机部位", modal_step("trigger_part", format!("{} · {}", ed.params.trigger_part, crate::aim::part_label(ed.params.trigger_part)), 1)))
            .child(modal_row("瞄准死区", modal_step("deadzone", format!("{} px", ed.params.aim_deadzone), 1)))
            .child(modal_row("最大步长", modal_step("max_step", step_text, 10)));

        let dialog = div()
            .id("model-modal-card")
            .track_focus(&self.modal_focus)
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex().flex_col().w(px(520.0)).max_w(px(620.0)).rounded_3xl()
            .bg(rgb(PANEL)).border_1().border_color(rgb(BORDER_STRONG)).shadow_lg().overflow_hidden()
            .child(
                div().flex().flex_col().gap_1().px_5().py_4().bg(rgb(PANEL_ELEVATED)).border_b_1().border_color(rgb(BORDER))
                    .child(
                        div().flex().flex_row().items_center().justify_between().gap_2()
                            .child(div().text_base().font_weight(FontWeight::BOLD).truncate().text_color(rgb(TEXT)).child(format!("编辑模型 · {}", ed.name)))
                            .child(div().px_2().py_0p5().rounded_full().bg(rgb(source_badge.2)).text_xs().text_color(rgb(source_badge.1)).child(source_badge.0)),
                    )
                    .child(div().text_xs().truncate().text_color(rgb(MUTED)).child(probe_info)),
            )
            .child(body)
            .when_some(ed.error.as_ref(), |card, err| {
                card.child(
                    div().mx_5().mb_2().px_3().py_2().rounded_md().bg(rgb(DANGER_BG)).border_1().border_color(rgb(DANGER))
                        .text_xs().text_color(rgb(DANGER)).child(err.clone()),
                )
            })
            .child({
                let cancel = self.button(
                    "modal-cancel",
                    if self.discard_armed { "再次点击放弃" } else { "取消" },
                    cx.listener(|this, _: &ClickEvent, _w, cx| this.close_model_editor(cx)),
                );
                let cancel = if self.discard_armed {
                    cancel.border_color(rgb(DANGER)).text_color(rgb(DANGER))
                } else {
                    cancel
                };
                let cancel = if ed.saving { cancel.opacity(0.6) } else { cancel };
                let save = self.primary_button(
                    "modal-save",
                    if ed.saving { "正在校验保存…" } else { "保存参数" },
                    cx.listener(|this, _: &ClickEvent, _w, cx| this.save_model_editor(cx)),
                );
                let save = if ed.saving { save.opacity(0.6) } else { save };

                div().flex().flex_row().items_center().justify_end().gap_2().px_5().py_3()
                    .bg(rgb(SIDEBAR)).border_t_1().border_color(rgb(BORDER))
                    .when(ed.saving, |row| row.child(loading_dot("modal-save")))
                    .child(cancel)
                    .child(save)
            });

        let root = div()
            .id("model-modal-backdrop")
            .occlude()
            .absolute().top_0().left_0().right_0().bottom_0()
            .flex().items_center().justify_center().p_6()
            .bg(gpui::rgba(0x05070bcc))
            .on_click(cx.listener(|this, _: &ClickEvent, _w, cx| this.close_model_editor(cx)))
            .child(dialog);

        if motion::on() {
            root.with_animation(
                gpui::ElementId::Name("model-modal".into()),
                motion::enter(motion::NORMAL_MS),
                |root, delta| root.opacity(delta),
            )
            .into_any_element()
        } else {
            root.into_any_element()
        }
    }
}
