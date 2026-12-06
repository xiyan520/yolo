use super::*;

use super::cards::ratio;

impl IveApp {
    pub(super) fn inference_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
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
        // 移动速度只体现为档位/收敛比，不再是 px→count 的换算系数。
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

        let move_label = crate::config::move_method_label(self.cfg.move_method);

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

        let driver_card = self.group_with_badge(
            "输入驱动与触发模式",
            Some(move_label.to_string()),
            ACCENT,
            vec![
                self.select_row(
                    "移动方式",
                    "move",
                    self.cfg.move_method,
                    move_label,
                    vec![
                        dropdown::SelectOption::new(crate::config::MOVE_SENDINPUT, "Win32"),
                        dropdown::SelectOption::new(crate::config::MOVE_GHUB, "G HUB"),
                        dropdown::SelectOption::new(crate::config::MOVE_KMBOX, "KMBox"),
                        dropdown::SelectOption::new(crate::config::MOVE_MAKCU, "MAKCU"),
                        dropdown::SelectOption::new(crate::config::MOVE_GVINPUT, "GVInput"),
                        dropdown::SelectOption::new(crate::config::MOVE_HIDMAESTRO, "HIDMaestro"),
                        dropdown::SelectOption::new(crate::config::MOVE_EXTERNAL_HID, "外部 HID"),
                    ],
                    cx,
                ),
                self.stepper(
                    "KMBox/MAKCU 延时",
                    "kmnet_ms",
                    format!("{} ms", self.cfg.kmnet_ms),
                    1,
                    cx,
                ),
                self.stepper(
                    "MAKCU 串口",
                    "makcu_com",
                    format!("COM{}", self.cfg.makcu_com_port),
                    1,
                    cx,
                ),
                self.select_row(
                    "Win32 输出",
                    "win32_output",
                    self.cfg.win32_output,
                    if self.cfg.win32_output == 1 { "SendInput" } else { "mouse_event（原版）" },
                    vec![
                        dropdown::SelectOption::new(0, "mouse_event（原版）"),
                        dropdown::SelectOption::new(1, "SendInput"),
                    ],
                    cx,
                ),
                self.select_row(
                    "瞄准方式",
                    "aim_mode",
                    self.cfg.aim_mode,
                    if self.cfg.aim_mode == 0 { "按住" } else { "切换" },
                    vec![
                        dropdown::SelectOption::new(0, "按住"),
                        dropdown::SelectOption::new(1, "切换"),
                    ],
                    cx,
                ),
                self.toggle_row("双键自瞄（热键1+2）", "dual_aim", self.cfg.dual_aim, cx),
            ],
        );

        let range_card = self.group_with_badge(
            "自瞄搜索范围",
            Some(self.range_label(self.cfg.range_hotkey1)),
            MUTED,
            vec![
                self.stepper_bar("热键1范围", "range1", self.range_label(self.cfg.range_hotkey1), 1, ratio(self.cfg.range_hotkey1 as f32, 10.0, 200.0), cx),
                self.stepper_bar("热键2范围", "range2", self.range_label(self.cfg.range_hotkey2), 1, ratio(self.cfg.range_hotkey2 as f32, 10.0, 200.0), cx),
                self.stepper_bar("狙击范围", "sniper_range", self.range_label(self.cfg.sniper_range), 1, ratio(self.cfg.sniper_range as f32, 10.0, 200.0), cx),
                self.stepper_bar("扳机范围", "trigger_range", self.range_label(self.cfg.trigger_range), 1, ratio(self.cfg.trigger_range as f32, 10.0, 200.0), cx),
            ],
        );

        let forced_part = match self.cfg.switch_mode {
            1 => 4,
            2 => 0,
            3 => -5,
            _ => self.cfg.aim_part,
        };
        let part_badge = if self.cfg.switch_mode != 0 {
            format!("强制 {} · 覆盖单独设置", crate::aim::part_label(forced_part))
        } else if self.cfg.dual_aim && self.cfg.aim_part2_follow {
            format!("{} · 热键2 跟随热键1", crate::aim::part_label(self.cfg.aim_part))
        } else {
            crate::aim::part_label(self.cfg.aim_part).to_string()
        };
        let tracking_card = self.group_with_badge(
            "部位与跟踪动力学",
            Some(part_badge),
            OK,
            vec![
                self.stepper_bar("瞄准部位", "aim_part", format!("{} · {}", self.cfg.aim_part, crate::aim::part_label(self.cfg.aim_part)), 1, ratio(self.cfg.aim_part as f32, -5.0, 5.0), cx),
                self.stepper_bar("瞄准部位2", "aim_part2", format!("{} · {}", self.cfg.aim_part2, crate::aim::part_label(self.cfg.aim_part2)), 1, ratio(self.cfg.aim_part2 as f32, -5.0, 5.0), cx),
                self.stepper_bar("狙击部位", "sniper_part", format!("{} · {}", self.cfg.sniper_part, crate::aim::part_label(self.cfg.sniper_part)), 1, ratio(self.cfg.sniper_part as f32, -5.0, 5.0), cx),
                self.toggle_row("瞄准部位2跟随", "aim_part2_follow", self.cfg.aim_part2_follow, cx),
                self.toggle_row("狙击部位跟随", "sniper_follow", self.cfg.sniper_follow, cx),
                self.select_row(
                    "强制部位",
                    "switch_mode",
                    self.cfg.switch_mode,
                    match self.cfg.switch_mode {
                        1 => "强制头",
                        2 => "强制中心",
                        3 => "强制腿",
                        _ => "关闭",
                    },
                    vec![
                        dropdown::SelectOption::new(0, "关闭"),
                        dropdown::SelectOption::new(1, "强制头"),
                        dropdown::SelectOption::new(2, "强制中心"),
                        dropdown::SelectOption::new(3, "强制腿"),
                    ],
                    cx,
                ),
                self.stepper_bar("瞄准死区", "deadzone", format!("{} px", self.cfg.aim_deadzone), 1, ratio(self.cfg.aim_deadzone as f32, 0.0, 32.0), cx),
                self.stepper_bar("最大步长", "max_step", if self.cfg.aim_max_step > 0 { format!("{}", self.cfg.aim_max_step) } else { "不限".to_string() }, 10, ratio(self.cfg.aim_max_step as f32, 0.0, 400.0), cx),
                self.stepper_bar("水平偏移", "offset_x", format!("{}", self.cfg.offset_x), 1, ratio(self.cfg.offset_x as f32, -5.0, 5.0), cx),
            ],
        );

        let left = vec![capture_card, backend_card, fov_card];
        let right = vec![driver_card, range_card, tracking_card];
        let columns = self.split_columns(left, right, stacked);

        let hero = self.inference_hero(
            capture_badge.as_deref(),
            fov_badge.as_deref(),
            &backend_label,
            stacked,
            cx,
        );
        let content = div().flex().flex_col().gap_4().child(hero).child(columns);
        self.card_page("inference-scroll", &self.inference_scroll, content)
            .into_any_element()
    }
}
