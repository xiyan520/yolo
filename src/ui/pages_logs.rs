use super::*;

use super::cards::metric_tile;

impl IveApp {
    /// 运行日志：顶部摘要 + 玻璃控制台工具栏 + 可滚动圆角日志流。
    pub(super) fn logs_page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let all_lines = crate::log::snapshot(400);
        let info_count = all_lines
            .iter()
            .filter(|l| matches!(l.level, crate::log::Level::Info))
            .count();
        let warn_count = all_lines.len().saturating_sub(info_count);
        let lines: Vec<_> = all_lines
            .iter()
            .filter(|line| match self.log_filter {
                LogFilter::All => true,
                LogFilter::Info => matches!(line.level, crate::log::Level::Info),
                LogFilter::Warn => matches!(line.level, crate::log::Level::Warn),
            })
            .collect();
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let log_path = crate::log::path()
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_else(|| exe_dir.join("ive-rs.log").to_string_lossy().to_string());

        let filter_pill = |id: &'static str, label: String, target: LogFilter| {
            let active = self.log_filter == target;
            self.tactile(
                div()
                    .id(id).tab_stop(true).focusable()
                    .px_3().py_1().rounded_full()
                    .border_1().border_color(rgb(if active { ACCENT } else { TILE_BORDER }))
                    .bg(rgb(if active { ACCENT_SOFT } else { TILE_BG }))
                    .text_xs().font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                    .text_color(rgb(if active { ACCENT } else { MUTED }))
                    .cursor_pointer()
                    .hover(|s| s.border_color(rgb(ACCENT)).text_color(rgb(TEXT))),
                id.into(),
                rgba(0x3C_73_70_1E),
                false,
                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.log_filter = target;
                    cx.notify();
                }),
            )
            .child(label)
        };

        let summary = div()
            .grid().grid_cols(3).gap_3()
            .child(metric_tile("当前视图", format!("{} / {} 条", lines.len(), all_lines.len()), ACCENT))
            .child(metric_tile("常规 INFO", format!("{info_count} 条"), OK))
            .child(metric_tile(
                "告警 WARN",
                format!("{warn_count} 条"),
                if warn_count > 0 { WARN } else { MUTED },
            ));

        let toolbar = div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_3()
            .p_3p5().rounded_3xl().bg(rgb(PANEL_ELEVATED)).border_1().border_color(rgb(BORDER)).shadow_sm()
            .child(
                div().flex().flex_row().flex_wrap().items_center().gap_1p5()
                    .child(filter_pill("logs-filter-all", format!("全部 ({})", all_lines.len()), LogFilter::All))
                    .child(filter_pill("logs-filter-info", format!("INFO ({info_count})"), LogFilter::Info))
                    .child(filter_pill("logs-filter-warn", format!("WARN ({warn_count})"), LogFilter::Warn)),
            )
            .child(
                div().flex().flex_row().flex_wrap().items_center().gap_2()
                    .child(
                        div().max_w(px(260.0)).px_2p5().py_1().rounded_full()
                            .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
                            .text_xs().truncate().text_color(rgb(DIM)).child(log_path),
                    )
                    .child(self.button("logs-refresh", "刷新", cx.listener(|_this, _: &ClickEvent, _w, cx| cx.notify())))
                    .child(
                        self.primary_button(
                            "logs-export",
                            if self.job_active() { "导出中…" } else { "导出日志" },
                            cx.listener(|this, _: &ClickEvent, _w, cx| {
                                if this.armed() {
                                    this.export_logs(cx);
                                }
                            }),
                        )
                        .when(self.job_active(), |button| button.opacity(0.6)),
                    )
                    .child(
                        self.button(
                            "logs-clear",
                            "清空视图",
                            cx.listener(|this, _: &ClickEvent, _w, cx| {
                                crate::log::clear();
                                this.note("内存日志已清空（本地文件保留）", false, cx);
                            }),
                        )
                        .text_color(rgb(DANGER)),
                    ),
            );

        let mut list = div().flex().flex_col().gap_1().p_3();
        if lines.is_empty() {
            list = list.child(
                div().py_10().flex().flex_col().items_center().gap_1p5()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child("当前筛选条件下暂无日志"))
                    .child(div().text_xs().text_color(rgb(DIM)).child("引擎或操作产生的记录会实时出现在此处")),
            );
        }
        for (idx, line) in lines.iter().enumerate() {
            let is_warn = matches!(line.level, crate::log::Level::Warn);
            list = list.child(
                div()
                    .flex().flex_row().items_start().gap_2p5().px_3().py_1p5().rounded_2xl()
                    .bg(rgb(if is_warn {
                        WARN_BG
                    } else if idx % 2 == 1 {
                        TILE_BG
                    } else {
                        SOLID
                    }))
                    .border_1().border_color(rgb(if is_warn { TILE_BORDER } else { SOLID }))
                    .hover(|s| s.border_color(rgb(BORDER_STRONG)))
                    .child(div().w(px(62.0)).flex_shrink_0().text_xs().text_color(rgb(DIM)).child(line.at.clone()))
                    .child(
                        div().w(px(48.0)).flex_shrink_0().flex().items_center().justify_center().px_1p5().py_0p5().rounded_full()
                            .bg(rgb(if is_warn { SOLID } else { ACCENT_SOFT }))
                            .text_xs().font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if is_warn { WARN } else { ACCENT }))
                            .child(line.level.tag()),
                    )
                    .child(
                        div().flex_1().min_w(px(0.0)).text_xs()
                            .text_color(rgb(if is_warn { WARN } else { TEXT }))
                            .child(line.text.clone()),
                    ),
            );
        }

        let console = div()
            .flex().flex_col().flex_1().min_h(px(0.0)).p_2().rounded_3xl()
            .border_1().border_color(rgb(BORDER)).bg(rgb(SOLID)).shadow_sm()
            .child(
                div().id("logs-scroll").flex_1().min_h(px(0.0))
                    .overflow_y_scroll().track_scroll(self.scroll()).scrollbar_width(px(8.0))
                    .child(list),
            );

        div()
            .flex().flex_col().size_full()
            .child(
                div()
                    .flex().flex_col().flex_1().min_h(px(0.0))
                    .w_full().max_w(px(1120.0)).mx_auto()
                    .px_6().py_6().gap_4()
                    .child(summary.flex_shrink_0())
                    .child(toolbar.flex_shrink_0())
                    .child(console),
            )
            .into_any_element()
    }
}
