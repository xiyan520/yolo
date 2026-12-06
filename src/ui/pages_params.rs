use super::*;

use super::cards::{metric_tile, status_pill};

fn key_priority_chip(role: &'static str, vk: i32) -> Div {
    let active = vk > 0;
    div()
        .flex().flex_row().items_center().gap_1p5().px_2().py_1().rounded_md()
        .bg(rgb(BG)).border_1().border_color(rgb(if active { BORDER_STRONG } else { BORDER }))
        .child(div().text_xs().text_color(rgb(DIM)).child(role))
        .child(
            div().text_xs().font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(if active { ACCENT } else { DIM }))
                .child(crate::input::vk_name(vk)),
        )
}

impl IveApp {
    pub(super) fn params_page(&mut self, stacked: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let aim2_conflict = self.cfg.key_aim2 > 0 && self.cfg.key_aim2 == self.cfg.key_aim1;
        let aim2_left = self.cfg.key_aim2 == 1;
        let sniper_conflict = self.cfg.key_aim3 > 0
            && (self.cfg.key_aim3 == self.cfg.key_aim1 || self.cfg.key_aim3 == self.cfg.key_aim2);
        let has_issue = aim2_conflict || sniper_conflict;

        let basic_card = self.group_with_badge(
            "核心基础参数",
            Some("全局实时".into()),
            ACCENT,
            vec![
                self.slider_row(
                    "推理分辨率",
                    "image_size",
                    self.cfg.image_size as f32,
                    SliderSpec::new(0.0, 1280.0, 320.0, 0, " px").with_zero_label("自动"),
                    false,
                    cx,
                ),
                self.toggle_row("类别筛选", "class_filter", self.cfg.class_filter_on, cx),
                self.slider_row("水平偏移", "offset_x", self.cfg.offset_x as f32, SliderSpec::new(-5.0, 5.0, 1.0, 0, " px"), false, cx),
                self.slider_row("帧间隔", "frame", self.cfg.frame_interval_ms as f32, SliderSpec::integer(0, 100, " ms"), false, cx),
            ],
        );

        let combat_card = self.group_with_badge(
            "瞄准与战斗热键",
            Some(if has_issue { "待处理".into() } else { "就绪".into() }),
            if has_issue { WARN } else { OK },
            vec![
                self.hotkey_row("自瞄热键1（主）", self.cfg.key_aim1, CaptureSlot::Aim1, cx),
                self.hotkey_row("自瞄热键2（副）", self.cfg.key_aim2, CaptureSlot::Aim2, cx),
                self.hotkey_row("狙击枪热键", self.cfg.key_aim3, CaptureSlot::Aim3, cx),
                self.hotkey_row("压枪热键", self.cfg.key_recoil, CaptureSlot::Recoil, cx),
                self.hotkey_row("扳机热键", self.cfg.key_trigger, CaptureSlot::Trigger, cx),
            ],
        );

        let adjust_card = self.group_with_badge(
            "部位与偏移微调键",
            Some("实机热调".into()),
            ACCENT,
            vec![
                self.hotkey_row("切换部位热键", self.cfg.key_switch_part, CaptureSlot::SwitchPart, cx),
                self.hotkey_row("部位上 (小键盘/↑)", self.cfg.key_part_up, CaptureSlot::KeyPartUp, cx),
                self.hotkey_row("部位下 (小键盘/↓)", self.cfg.key_part_down, CaptureSlot::KeyPartDown, cx),
                self.hotkey_row("偏移左 (小键盘/←)", self.cfg.key_offset_left, CaptureSlot::KeyOffsetLeft, cx),
                self.hotkey_row("偏移右 (小键盘/→)", self.cfg.key_offset_right, CaptureSlot::KeyOffsetRight, cx),
                self.hotkey_row("速度增加（+50）", self.cfg.key_speed_up, CaptureSlot::SpeedUp, cx),
                self.hotkey_row("速度减少（-50）", self.cfg.key_speed_down, CaptureSlot::SpeedDown, cx),
            ],
        );

        let system_card = self.group_with_badge(
            "全局控制快捷键",
            Some("系统热键".into()),
            MUTED,
            vec![
                self.hotkey_row("窗口隐藏/恢复", self.cfg.key_f9, CaptureSlot::KeyF9, cx),
                self.hotkey_row("推理开关", self.cfg.key_f10, CaptureSlot::KeyF10, cx),
                self.hotkey_row("保存并退出", self.cfg.key_f4, CaptureSlot::KeyF4, cx),
            ],
        );

        let mut checks = Vec::new();
        if aim2_conflict {
            checks.push(self.diag_badge("热键2 与 热键1 重复：将按主热键优先级处理", WARN, WARN_BG));
        }
        if aim2_left {
            checks.push(self.diag_badge(
                "自瞄热键2 绑定左键：会与开火共用；扳机自动开火时忽略",
                WARN,
                WARN_BG,
            ));
        }
        if sniper_conflict {
            checks.push(self.diag_badge(
                "狙击热键与热键1/2 相同：按住时按狙击部位优先，普通部位会被覆盖",
                WARN,
                WARN_BG,
            ));
        }
        if !has_issue && !aim2_left {
            checks.push(self.diag_badge("所有战斗与控制热键均无冲突，优先级链完整", OK, OK_BG));
        }
        let diag_card = self.group("键位检查诊断", checks);

        let left = vec![basic_card, combat_card];
        let right = vec![adjust_card, system_card, diag_card];
        let columns = self.split_columns(left, right, stacked);

        let content = div().flex().flex_col().gap_6().child(columns);
        self.card_page("params-scroll", content).into_any_element()
    }

