use super::*;

use super::cards::metric_tile;

impl IveApp {
    /// 输入：移动后端；KMBox / MAKCU 参数只在选中对应后端时出现。
    pub(super) fn input_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let move_label = crate::config::move_method_label(self.cfg.move_method);
        let win32 = self.cfg.move_method == crate::config::MOVE_SENDINPUT;
        let mut move_rows = vec![self.select_row(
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
        )];
        if win32 {
            move_rows.push(self.select_row(
                "Win32 输出",
                "win32_output",
                self.cfg.win32_output,
                if self.cfg.win32_output == 1 { "SendInput" } else { "mouse_event" },
                vec![
                    dropdown::SelectOption::new(0, "mouse_event"),
                    dropdown::SelectOption::new(1, "SendInput"),
                ],
                cx,
            ));
        }
        move_rows.push(self.select_row(
            "瞄准方式",
            "aim_mode",
            self.cfg.aim_mode,
            if self.cfg.aim_mode == 0 { "按住" } else { "切换" },
            vec![
                dropdown::SelectOption::new(0, "按住"),
                dropdown::SelectOption::new(1, "切换"),
            ],
            cx,
        ));
        let move_card = self.group_with_badge(
            "输入驱动与触发模式",
            Some(move_label.to_string()),
            ACCENT,
            move_rows,
        );

        let kmbox_card = self.group_with_badge(
            "KMBox 连接参数",
            Some(format!("{}:{}", self.cfg.kmnet_ip, self.cfg.kmnet_port)),
            ACCENT,
            vec![
                self.text_field("KMBox 地址", "kmnet_ip", &self.cfg.kmnet_ip, "192.168.2.188", cx),
                self.text_field("KMBox 端口", "kmnet_port", &self.cfg.kmnet_port.to_string(), "8088", cx),
                self.text_field("KMBox 授权码", "kmnet_uuid", &self.cfg.kmnet_uuid, "UUID", cx),
                self.text_field("KMBox 发送延时", "kmnet_ms", &self.cfg.kmnet_ms.to_string(), "10", cx),
            ],
        );

        let makcu_card = self.group_with_badge(
            "MAKCU 串口参数",
            Some(format!("COM{} · 115200 8N1", self.cfg.makcu_com_port)),
            ACCENT,
            vec![
                self.text_field("MAKCU 串口", "makcu_com", &self.cfg.makcu_com_port.to_string(), "1（COM1）", cx),
                self.text_field("MAKCU 发送延时", "kmnet_ms", &self.cfg.kmnet_ms.to_string(), "10", cx),
                div().px_3().py_2().text_sm().text_color(rgb(MUTED))
                    .child("串口固定 115200 8N1；发送延时单位 ms，范围 1–50。"),
            ],
        );

        let note = div()
            .flex().flex_col().gap_2().p_4().rounded_3xl()
            .bg(rgba(0xF6_EE_DA_CC)).border_1().border_color(rgba(0x8A_61_1C_33))
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(rgb(WARN)).child("后端说明"))
            .child(
                div().text_sm().text_color(rgb(MUTED))
                    .child("HIDMaestro 依赖原版托管的 HIDMaestro.Core.dll 与共享内存驱动，本仓库不代实现；选择后按 GVInput → Win32 回退，日志会写明原因。"),
            )
            .child(
                div().text_sm().text_color(rgb(MUTED))
                    .child("KMBox 通过 kb.dll（kmNet_*）发送；MAKCU 走串口，命令为 km.move / km.left。外部 HID 使用 0x258A:0x1007 特性报告。"),
            )
            .child(
                div().text_sm().text_color(rgb(MUTED))
                    .child("地址、端口、授权码、串口与延时都手动输入，回车保存；未选择 KMBox / MAKCU 时不显示对应参数。"),
            );

        let hardware = matches!(
            self.cfg.move_method,
            crate::config::MOVE_KMBOX | crate::config::MOVE_MAKCU
        );
        let mut right = Vec::new();
        if self.cfg.move_method == crate::config::MOVE_KMBOX {
            right.push(kmbox_card);
        } else if self.cfg.move_method == crate::config::MOVE_MAKCU {
            right.push(makcu_card);
        }
        right.push(note);

        let delay_tile = hardware.then(|| {
            metric_tile(
                if self.cfg.move_method == crate::config::MOVE_MAKCU {
                    "MAKCU 延时"
                } else {
                    "KMBox 延时"
                },
                format!("{} ms", self.cfg.kmnet_ms),
                TEXT,
            )
        });
        let tiles = 2u16 + u16::from(win32) + u16::from(hardware);
        let summary = div()
            .grid().grid_cols(if stacked { 2 } else { tiles }).gap_2()
            .child(metric_tile("移动后端", move_label, ACCENT))
            .when(win32, |grid| {
                grid.child(metric_tile(
                    "Win32 输出",
                    if self.cfg.win32_output == 1 { "SendInput" } else { "mouse_event" },
                    TEXT,
                ))
            })
            .child(metric_tile("瞄准方式", if self.cfg.aim_mode == 0 { "按住" } else { "切换" }, TEXT))
            .when_some(delay_tile, |grid, tile| grid.child(tile));

        let left = vec![move_card];
        let columns = self.split_columns(left, right, stacked);
        let hotkeys = self.hotkey_body(stacked, cx);
        let content = div().flex().flex_col().gap_6()
            .child(div().grid().grid_cols(1).child(summary))
            .child(columns)
            .child(hotkeys);
        self.card_page("input-scroll", content).into_any_element()
    }
}
