use super::*;

use super::cards::ratio;

impl IveApp {
    /// 采集推理：抓屏 → 模型 → 类别筛选。
    pub(super) fn capture_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let status = self.shared.status();
        let detection = crate::backend::cached();
        let backend_label = match detection
            .backends
            .iter()
            .find(|backend| backend.device == self.cfg.device)
        {
            Some(backend) if backend.available => backend.name.to_string(),
            Some(backend) => format!("{}（不可用）", backend.name),
            None => "CPU".to_string(),
        };
        let gpu_label = crate::backend::gpu_label(&detection.gpus, self.cfg.gpu_index);

        let device_options: Vec<dropdown::SelectOption> = detection
            .backends
            .iter()
            .map(|b| {
                let detail = if b.available {
                    b.detail.clone()
                } else {
                    format!("不可用 · {}", b.detail)
                };
                dropdown::SelectOption::with_detail(b.device, b.name, detail, !b.available)
            })
            .collect();
        let gpu_options: Vec<dropdown::SelectOption> = if detection.gpus.is_empty() {
            vec![dropdown::SelectOption::new(0, gpu_label.clone())]
        } else {
            detection
                .gpus
                .iter()
                .enumerate()
                .map(|(i, _)| {
                    dropdown::SelectOption::new(
                        i as i32,
                        crate::backend::gpu_label(&detection.gpus, i as i32),
                    )
                })
                .collect()
        };

        let screen = crate::capture::primary_size();
        let level = self.cfg.speed_level();
        let fov_badge = Some(format!(
            "{level} 档 · {:.2}× · 1px ≈ {:.2} counts",
            crate::aim::edge::converge_ratio(level),
            crate::aim::edge::converge_ratio(level),
        ));
        let capture_badge = (status.img_size > 0).then(|| {
            let short = screen.0.min(screen.1).max(64) as usize;
            let cap = crate::engine::scaled_capture_size_for(&self.cfg, status.img_size, short);
            format!("视野 {cap}×{cap}px")
        });

        let capture_card = self.group_with_badge(
            "采集与检测管线",
            capture_badge.clone(),
            ACCENT,
            vec![
                self.toggle_row("启用推理", "infer", self.shared.inferring(), cx),
                self.select_row(
                    "截屏方式",
                    "capture_method",
                    self.cfg.capture_method,
                    match self.cfg.capture_method {
                        1 => "DXGI 桌面复制",
                        2 => "WGC 窗口/显示器",
                        _ => "GDI 中心截取",
                    },
                    vec![
                        dropdown::SelectOption::new(0, "GDI 中心截取"),
                        dropdown::SelectOption::new(1, "DXGI 桌面复制"),
                        dropdown::SelectOption::new(2, "WGC 窗口/显示器"),
                    ],
                    cx,
                ),
                self.text_field(
                    "采集窗口标题",
                    "window_title",
                    &self.cfg.window_title,
                    "空 = 主屏中心",
                    cx,
                ),
                self.select_row(
                    "捕获倍率",
                    "capture_scale",
                    dropdown::scale_value(self.cfg.capture_scale),
                    dropdown::scale_label(self.cfg.capture_scale),
                    dropdown::scale_options(),
                    cx,
                ),
                self.stepper("推理分辨率", "image_size", self.resolution_label(status.img_size), 320, cx),
                self.stepper_bar("置信度", "confidence", format!("{:.2}", self.cfg.confidence), 5, ratio(self.cfg.confidence, 0.05, 0.95), cx),
                self.stepper_bar("帧间隔", "frame", format!("{} ms", self.cfg.frame_interval_ms), 8, ratio(self.cfg.frame_interval_ms as f32, 0.0, 100.0), cx),
                self.stepper_bar("线程延时", "loop_delay", format!("{} ms", self.cfg.loop_delay_ms), 1, ratio(self.cfg.loop_delay_ms as f32, 0.0, 100.0), cx),
            ],
        );

