//! Advanced adaptive-glass controls.

use super::*;

/// 成套主题预设：(名称, 顶部渐变色, 页面背景色)
const THEME_PRESETS: [(&str, &str, &str); 6] = [
    ("深海海雾", "#1B353E", "#E4ECEB"),
    ("暮蓝云白", "#1E334D", "#EDF1F5"),
    ("黛墨暖砂", "#2E2B27", "#EDE8DF"),
    ("松林薄荷", "#1B3B33", "#DCECE7"),
    ("紫霞星夜", "#2A233D", "#ECE9F4"),
    ("全夜极暗", "#0F171B", "#172227"),
];

pub(super) fn set_control(cfg: &mut Config, field: &str, value: i32) -> Option<bool> {
    let slot = match field {
        "glass_env" => &mut cfg.glass_env,
        "glass_contrast" => &mut cfg.glass_contrast,
        "glass_opacity" => &mut cfg.glass_opacity,
        "glass_tint" => &mut cfg.glass_tint,
        "glass_highlight" => &mut cfg.glass_highlight,
        "glass_shadow" => &mut cfg.glass_shadow,
        "glass_blur" => &mut cfg.glass_blur,
        "glass_refraction" => &mut cfg.glass_refraction,
        "glass_saturation" => &mut cfg.glass_saturation,
        "glass_transition" => &mut cfg.glass_transition,
        _ => return None,
    };
    *slot = value;
    let changed = cfg.glass_mode != crate::config::GLASS_CUSTOM;
    cfg.glass_mode = crate::config::GLASS_CUSTOM;
    Some(changed)
}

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
    /// 界面顶部渐变色与页面背景色主题卡（成套预设 + 手动输入 + 过渡条预览）。
    pub(super) fn overlay_theme_card(
        &self,
        scene_hex: u32,
        canvas_hex: u32,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut grid = div().grid().grid_cols(if stacked { 2 } else { 3 }).gap_2();
        for (name, s_str, b_str) in THEME_PRESETS {
            let s_val = super::theme::parse_hex_color(s_str, SCENE);
            let b_val = super::theme::parse_hex_color(b_str, CANVAS);
            let active = scene_hex == s_val && canvas_hex == b_val;
            let id = SharedString::from(format!("theme-preset-{name}"));
            let tile = div()
                .id(id.clone()).tab_stop(true).focusable()
                .flex().flex_row().items_center().justify_between().gap_1p5()
                .px_3().py_2().rounded_2xl()
                .border_1().border_color(rgb(if active { ACCENT } else { TILE_BORDER }))
                .bg(rgb(if active { ACCENT_SOFT } else { TILE_BG }))
                .cursor_pointer()
                .hover(|s| s.border_color(rgb(ACCENT)))
                .focus(|s| s.border_2().border_color(rgb(FOCUS)));
            grid = grid.child(
                self.tactile(
                    tile,
                    id,
                    rgba(0x3C_73_70_1E),
                    false,
                    cx.listener(move |this, _: &ClickEvent, _w, cx| {
                        this.edit_settings(|cfg| {
                            cfg.ui_scene_color = s_str.to_string();
                            cfg.ui_bg_color = b_str.to_string();
                        }, false, cx);
                        this.note(format!("界面主题已切换为「{name}」"), false, cx);
                    }),
                )
                .child(
                    div().flex().flex_row().items_center().gap_1p5().min_w(px(0.0))
                        .child(div().size_3().flex_shrink_0().rounded_full().bg(rgb(s_val)).border_1().border_color(rgb(BORDER_STRONG)))
                        .child(div().size_3().flex_shrink_0().rounded_full().bg(rgb(b_val)).border_1().border_color(rgb(BORDER_STRONG)))
                        .child(div().text_xs().font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).truncate().text_color(rgb(if active { ACCENT } else { TEXT })).child(name)),
                ),
            );
        }

        let mut ramp = div()
            .flex().flex_row().h(px(14.0)).w_full().rounded_full()
            .border_1().border_color(rgb(BORDER_STRONG));
        for step in 0..=11 {
            let [r, g, b] = super::glass_scene::scene_pixel_with(
                100.0,
                50.0,
                step as f32 / 11.0 * super::glass_scene::BAND_HEIGHT,
                scene_hex,
                canvas_hex,
            );
            ramp = ramp.child(
                div().flex_1().h_full().bg(gpui::Rgba { r, g, b, a: 1.0 })
                    .when(step == 0, |d| d.rounded_l_full())
                    .when(step == 11, |d| d.rounded_r_full()),
            );
        }

        self.group_with_badge(
            "界面配色与顶部渐变自定义",
            Some(format!("#{scene_hex:06X} → #{canvas_hex:06X}")),
            ACCENT,
            vec![
                grid,
                ramp,
                self.text_field("顶部场景色", "ui_scene_color", &self.cfg.ui_scene_color, "#1B353E", cx),
                self.text_field("页面背景色", "ui_bg_color", &self.cfg.ui_bg_color, "#E4ECEB", cx),
                div().px_3().text_xs().text_color(rgb(DIM)).child(
                    "线性光学五次曲线过渡 + 2×2 抖动消除色带；导航液态玻璃与页头对比度均随颜色自动重算。",
                ),
            ],
        )
    }

    /// 叠加页的液态玻璃材质卡片：模式切换、实时光学读数与恢复操作。
    pub(super) fn glass_card(&mut self, cx: &mut Context<Self>) -> Div {
        let mat = self.nav_material();
        let mut cfg = self.cfg.clone();
        if let Some(drag) = self.slider_drag.as_ref().filter(|drag| !drag.is_modal) {
            set_control(&mut cfg, drag.field, drag.value.round() as i32);
        }
        let mode = cfg.glass_mode;
        let opaque = (mat.fill.a * 100.0).round() as i32;
        let bright = (mat.text.r + mat.text.g + mat.text.b) / 3.0 > 0.5;
        let text_label = if bright { "浅色文字" } else { "深色文字" };
        let preview = div()
            .flex().flex_col().gap_1().p_3().rounded_2xl()
            .bg(rgb(TILE_BG)).border_1().border_color(rgb(TILE_BORDER))
            .child(
                div().text_xs().font_weight(FontWeight::MEDIUM).text_color(rgb(TEXT)).child(format!(
                    "实时采样 · 亮度 {:.2} · 饱和 {:.0}% · {text_label} {:.1}:1",
                    mat.luminance,
                    mat.saturation * 100.0,
                    mat.text_contrast,
                )),
            )
            .child(
                div().text_xs().text_color(rgb(MUTED)).child(format!(
                    "表面 {opaque}% · 模糊 {:.1}px · 折射 {:.1}px · 透射饱和 {:.0}%",
                    mat.optics.blur,
                    mat.optics.refraction,
                    mat.optics.saturation,
                )),
            );

        self.group_with_badge(
            "液态玻璃 · 自适应材质",
            Some(if super::motion::transparency() { mode_label(mode) } else { "系统减少透明度" }.to_string()),
            ACCENT,
            vec![
                self.toggle_row("自动背景适配", "glass_adaptive", self.cfg.glass_adaptive, cx),
                self.pill_grid(
                    "glass-mode",
                    3,
                    self.cfg.glass_mode,
                    &[
                        (crate::config::GLASS_AUTO, "自动适配"),
                        (crate::config::GLASS_CLEAR, "清透"),
                        (crate::config::GLASS_TINTED, "染色"),
                        (crate::config::GLASS_FROSTED, "磨砂"),
                        (crate::config::GLASS_SOLID, "实心"),
                        (crate::config::GLASS_CUSTOM, "自定义"),
                    ],
                    |mode, this, cx| this.select_choice("glass_mode", mode, cx),
                    cx,
                ),
                preview,
                self.slider_row("环境色继承", "glass_env", self.cfg.glass_env as f32, SliderSpec::percent(0, 100), false, cx),
                self.slider_row("对比增强", "glass_contrast", self.cfg.glass_contrast as f32, SliderSpec::percent(0, 100), false, cx),
                self.slider_row("表面不透明度", "glass_opacity", self.cfg.glass_opacity as f32, SliderSpec::percent(10, 100), false, cx),
                self.slider_row("染色浓度", "glass_tint", self.cfg.glass_tint as f32, SliderSpec::percent(0, 100), false, cx),
                self.slider_row("边缘高光", "glass_highlight", self.cfg.glass_highlight as f32, SliderSpec::percent(0, 100), false, cx),
                self.slider_row("阴影强度", "glass_shadow", self.cfg.glass_shadow as f32, SliderSpec::percent(0, 100), false, cx),
                self.slider_row("导航模糊半径", "glass_blur", self.cfg.glass_blur as f32, SliderSpec::integer(0, 6, " px"), false, cx),
                self.slider_row("导航折射强度", "glass_refraction", self.cfg.glass_refraction as f32, SliderSpec::integer(0, 6, " px"), false, cx),
                self.slider_row("透射饱和度", "glass_saturation", self.cfg.glass_saturation as f32, SliderSpec::percent(50, 100), false, cx),
                self.slider_row("材质过渡耗时", "glass_transition", self.cfg.glass_transition as f32, SliderSpec::integer(180, 420, " ms"), false, cx),
                div().flex().flex_row().items_center().justify_between().gap_2().pt_1()
                    .child(div().text_xs().text_color(rgb(DIM)).child("拖动滑块实时预览 · 松手保存"))
                    .child(
                        div().flex().flex_row().items_center().gap_2()
                            .child(self.button(
                                "glass-reset",
                                "重置默认",
                                cx.listener(|this, _: &ClickEvent, _window, cx| this.glass_reset(cx)),
                            ))
                            .child(self.primary_button(
                                "glass-auto",
                                "恢复自动",
                                cx.listener(|this, _: &ClickEvent, _window, cx| this.glass_auto(cx)),
                            )),
                    ),
            ],
        )
    }

    pub(super) fn glass_auto(&mut self, cx: &mut Context<Self>) {
        self.edit_settings(|cfg| {
            cfg.glass_mode = crate::config::GLASS_AUTO;
            cfg.glass_adaptive = true;
        }, false, cx);
        self.note("材质已恢复自动适配", false, cx);
    }

    pub(super) fn glass_reset(&mut self, cx: &mut Context<Self>) {
        self.edit_settings(
            |cfg| {
                cfg.glass_mode = crate::config::GLASS_AUTO;
                cfg.glass_adaptive = true;
                cfg.glass_env = crate::config::GLASS_ENV_DEFAULT;
                cfg.glass_contrast = crate::config::GLASS_CONTRAST_DEFAULT;
                cfg.glass_opacity = crate::config::GLASS_OPACITY_DEFAULT;
                cfg.glass_tint = crate::config::GLASS_TINT_DEFAULT;
                cfg.glass_highlight = crate::config::GLASS_HIGHLIGHT_DEFAULT;
                cfg.glass_shadow = crate::config::GLASS_SHADOW_DEFAULT;
                cfg.glass_transition = crate::config::GLASS_TRANSITION_DEFAULT;
                cfg.glass_blur = crate::config::GLASS_BLUR_DEFAULT;
                cfg.glass_refraction = crate::config::GLASS_REFRACTION_DEFAULT;
                cfg.glass_saturation = crate::config::GLASS_SATURATION_DEFAULT;
            },
            false,
            cx,
        );
        self.note("材质参数已重置", false, cx);
    }
}
