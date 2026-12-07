use super::*;

/// 指标磁贴：小标签 + 粗体读数。卡片与总览区共用同一套视觉规范。
pub(super) fn metric_tile(label: &'static str, value: impl Into<SharedString>, color: u32) -> Div {
    div()
        .flex().flex_col().gap_1().px_3p5().py_2p5().rounded_2xl()
        .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
        .hover(|s| s.border_color(rgb(BORDER_STRONG)).bg(rgb(SOLID)))
        .child(div().text_xs().text_color(rgb(DIM)).child(label))
        .child(
            div().text_base().font_weight(FontWeight::SEMIBOLD).truncate()
                .text_color(rgb(color)).child(value.into()),
        )
}

/// 首页大号遥测磁贴：带副标题说明的视觉仪表块。
pub(super) fn telemetry_tile(
    label: &'static str,
    value: impl Into<SharedString>,
    sub: impl Into<SharedString>,
    accent_bar: u32,
    value_color: u32,
) -> Div {
    div()
        .flex().flex_col().justify_between().gap_1p5().p_3p5().rounded_2xl()
        .bg(rgb(SOLID)).border_1().border_color(rgb(BORDER))
        .shadow_sm()
        .hover(|s| s.border_color(rgb(BORDER_STRONG)))
        .child(
            div().flex().flex_row().items_center().justify_between().gap_2()
                .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(rgb(MUTED)).child(label))
                .child(div().w(px(14.0)).h(px(3.0)).rounded_full().bg(rgb(accent_bar))),
        )
        .child(
            div().text_xl().font_weight(FontWeight::BOLD).truncate()
                .text_color(rgb(value_color)).child(value.into()),
        )
        .child(div().text_xs().truncate().text_color(rgb(DIM)).child(sub.into()))
}

/// 状态胶囊：圆点 + 文本。页头与总览卡共用。
pub(super) fn status_pill(text: impl Into<SharedString>, fg: u32, bg: u32) -> Div {
    div()
        .flex().flex_row().items_center().gap_1p5().px_3().py_1().rounded_full()
        .bg(rgb(bg)).border_1().border_color(rgba(0x20_29_29_18))
        .child(div().size_2().rounded_full().bg(rgb(fg)))
        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(fg)).child(text.into()))
}

impl IveApp {
    pub(super) fn group_with_badge(
        &self,
        title: &'static str,
        badge: Option<String>,
        badge_color: u32,
        rows: Vec<Div>,
    ) -> Div {
        let scene = super::glass::GlassScene::Paper;
        let id = SharedString::from(format!("{}:{title}", self.page.label()));
        let mat = self.glass_material(scene, id.clone());
        div()
            .relative().flex().flex_col().gap_2p5().p_5().rounded_3xl()
            .bg(rgba(0xFA_FC_FC_EE)).border_1().border_color(rgb(BORDER)).shadow_sm()
            .child(self.glass_card_surface(id, mat))
            .child(
                div().flex().flex_row().items_center().justify_between().pb_2p5()
                    .child(
                        div().flex().flex_row().items_center().gap_2p5()
                            .child(div().w(px(3.5)).h(px(16.0)).rounded_full().bg(rgb(ACCENT)))
                            .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child(title)),
                    )
                    .when_some(badge, |header, text| {
                        header.child(
                            div().px_2p5().py_1().rounded_full()
                                .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
                                .text_xs().font_weight(FontWeight::MEDIUM).text_color(rgb(badge_color)).child(text),
                        )
                    }),
            )
            .child(div().h(px(1.0)).w_full().bg(rgb(TILE_BORDER)).mb_0p5())
            .children(rows)
    }

    pub(super) fn split_columns(
        &self,
        left_cards: Vec<Div>,
        right_cards: Vec<Div>,
        stacked: bool,
    ) -> Div {
        if stacked {
            div().flex().flex_col().gap_6().children(left_cards).children(right_cards)
        } else {
            div()
                .flex().flex_row().items_start().gap_6()
                .child(div().flex().flex_col().flex_1().min_w(px(0.0)).gap_6().children(left_cards))
                .child(div().flex().flex_col().flex_1().min_w(px(0.0)).gap_6().children(right_cards))
        }
    }

    /// Page body: centred reading column, max width 1120 px.
    pub(super) fn card_page(&self, id: &'static str, content: Div) -> gpui::Stateful<Div> {
        div()
            .id(id)
            .size_full()
            .overflow_y_scroll()
            .track_scroll(self.scroll())
            .scrollbar_width(px(8.0))
            .child(
                div()
                    .w_full().max_w(px(1120.0)).mx_auto()
                    .px_6().py_6()
                    .child(content),
            )
    }

    /// `50% · r80px`: the percentage alone means nothing without the capture side.
    pub(super) fn range_label(&self, percent: i32) -> String {
        let size = self.shared.status().img_size.max(1) as f32;
        let effective = percent.clamp(10, 200) as f32;
        let radius = size * effective / 100.0 * 0.5;
        if percent < 10 {
            format!("{percent}%（按10）r{radius:.0}")
        } else {
            format!("{percent}% · r{radius:.0}px")
        }
    }
}