    /// 首页的键位总览（原参数页顶部 Hero）。
    pub(super) fn keys_hero(&self, stacked: bool) -> Div {
        let status = self.shared.status();
        let aim2_conflict = self.cfg.key_aim2 > 0 && self.cfg.key_aim2 == self.cfg.key_aim1;
        let sniper_conflict = self.cfg.key_aim3 > 0
            && (self.cfg.key_aim3 == self.cfg.key_aim1 || self.cfg.key_aim3 == self.cfg.key_aim2);
        let has_issue = aim2_conflict || sniper_conflict;
        let recoil_left = self.cfg.key_recoil == 1;
        let all_keys = [
            self.cfg.key_aim1,
            self.cfg.key_aim2,
            self.cfg.key_aim3,
            self.cfg.key_recoil,
            self.cfg.key_trigger,
            self.cfg.key_switch_part,
            self.cfg.key_part_up,
            self.cfg.key_part_down,
            self.cfg.key_offset_left,
            self.cfg.key_offset_right,
            self.cfg.key_f9,
            self.cfg.key_f10,
            self.cfg.key_f4,
            self.cfg.key_speed_up,
            self.cfg.key_speed_down,
        ];
        let bound_count = all_keys.iter().filter(|&&k| k > 0).count();
        let (state_text, state_fg, state_bg) = if has_issue {
            ("检测到键位冲突或缺失", WARN, WARN_BG)
        } else if recoil_left {
            ("压枪热键=左键：按住开火即压枪", ACCENT, PANEL)
        } else {
            ("键位配置正常", OK, OK_BG)
        };

        div()
            .flex().flex_col().gap_3().p_5().rounded_3xl()
            .bg(rgb(PANEL_ELEVATED)).border_1().border_color(rgb(BORDER_STRONG)).shadow_md()
            .child(
                div().flex().flex_row().flex_wrap().items_center().justify_between().gap_2()
                    .pb_3().border_b_1().border_color(rgb(BORDER))
                    .child(
                        div().flex().flex_row().flex_wrap().items_center().gap_2()
                            .child(div().w(px(3.0)).h(px(14.0)).rounded_full().bg(rgb(ACCENT)))
                            .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child("参数与键位总览"))
                            .child(status_pill(state_text, state_fg, state_bg)),
                    )
                    .child(
                        div().px_2p5().py_1().rounded_full().bg(rgb(PANEL)).border_1().border_color(rgb(BORDER))
                            .text_xs().text_color(rgb(ACCENT))
                            .child(format!("已绑定 {}/{} 快捷键", bound_count, all_keys.len())),
                    ),
            )
            .child(
                div().grid().grid_cols(if stacked { 2 } else { 4 }).gap_2()
                    .child(metric_tile("推理分辨率", self.resolution_label(status.img_size), ACCENT))
                    .child(metric_tile(
                        "类别筛选",
                        if self.cfg.class_filter_on { "已开启" } else { "已关闭" },
                        if self.cfg.class_filter_on { OK } else { MUTED },
                    ))
                    .child(metric_tile("水平偏移", format!("{} px", self.cfg.offset_x), TEXT))
                    .child(metric_tile("帧间隔", format!("{} ms", self.cfg.frame_interval_ms), TEXT)),
            )
            .child(
                div().flex().flex_row().flex_wrap().items_center().justify_between().gap_2()
                    .p_2p5().rounded_2xl().bg(rgb(PANEL)).border_1().border_color(rgb(BORDER))
                    .child(
                        div().flex().flex_row().flex_wrap().items_center().gap_1p5()
                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(MUTED)).mr_1().child("触发优先级"))
                            .child(key_priority_chip("1 扳机", self.cfg.key_trigger))
                            .child(div().text_xs().text_color(rgb(DIM)).child("›"))
                            .child(key_priority_chip("2 狙击", self.cfg.key_aim3))
                            .child(div().text_xs().text_color(rgb(DIM)).child("›"))
                            .child(key_priority_chip("3 主自瞄", self.cfg.key_aim1))
                            .child(div().text_xs().text_color(rgb(DIM)).child("›"))
                            .child(key_priority_chip("4 副自瞄", self.cfg.key_aim2)),
                    )
                    .child(div().text_xs().text_color(rgb(DIM)).child("点击「设置」后按下键盘或鼠标按键即可捕获绑定")),
            )
    }

    fn diag_badge(&self, text: &'static str, fg: u32, bg: u32) -> Div {
        div()
            .flex().flex_row().items_center().gap_2().px_3().py_2().rounded_md()
            .bg(rgb(bg)).border_1().border_color(rgb(fg))
            .child(div().size_2().rounded_full().bg(rgb(fg)))
            .child(div().text_xs().text_color(rgb(fg)).child(text))
    }
}
