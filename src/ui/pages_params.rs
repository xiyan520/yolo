use super::*;

impl IveApp {
    /// 均衡双栏热键绑定矩阵；左栏（战斗热键+冲突+系统键），右栏（实机微调+绑定提示）。
    pub(super) fn hotkey_body(&mut self, stacked: bool, cx: &mut Context<Self>) -> Div {
        let aim2_conflict = self.cfg.key_aim2 > 0 && self.cfg.key_aim2 == self.cfg.key_aim1;
        let sniper_conflict = self.cfg.key_aim3 > 0
            && (self.cfg.key_aim3 == self.cfg.key_aim1 || self.cfg.key_aim3 == self.cfg.key_aim2);
        let has_issue = aim2_conflict || sniper_conflict;

        let mut combat_rows = vec![
            self.hotkey_row("自瞄热键1", self.cfg.key_aim1, CaptureSlot::Aim1, cx),
            self.hotkey_row("自瞄热键2", self.cfg.key_aim2, CaptureSlot::Aim2, cx),
            self.hotkey_row("狙击枪热键", self.cfg.key_aim3, CaptureSlot::Aim3, cx),
            self.hotkey_row("压枪热键", self.cfg.key_recoil, CaptureSlot::Recoil, cx),
            self.hotkey_row("扳机热键", self.cfg.key_trigger, CaptureSlot::Trigger, cx),
        ];
        if aim2_conflict {
            combat_rows.push(diag_badge("热键2 与热键1 重复：将按热键1 主优先级处理", WARN, WARN_BG));
        }
        if sniper_conflict {
            combat_rows.push(diag_badge("狙击热键与热键1/2 冲突：同时按住时狙击部位优先", WARN, WARN_BG));
        }
        if !has_issue {
            combat_rows.push(diag_badge("仲裁链：扳机 > 狙击 > 热键1 > 热键2 · 无键位冲突", OK, OK_BG));
        }

        let combat_card = self.group_with_badge(
            "瞄准与战斗热键",
            Some(if has_issue { "存在重复".into() } else { "链路就绪".into() }),
            if has_issue { WARN } else { OK },
            combat_rows,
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

        let adjust_card = self.group_with_badge(
            "部位与速度实机微调键",
            Some("实时热调".into()),
            ACCENT,
            vec![
                self.hotkey_row("切换部位热键", self.cfg.key_switch_part, CaptureSlot::SwitchPart, cx),
                self.hotkey_row("部位上 ↑", self.cfg.key_part_up, CaptureSlot::KeyPartUp, cx),
                self.hotkey_row("部位下 ↓", self.cfg.key_part_down, CaptureSlot::KeyPartDown, cx),
                self.hotkey_row("偏移左 ←", self.cfg.key_offset_left, CaptureSlot::KeyOffsetLeft, cx),
                self.hotkey_row("偏移右 →", self.cfg.key_offset_right, CaptureSlot::KeyOffsetRight, cx),
                self.hotkey_row("速度增加", self.cfg.key_speed_up, CaptureSlot::SpeedUp, cx),
                self.hotkey_row("速度减少", self.cfg.key_speed_down, CaptureSlot::SpeedDown, cx),
            ],
        );

        let bind_guide = self.info_strip(
            "按键绑定与操作说明",
            &[
                "• 直接点击键帽或「设置」进入捕获状态，按下任意键盘键、鼠标左右键或侧键即可完成绑定。",
                "• 监听过程中可点击「取消」放弃本次捕获；点击「清空」可将对应功能设为未绑定。",
            ],
            ACCENT,
            TILE_BG,
        );

        let left = vec![combat_card, system_card];
        let right = vec![adjust_card, bind_guide];
        self.split_columns(left, right, stacked)
    }
}

fn diag_badge(text: &'static str, fg: u32, bg: u32) -> Div {
    div()
        .flex().flex_row().items_center().gap_2p5().px_3p5().py_2().rounded_2xl()
        .bg(rgb(bg)).border_1().border_color(rgba(if fg == WARN { 0x92_60_18_55 } else { 0x2E_7D_5B_4D }))
        .child(div().size_2().flex_shrink_0().rounded_full().bg(rgb(fg)))
        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(rgb(fg)).child(text))
}
