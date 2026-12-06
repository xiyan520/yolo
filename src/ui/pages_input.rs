use super::*;

use super::cards::metric_tile;

impl IveApp {
    /// 输入：移动后端与 KMBox / MAKCU 连接参数。
    pub(super) fn input_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let move_label = crate::config::move_method_label(self.cfg.move_method);
        let move_card = self.group_with_badge(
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
                self.slider_row("KMBox/MAKCU 延时", "kmnet_ms", self.cfg.kmnet_ms as f32, SliderSpec::integer(1, 50, " ms"), false, cx),
                self.slider_row("MAKCU 串口", "makcu_com", self.cfg.makcu_com_port as f32, SliderSpec::integer(1, 256, "").with_prefix("COM"), false, cx),
            ],
        );

        let network_card = self.group_with_badge(
            "KMBox 网络参数",
            Some(format!("{}:{}", self.cfg.kmnet_ip, self.cfg.kmnet_port)),
            ACCENT,
            vec![
                self.text_field("KMBox 地址", "kmnet_ip", &self.cfg.kmnet_ip, "192.168.2.188", cx),
                self.slider_row("KMBox 端口", "kmnet_port", self.cfg.kmnet_port as f32, SliderSpec::integer(1, 65535, ""), false, cx),
                self.text_field("KMBox 授权码", "kmnet_uuid", &self.cfg.kmnet_uuid, "UUID", cx),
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
                    .child("KMBox 通过 kb.dll（kmNet_*）发送；MAKCU 走串口 115200 8N1，命令为 km.move / km.left。外部 HID 使用 0x258A:0x1007 特性报告。"),
            );

        let summary = div()
            .grid().grid_cols(if stacked { 2 } else { 4 }).gap_2()
            .child(metric_tile("移动后端", move_label, ACCENT))
            .child(metric_tile("Win32 输出", if self.cfg.win32_output == 1 { "SendInput" } else { "mouse_event" }, TEXT))
            .child(metric_tile("瞄准方式", if self.cfg.aim_mode == 0 { "按住" } else { "切换" }, TEXT))
            .child(metric_tile("节拍", format!("{} ms", self.cfg.kmnet_ms), TEXT));

        let left = vec![move_card];
        let right = vec![network_card, note];
        let columns = self.split_columns(left, right, stacked);
        let content = div().flex().flex_col().gap_6()
            .child(div().grid().grid_cols(1).child(summary))
            .child(columns);
        self.card_page("input-scroll", content).into_any_element()
    }
}