        let backend_card = self.group_with_badge(
            "计算后端与硬件",
            Some(backend_label.clone()),
            ACCENT,
            vec![
                self.select_row("推理后端", "device", self.cfg.device, backend_label.clone(), device_options, cx),
                self.select_row("GPU 适配器", "gpu", self.cfg.gpu_index, gpu_label, gpu_options, cx),
                self.backend_probe_panel(&detection, stacked),
            ],
        );

        let fov_card = self.group_with_badge(
            "FOV 换算与鼠标速率",
            fov_badge.clone(),
            ACCENT,
            vec![
                self.stepper_bar("垂直 FOV", "vfov", format!("{:.1}°", self.cfg.vfov), 5, ratio(self.cfg.vfov, 20.0, 170.0), cx),
                self.stepper_bar("水平速度", "speed_x", format!("{}", self.cfg.speed_x), 50, ratio(self.cfg.speed_x as f32, 50.0, 8000.0), cx),
                self.stepper_bar("垂直速度", "speed_y", format!("{}", self.cfg.speed_y), 50, ratio(self.cfg.speed_y as f32, 50.0, 8000.0), cx),
            ],
        );

        let class_card = self.class_card(cx);

        let left = vec![capture_card, backend_card];
        let right = vec![fov_card, class_card];
        let columns = self.split_columns(left, right, stacked);

        let hero = self.inference_hero(
            capture_badge.as_deref(),
            fov_badge.as_deref(),
            &backend_label,
            stacked,
            cx,
        );
        let content = div().flex().flex_col().gap_6().child(hero).child(columns);
        self.card_page("capture-scroll", content).into_any_element()
    }

    fn class_card(&mut self, cx: &mut Context<Self>) -> Div {
        let (_, classes) = self
            .shared
            .classes
            .lock()
            .map(|filter| (filter.model.clone(), filter.entries.clone()))
            .unwrap_or_default();
        let enabled = classes.iter().filter(|entry| entry.enabled).count();

        let mut list = div()
            .id("capture-class-list")
            .flex().flex_col().gap_1().p_2().rounded_2xl()
            .bg(rgb(0xF6F5F0)).border_1().border_color(rgb(0xE8E7E0))
            .max_h(px(260.0)).overflow_y_scroll();
        if classes.is_empty() {
            list = list.child(
                div().py_3().px_2().text_sm().text_color(rgb(MUTED))
                    .child("还没有类别信息：引擎加载模型后将自动列出模型内嵌类别。"),
            );
        } else {
            for entry in &classes {
                list = list.child(self.class_row(entry, cx));
            }
        }

        let mut rows = vec![
            self.toggle_row("类别筛选启用", "class_filter", self.cfg.class_filter_on, cx),
            div()
                .flex().flex_row().gap_1p5().flex_wrap().p_1p5().rounded_2xl()
                .bg(rgb(0xF6F5F0)).border_1().border_color(rgb(0xE8E7E0))
                .child(self.button("class-all", "全开", cx.listener(|this, _: &ClickEvent, _w, cx| this.batch(ClassBatch::All, cx))))
                .child(self.button("class-none", "全关", cx.listener(|this, _: &ClickEvent, _w, cx| this.batch(ClassBatch::None, cx))))
                .child(self.button("class-enemy", "仅敌方", cx.listener(|this, _: &ClickEvent, _w, cx| this.batch(ClassBatch::Enemy, cx))))
                .child(self.button("class-reapply", "重新应用", cx.listener(|this, _: &ClickEvent, _w, cx| this.refresh_classes(cx)))),
        ];
        if !self.cfg.class_filter_on {
            rows.push(
                div().px_3().py_2().rounded_2xl().bg(rgb(WARN_BG)).border_1().border_color(rgba(0x8A_61_1C_40))
                    .text_sm().text_color(rgb(WARN))
                    .child("类别筛选已关闭：当前模型输出的所有类别都将参与瞄准。"),
            );
        }
        rows.push(div().child(list));

        let badge = (!classes.is_empty()).then(|| format!("{enabled}/{}", classes.len()));
        self.group_with_badge("识别类型筛选", badge, OK, rows)
    }
}
