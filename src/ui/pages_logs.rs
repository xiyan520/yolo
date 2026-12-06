use super::*;

impl IveApp {
    pub(super) fn logs_page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let all_lines = crate::log::snapshot(400);
        let info_count = all_lines.iter().filter(|l| matches!(l.level, crate::log::Level::Info)).count();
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

        let mut list = div().flex().flex_col().gap_0p5().p_3();
        if lines.is_empty() {
            list = list.child(div().p_4().text_sm().text_color(rgb(MUTED)).child("当前筛选下暂无日志"));
        }
        for (idx, line) in lines.iter().enumerate() {
            let is_warn = matches!(line.level, crate::log::Level::Warn);
            list = list.child(
                div()
                    .flex().flex_row().items_start().gap_2p5().px_2p5().py_1().rounded_md()
                    .when(idx % 2 == 1 && !is_warn, |row| row.bg(rgb(SIDEBAR)))
                    .when(is_warn, |row| row.bg(rgb(WARN_BG)))
                    .hover(|s| s.bg(rgb(PANEL_ALT)))
                    .child(div().w(px(60.0)).flex_shrink_0().text_xs().text_color(rgb(DIM)).child(line.at.clone()))
                    .child(
                        div().w(px(46.0)).flex_shrink_0().text_center().px_1().rounded_sm()
                            .bg(rgb(if is_warn { BG } else { PANEL_ALT }))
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

        let filter_btn = |id: &'static str, label: String, target: LogFilter| {
            let active = self.log_filter == target;
            self.button(
                id,
                label,
                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.log_filter = target;
                    cx.notify();
                }),
            )
            .when(active, |btn| {
                btn.border_color(rgb(ACCENT)).bg(rgb(ACCENT_SOFT)).text_color(rgb(ACCENT))
            })
        };

        let toolbar = div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_3()
            .px_4().py_3().border_b_1().border_color(rgb(BORDER)).bg(rgb(PANEL_ALT))
            .child(
                div().flex().flex_col().min_w(px(0.0)).gap_0p5()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child(format!("显示 {} / {} 条记录", lines.len(), all_lines.len())))
                    .child(div().text_xs().truncate().text_color(rgb(MUTED)).child(
                        crate::log::path()
                            .map(|path| path.to_string_lossy().to_string())
                            .unwrap_or_else(|| exe_dir.join("ive-rs.log").to_string_lossy().to_string()),
                    )),
            )
            .child(
                div().flex().flex_row().flex_wrap().items_center().gap_2()
                    .child(filter_btn("logs-filter-all", format!("全部 ({})", all_lines.len()), LogFilter::All))
                    .child(filter_btn("logs-filter-info", format!("INFO ({info_count})"), LogFilter::Info))
                    .child(filter_btn("logs-filter-warn", format!("WARN ({warn_count})"), LogFilter::Warn))
                    .child(div().w(px(1.0)).h(px(18.0)).bg(rgb(BORDER)))
                    .child(self.button("logs-refresh", "刷新", cx.listener(|_this, _: &ClickEvent, _w, cx| cx.notify())))
                    .child(self.button("logs-export", "导出", cx.listener(|this, _: &ClickEvent, _w, cx| {
                        if !this.armed() {
                            return;
                        }
                        let stamp = crate::log::format_unix(
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_secs() as i64)
                                .unwrap_or(0),
                        )
                        .replace([':', ' '], "-");
                        let stem = crate::log::path()
                            .and_then(|path| {
                                path.file_stem()
                                    .map(|stem| stem.to_string_lossy().to_string())
                            })
                            .unwrap_or_else(|| "ive-rs".to_string());
                        let default_name = format!("{stem}-{stamp}.log");
                        let Some(target) = rfd::FileDialog::new()
                            .set_title("导出日志")
                            .set_file_name(&default_name)
                            .add_filter("日志", &["log", "txt"])
                            .save_file()
                        else {
                            return;
                        };
                        match crate::log::export(&target) {
                            Ok(bytes) => this.note(format!("已导出 {} 字节 → {}", bytes, target.display()), false, cx),
                            Err(err) => this.note(format!("导出失败：{err}"), true, cx),
                        }
                    })))
                    .child(self.button("logs-clear", "清空", cx.listener(|this, _: &ClickEvent, _w, cx| {
                        crate::log::clear();
                        this.note("日志已清空（文件保留）", false, cx);
                    }))),
            );

        div()
            .flex().flex_col().size_full().p_5()
            .child(
                div()
                    .flex().flex_col().flex_1().min_h(px(0.0)).rounded_lg()
                    .border_1().border_color(rgb(BORDER)).bg(rgb(PANEL)).shadow_sm().overflow_hidden()
                    .child(toolbar.flex_shrink_0())
                    .child(
                        div().id("logs-scroll").flex_1().min_h(px(0.0))
                            .overflow_y_scroll().track_scroll(&self.logs_scroll).scrollbar_width(px(8.0))
                            .child(list),
                    ),
            )
            .into_any_element()
    }
}
