//! Advanced adaptive-glass controls.

use super::*;

use super::glass::GlassScene;

fn mode_label(mode: i32) -> &'static str {
    match mode {
        crate::config::GLASS_CLEAR => "清透",
        crate::config::GLASS_TINTED => "染色",
        crate::config::GLASS_FROSTED => "磨砂",
        crate::config::GLASS_SOLID => "实心",
        crate::config::GLASS_CUSTOM => "自定义",
        _ => "自动",
    }
}

impl IveApp {
    /// 叠加页的材质卡片：模式、实时预览、手动参数与恢复操作。
    pub(super) fn glass_card(&mut self, cx: &mut Context<Self>) -> Div {
        let mat = self.glass_material(GlassScene::Scene);
        let opaque = (mat.fill.a * 100.0).round() as i32;
        let bright = (mat.text.r + mat.text.g + mat.text.b) / 3.0 > 0.5;
        let text_label = if bright { "浅色" } else { "深色" };
        let preview = div()
            .px_3().py_2().rounded_2xl().bg(rgb(PANEL_ALT))
            .border_1().border_color(rgb(BORDER))
            .text_xs().text_color(rgb(MUTED))
            .child(format!(
                "导航背景 · 亮度 {:.2} · 饱和 {:.0}% · 文字{} · 对比 {:.1}:1 · 表面 {opaque}%",
                mat.luminance,
                mat.saturation * 100.0,
                text_label,
                mat.text_contrast,
            ));

        self.group_with_badge(
            "液态玻璃 · 自适应材质",
            Some(mode_label(self.cfg.glass_mode).to_string()),
            ACCENT,
            vec![
                self.select_row(
                    "材质模式",
                    "glass_mode",
                    self.cfg.glass_mode,
                    mode_label(self.cfg.glass_mode),
                    vec![
                        dropdown::SelectOption::new(crate::config::GLASS_AUTO, "自动（感知背景）"),
                        dropdown::SelectOption::new(crate::config::GLASS_CLEAR, "清透"),
                        dropdown::SelectOption::new(crate::config::GLASS_TINTED, "染色"),
                        dropdown::SelectOption::new(crate::config::GLASS_FROSTED, "磨砂"),
                        dropdown::SelectOption::new(crate::config::GLASS_SOLID, "实心"),
                        dropdown::SelectOption::new(crate::config::GLASS_CUSTOM, "自定义"),
                    ],
                    cx,
                ),
                preview,
                self.slider_row("环境色继承", "glass_env", self.cfg.glass_env as f32, SliderSpec::percent(0, 100), false, cx),
                self.slider_row("对比增强", "glass_contrast", self.cfg.glass_contrast as f32, SliderSpec::percent(0, 100), false, cx),
                self.slider_row("表面透明度", "glass_opacity", self.cfg.glass_opacity as f32, SliderSpec::percent(10, 100), false, cx),
                self.slider_row("染色浓度", "glass_tint", self.cfg.glass_tint as f32, SliderSpec::percent(0, 100), false, cx),
                self.slider_row("边缘高光", "glass_highlight", self.cfg.glass_highlight as f32, SliderSpec::percent(0, 100), false, cx),
                self.slider_row("阴影强度", "glass_shadow", self.cfg.glass_shadow as f32, SliderSpec::percent(0, 100), false, cx),
                self.slider_row("材质过渡", "glass_transition", self.cfg.glass_transition as f32, SliderSpec::integer(180, 420, " ms"), false, cx),
                div().px_3().py_1().text_xs().text_color(rgb(DIM))
                    .child("GPUI 0.2 没有背景模糊与着色器折射：自适应落在染色、透明度、边缘高光和阴影上；手动改外观参数会进入自定义模式。"),
                div().flex().flex_row().items_center().justify_end().gap_2().pt_1()
                    .child(self.button(
                        "glass-reset",
                        "重置默认参数",
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.glass_reset(cx)),
                    ))
                    .child(self.primary_button(
                        "glass-auto",
                        "恢复自动适配",
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.glass_auto(cx)),
                    )),
            ],
        )
    }

    pub(super) fn glass_auto(&mut self, cx: &mut Context<Self>) {
        self.edit_settings(|cfg| cfg.glass_mode = crate::config::GLASS_AUTO, false, cx);
        self.note("材质已恢复自动适配", false, cx);
    }

    pub(super) fn glass_reset(&mut self, cx: &mut Context<Self>) {
        self.edit_settings(
            |cfg| {
                cfg.glass_mode = crate::config::GLASS_AUTO;
                cfg.glass_env = crate::config::GLASS_ENV_DEFAULT;
                cfg.glass_contrast = crate::config::GLASS_CONTRAST_DEFAULT;
                cfg.glass_opacity = crate::config::GLASS_OPACITY_DEFAULT;
                cfg.glass_tint = crate::config::GLASS_TINT_DEFAULT;
                cfg.glass_highlight = crate::config::GLASS_HIGHLIGHT_DEFAULT;
                cfg.glass_shadow = crate::config::GLASS_SHADOW_DEFAULT;
                cfg.glass_transition = crate::config::GLASS_TRANSITION_DEFAULT;
            },
            false,
            cx,
        );
        self.note("材质参数已重置", false, cx);
    }
}
