use super::*;

impl IveApp {
    /// 输入与热键：顶部状态链 + 全宽驱动/硬件工作卡 + 均衡双栏热键矩阵。
    pub(super) fn input_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let move_label = crate::config::move_method_label(self.cfg.move_method);
        let aim2_conflict = self.cfg.key_aim2 > 0 && self.cfg.key_aim2 == self.cfg.key_aim1;
        let sniper_conflict = self.cfg.key_aim3 > 0
            && (self.cfg.key_aim3 == self.cfg.key_aim1 || self.cfg.key_aim3 == self.cfg.key_aim2);
        let has_issue = aim2_conflict || sniper_conflict;

        let top_bar = self.input_top_bar(move_label, has_issue, cx);
        let driver_card = self.input_driver_card(move_label, stacked, cx);
        let hotkeys = self.hotkey_body(stacked, cx);

        let content = div()
            .flex().flex_col().gap_5()
            .child(top_bar)
            .child(driver_card)
            .child(hotkeys);
        self.card_page("input-scroll", content).into_any_element()
    }

    fn input_top_bar(
        &self,
        move_label: &'static str,
        has_issue: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let chip = |text: String, fg: u32, bg: u32, border: u32| {
            div()
                .px_3().py_1().rounded_full()
                .bg(rgb(bg)).border_1().border_color(rgb(border))
                .text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(fg))
                .child(text)
        };
        let backend_text = match self.cfg.move_method {
            crate::config::MOVE_SENDINPUT => format!(
                "{move_label} · {}",
                if self.cfg.win32_output == 1 { "SendInput" } else { "mouse_event" }
            ),
            crate::config::MOVE_KMBOX => format!("{move_label} · {} ms", self.cfg.kmnet_ms),
            crate::config::MOVE_MAKCU => format!("{move_label} · COM{}", self.cfg.makcu_com_port),
            _ => move_label.to_string(),
        };
        let cycle_text = match self.cfg.aim_hotkey_cycle {
            1 => "仅热键1",
            2 => "仅热键2",
            _ => "双键循环",
        };
        let capturing = self.capturing.get();

        div()
            .flex().flex_row().flex_wrap().items_center().justify_between().gap_3()
            .px_4().py_3().rounded_3xl()
            .bg(rgb(SOLID)).border_1().border_color(rgb(BORDER)).shadow_sm()
            .child(
                div().flex().flex_row().flex_wrap().items_center().gap_2()
                    .child(chip(format!("驱动 {backend_text}"), ACCENT, ACCENT_SOFT, BORDER_STRONG))
                    .child(chip(
                        format!("触发 {} · {cycle_text}", if self.cfg.aim_mode == 0 { "按住" } else { "切换" }),
                        MUTED,
                        TILE_BG,
                        TILE_BORDER,
                    ))
                    .child(chip(
                        if has_issue { "热键存在重复" } else { "热键链路正常" }.to_string(),
                        if has_issue { WARN } else { OK },
                        if has_issue { WARN_BG } else { OK_BG },
                        TILE_BORDER,
                    )),
            )
            .when_some(capturing, |bar, slot| {
                bar.child(
                    div().flex().flex_row().items_center().gap_2()
                        .child(chip(format!("正在监听：{}", slot.label()), ACCENT, ACCENT_SOFT, ACCENT))
                        .child(
                            self.button(
                                "input-cancel-capture",
                                "取消监听",
                                cx.listener(|this, _: &ClickEvent, _w, cx| this.cancel_hotkey_capture(cx)),
                            )
                            .text_color(rgb(DANGER)),
                        ),
                )
            })
    }

    fn input_driver_card(&self, move_label: &str, stacked: bool, cx: &mut Context<Self>) -> Div {
        let backends = [
            (crate::config::MOVE_SENDINPUT, "Win32", "系统原生鼠标事件"),
            (crate::config::MOVE_GHUB, "G HUB", "罗技内核接口"),
            (crate::config::MOVE_KMBOX, "KMBox", "网络硬件盒子"),
            (crate::config::MOVE_MAKCU, "MAKCU", "串口双芯硬件"),
            (crate::config::MOVE_GVINPUT, "GVInput", "虚拟驱动输入"),
            (crate::config::MOVE_HIDMAESTRO, "HIDMaestro", "回退 GVInput/Win32"),
            (crate::config::MOVE_EXTERNAL_HID, "外部 HID", "0x258A 特性报告"),
        ];
        let mut backend_grid = div().grid().grid_cols(if stacked { 2 } else { 4 }).gap_2();
        for (method, name, sub) in backends {
            let active = self.cfg.move_method == method;
            let id = SharedString::from(format!("input-move-{method}"));
            let tile = div()
                .id(id.clone()).tab_stop(true).focusable()
                .flex().flex_col().gap_1().p_3().rounded_2xl()
                .border_1()
                .border_color(rgb(if active { ACCENT } else { TILE_BORDER }))
                .bg(rgb(if active { ACCENT_SOFT } else { TILE_BG }))
                .cursor_pointer()
                .hover(|s| s.border_color(rgb(ACCENT)))
                .focus(|s| s.border_2().border_color(rgb(FOCUS)))
                .child(
                    div().flex().flex_row().items_center().justify_between().gap_1()
                        .child(
                            div().text_xs().font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if active { ACCENT } else { TEXT })).child(name),
                        )
                        .child(div().size_2().rounded_full().bg(rgb(if active { ACCENT } else { BORDER_STRONG }))),
                )
                .child(div().text_xs().truncate().text_color(rgb(MUTED)).child(sub));
            backend_grid = backend_grid.child(self.tactile(
                tile,
                id,
                rgba(0x3C_73_70_1E),
                false,
                cx.listener(move |this, _: &ClickEvent, _w, cx| {
                    this.select_choice("move", method, cx);
                }),
            ));
        }

        let trigger_panel = div()
            .flex().flex_col().gap_2p5().p_3p5().rounded_2xl()
            .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(MUTED)).child("瞄准触发方式与热键循环"))
            .child(self.pill_grid(
                "input-aim-mode",
                2,
                self.cfg.aim_mode,
                &[(0, "按住自瞄"), (1, "按一下切换")],
                |mode, this, cx| this.select_choice("aim_mode", mode, cx),
                cx,
            ))
            .child(self.pill_grid(
                "input-aim-cycle",
                3,
                self.cfg.aim_hotkey_cycle,
                &[(1, "仅热键1"), (2, "仅热键2"), (3, "双键循环")],
                |cycle, this, cx| this.select_choice("aim_hotkey_cycle", cycle, cx),
                cx,
            ));

        let detail_panel = match self.cfg.move_method {
            crate::config::MOVE_SENDINPUT => div()
                .flex().flex_col().gap_2p5().p_3p5().rounded_2xl()
                .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(MUTED)).child("Win32 输出接口"))
                .child(self.pill_grid(
                    "input-win32-out",
                    2,
                    self.cfg.win32_output,
                    &[(0, "mouse_event（兼容高）"), (1, "SendInput（标准接口）")],
                    |out, this, cx| this.select_choice("win32_output", out, cx),
                    cx,
                ))
                .child(div().text_xs().text_color(rgb(DIM)).child("无需外设驱动，直接使用 Windows 桌面相对位移合成。")),
            crate::config::MOVE_KMBOX => div()
                .flex().flex_col().gap_1p5().p_3p5().rounded_2xl()
                .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(MUTED)).child("KMBox 网络连接参数（kb.dll · kmNet_*）"))
                .child(self.text_field("IP 地址", "kmnet_ip", &self.cfg.kmnet_ip, "192.168.2.188", cx))
                .child(self.text_field("端口", "kmnet_port", &self.cfg.kmnet_port.to_string(), "8088", cx))
                .child(self.text_field("授权码", "kmnet_uuid", &self.cfg.kmnet_uuid, "UUID", cx))
                .child(self.text_field("发送延时", "kmnet_ms", &self.cfg.kmnet_ms.to_string(), "10", cx)),
            crate::config::MOVE_MAKCU => div()
                .flex().flex_col().gap_1p5().p_3p5().rounded_2xl()
                .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(MUTED)).child("MAKCU 串口参数（115200 8N1 · km.move / km.left）"))
                .child(self.text_field("串口号", "makcu_com", &self.cfg.makcu_com_port.to_string(), "1（COM1）", cx))
                .child(self.text_field("发送延时", "kmnet_ms", &self.cfg.kmnet_ms.to_string(), "10", cx))
                .child(div().text_xs().text_color(rgb(DIM)).child("发送延时单位 ms（范围 1–50），输入后回车或失焦自动保存。")),
            crate::config::MOVE_HIDMAESTRO => div()
                .flex().flex_col().gap_2().p_3p5().rounded_2xl()
                .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(WARN)).child("HIDMaestro 回退说明"))
                .child(div().text_xs().text_color(rgb(MUTED)).child("HIDMaestro 依赖原版托管驱动（HIDMaestro.Core.dll），未就绪时引擎自动按 GVInput → Win32 回退并在日志写明原因。")),
            _ => div()
                .flex().flex_col().gap_2().p_3p5().rounded_2xl()
                .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(MUTED)).child(format!("{move_label} 驱动就绪说明")))
                .child(div().text_xs().text_color(rgb(MUTED)).child("外部 HID 使用 0x258A:0x1007 特性报告；G HUB 与 GVInput 通过本地设备接口转发。无额外连接字段需要配置。")),
        };

        let bottom_grid = div()
            .grid().grid_cols(if stacked { 1 } else { 2 }).gap_3().items_start()
            .child(trigger_panel)
            .child(detail_panel);

        self.group_with_badge(
            "鼠标输出后端与连接参数",
            Some(move_label.to_string()),
            ACCENT,
            vec![backend_grid, bottom_grid],
        )
    }
}
