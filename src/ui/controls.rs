//! Shared segmented pill selectors, preset chips, and hotkey bind/clear helpers.

use super::*;

impl IveApp {
    /// Quick-pick chip row that writes a preset numeric value directly.
    pub(super) fn quick_number_row(
        &self,
        label: &'static str,
        field: &'static str,
        spec: super::slider_spec::SliderSpec,
        current: f32,
        presets: &[(f32, &'static str)],
        cx: &mut Context<Self>,
    ) -> Div {
        let mut row = div().flex().flex_row().flex_wrap().items_center().gap_1p5();
        for &(val, text) in presets {
            let active = (current - val).abs() < 0.05;
            let id = SharedString::from(format!("preset-{field}-{text}"));
            let chip = div()
                .id(id.clone()).tab_stop(true).focusable()
                .px_2p5().py_1().rounded_full()
                .border_1()
                .border_color(rgb(if active { ACCENT } else { TILE_BORDER }))
                .bg(rgb(if active { ACCENT_SOFT } else { TILE_BG }))
                .text_xs()
                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                .text_color(rgb(if active { ACCENT } else { MUTED }))
                .cursor_pointer()
                .hover(|s| s.border_color(rgb(ACCENT)).text_color(rgb(TEXT)))
                .focus(|s| s.border_2().border_color(rgb(FOCUS)));
            row = row.child(
                self.tactile(
                    chip,
                    id,
                    rgba(0x3C_73_70_1E),
                    false,
                    cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        if this.armed() {
                            this.set_number(field, val, spec, false, cx);
                        }
                    }),
                )
                .child(text),
            );
        }
        self.setting_row(label, row)
    }

    /// Subtle rounded informational surface inside a page or card column.
    pub(super) fn info_strip(
        &self,
        title: &'static str,
        lines: &[&'static str],
        accent: u32,
        bg: u32,
    ) -> Div {
        let mut box_div = div()
            .flex().flex_col().gap_1p5().p_4().rounded_3xl()
            .bg(rgb(bg)).border_1().border_color(rgb(TILE_BORDER))
            .child(
                div().flex().flex_row().items_center().gap_2()
                    .child(div().size_2().rounded_full().bg(rgb(accent)))
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child(title)),
            );
        for line in lines {
            box_div = box_div.child(div().text_xs().text_color(rgb(MUTED)).child(*line));
        }
        box_div
    }

    pub(super) fn start_hotkey_capture(&mut self, slot: CaptureSlot, cx: &mut Context<Self>) {
        if !self.armed() {
            return;
        }
        self.shared.request_capture(slot);
        self.capturing.set(Some(slot));
        self.watch_frames = 900;
        self.note(
            format!("等待按键… {}（鼠标左右键也支持）", slot.label()),
            false,
            cx,
        );
    }

    pub(super) fn cancel_hotkey_capture(&mut self, cx: &mut Context<Self>) {
        self.shared.cancel_capture();
        self.capturing.set(None);
        self.watch_frames = 0;
        self.note("已取消按键监听", false, cx);
    }

    /// Full-width equal-column tactile pill grid (for quick presets / modes).
    pub(super) fn pill_grid<F>(
        &self,
        id_prefix: &'static str,
        cols: u16,
        current: i32,
        items: &[(i32, &'static str)],
        on_pick: F,
        cx: &mut Context<Self>,
    ) -> Div
    where
        F: Fn(i32, &mut Self, &mut Context<Self>) + Clone + 'static,
    {
        let mut grid = div().grid().grid_cols(cols).gap_1p5();
        for &(val, label) in items {
            let active = val == current;
            let id = SharedString::from(format!("{id_prefix}-{val}"));
            let pick = on_pick.clone();
            let chip = div()
                .id(id.clone()).tab_stop(true).focusable()
                .flex().items_center().justify_center()
                .py_1p5().rounded_full()
                .border_1().border_color(rgb(if active { ACCENT } else { TILE_BORDER }))
                .bg(rgb(if active { ACCENT_SOFT } else { TILE_BG }))
                .text_xs()
                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                .text_color(rgb(if active { ACCENT } else { MUTED }))
                .cursor_pointer()
                .hover(|s| s.border_color(rgb(ACCENT)).text_color(rgb(TEXT)))
                .focus(|s| s.border_2().border_color(rgb(FOCUS)));
            grid = grid.child(
                self.tactile(
                    chip,
                    id,
                    rgba(0x3C_73_70_1E),
                    false,
                    cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        pick(val, this, cx);
                    }),
                )
                .child(label),
            );
        }
        grid
    }

    pub(super) fn clear_hotkey(&mut self, slot: CaptureSlot, cx: &mut Context<Self>) {
        if !self.armed() {
            return;
        }
        self.edit_settings(
            |cfg| match slot {
                CaptureSlot::Aim1 => cfg.key_aim1 = 0,
                CaptureSlot::Aim2 => cfg.key_aim2 = 0,
                CaptureSlot::Aim3 => cfg.key_aim3 = 0,
                CaptureSlot::Trigger => cfg.key_trigger = 0,
                CaptureSlot::Recoil => cfg.key_recoil = 0,
                CaptureSlot::SwitchPart => cfg.key_switch_part = 0,
                CaptureSlot::KeyF9 => cfg.key_f9 = 0,
                CaptureSlot::KeyF10 => cfg.key_f10 = 0,
                CaptureSlot::KeyF4 => cfg.key_f4 = 0,
                CaptureSlot::KeyPartUp => cfg.key_part_up = 0,
                CaptureSlot::KeyPartDown => cfg.key_part_down = 0,
                CaptureSlot::KeyOffsetLeft => cfg.key_offset_left = 0,
                CaptureSlot::KeyOffsetRight => cfg.key_offset_right = 0,
                CaptureSlot::SpeedUp => cfg.key_speed_up = 0,
                CaptureSlot::SpeedDown => cfg.key_speed_down = 0,
            },
            false,
            cx,
        );
        self.note(format!("{} 已清空", slot.label()), false, cx);
    }
}
