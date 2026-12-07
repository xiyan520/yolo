use super::*;

use super::cards::{status_pill, telemetry_tile};

fn hero_chip(label: &'static str, value: impl Into<SharedString>) -> Div {
    div()
        .flex().flex_row().items_center().gap_1p5()
        .px_2p5().py_1().rounded_full()
        .bg(rgba(0xE2_F0_ED_16)).border_1().border_color(rgba(0xE2_F0_ED_28))
        .child(div().text_xs().text_color(rgba(0xE2_F0_ED_99)).child(label))
        .child(
            div().text_xs().font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(MIST)).child(value.into()),
        )
}

impl IveApp {
    /// 首页顶部主控英雄区：运行总状态、当前模型（备注优先）、异常直出与 4 联核心遥测。
    pub(super) fn home_hero_banner(
        &self,
        active: Option<&ModelEntry>,
        model_count: usize,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let status = self.shared.status();
        let inferring = self.shared.inferring();
        let reloading = self.shared.reloading();

        let (state_text, state_fg, state_bg) = if reloading {
            ("正在重载会话", WARN, WARN_BG)
        } else if status.error.is_some() {
            ("引擎异常", DANGER, DANGER_BG)
        } else if status.running && inferring {
            ("实时推理中", OK, OK_BG)
        } else if status.running {
            ("推理已暂停", MUTED, PANEL_ALT)
        } else {
            ("引擎等待中", MUTED, PANEL_ALT)
        };

        let model_title = active.map_or_else(
            || "尚未选择模型".to_string(),
            |entry| entry.display_title().to_string(),
        );
        let model_meta = active.map_or_else(
            || "前往模型库添加或激活一个模型即可启动推理".to_string(),
            |entry| {
                let mut parts = vec![entry.kind_label(), entry.size_label(), entry.classes_label()];
                if !entry.description.trim().is_empty() {
                    parts.insert(0, entry.name.clone());
                }
                if entry.params.is_some() {
                    parts.push("专属参数".into());
                }
                parts.join(" · ")
            },
        );

        let mut chips = div().flex().flex_row().flex_wrap().items_center().gap_1p5()
            .child(hero_chip("置信", format!("{:.2}", self.cfg.confidence)));
        if let Some(cap) = self.capture_badge() {
            chips = chips.child(hero_chip("视野", cap));
        }
        if status.class_total > 0 {
            chips = chips.child(hero_chip(
                "类别",
                format!("{}/{}", status.class_enabled, status.class_total),
            ));
        }
        chips = chips.child(hero_chip("伪装", crate::config::disguise_label(self.cfg.disguise)));

        let toggle_btn = if inferring {
            self.stop_button(
                "home-infer-toggle",
                "暂停推理",
                cx.listener(|this, _: &ClickEvent, _w, cx| this.toggle_bool("infer", cx)),
            )
        } else {
            self.primary_button(
                "home-infer-toggle",
                "开启推理",
                cx.listener(|this, _: &ClickEvent, _w, cx| this.toggle_bool("infer", cx)),
            )
        };

        let mut hero_actions = div()
            .flex().flex_row().flex_wrap().items_center().gap_2()
            .child(toggle_btn);
        if let Some(entry) = active {
            let id = entry.id.clone();
            hero_actions = hero_actions.child(self.glass_action_button(
                "home-edit-model",
                "编辑当前模型",
                cx.listener(move |this, event: &ClickEvent, window, cx| {
                    this.open_model_editor(id.clone(), event.position(), window, cx);
                }),
            ));
        }
        hero_actions = hero_actions.child(self.glass_action_button(
            "home-goto-models",
            format!("模型库 ({model_count}) →"),
            cx.listener(|this, _: &ClickEvent, _w, cx| this.switch_to_page(Page::Models, cx)),
        ));

        let scene_hex = self.scene_color();
        let (hero_fg, hero_sub, pill_bg, hero_border) = super::theme::hero_palette(scene_hex);
        let light_hero = hero_fg == INK;
        let hero_card = div()
            .relative().flex().flex_col().justify_between().gap_3p5().p_6().rounded_3xl()
            .bg(rgb(scene_hex)).border_1().border_color(hero_border)
            .shadow_md()
            .map(|d| if stacked { d.w_full() } else { d.flex_1().min_w(px(0.0)) })
            .child(
                div().flex().flex_row().flex_wrap().items_center().justify_between().gap_2()
                    .child(status_pill(state_text, state_fg, state_bg))
                    .child(
                        div().px_2p5().py_1().rounded_full()
                            .bg(pill_bg).border_1().border_color(hero_border)
                            .text_xs().text_color(rgb(if light_hero { INK } else { MIST }))
                            .child(if status.running {
                                format!("累计 {} 帧", status.frames)
                            } else {
                                "等待启动".to_string()
                            }),
                    ),
            )
            .child(
                div().flex().flex_col().gap_1()
                    .child(div().text_2xl().font_weight(FontWeight::BOLD).truncate().text_color(rgb(hero_fg)).child(model_title))
                    .child(div().text_xs().truncate().text_color(hero_sub).child(model_meta)),
            )
            .when_some(status.error.as_ref(), |card, err| {
                card.child(
                    div().px_3().py_2().rounded_2xl()
                        .bg(rgb(DANGER_BG)).border_1().border_color(rgb(DANGER))
                        .text_xs().font_weight(FontWeight::MEDIUM).truncate().text_color(rgb(DANGER))
                        .child(format!("引擎异常：{err}")),
                )
            })
            .child(chips)
            .child(hero_actions);

        let cap_name = match self.cfg.capture_method {
            1 => "DXGI 桌面",
            2 => "WGC 窗口",
            _ => "GDI 中心",
        };
        let move_name = crate::config::move_method_label(self.cfg.move_method);
        let backend_name = self.backend_label();
        let fps_text = if status.running {
            format!("{:.1} FPS", status.fps)
        } else {
            "—".into()
        };
        let lock_text = if status.locked { "锁定中" } else { "待命中" };
        let lock_sub = format!(
            "识别 {} 框 · 目标 #{}",
            status.boxes,
            status.target.map(|t| t.to_string()).unwrap_or_else(|| "-".into())
        );
        let tensor_sub = format!(
            "输入 {} · {}",
            self.resolution_label(status.img_size),
            backend_name
        );
        let capture_sub = format!(
            "倍率 {} · FOV {:.0}°",
            dropdown::scale_label(self.cfg.capture_scale),
            self.cfg.vfov
        );
        let output_sub = if status.swallowed > 0 {
            format!("异常被吞 {} 次", status.swallowed)
        } else {
            format!(
                "{} · 间隔 {} ms",
                if self.cfg.aim_mode == 0 { "按住" } else { "切换" },
                self.cfg.frame_interval_ms
            )
        };

        let telemetry_grid = div()
            .grid().grid_cols(2).gap_3()
            .map(|g| if stacked { g.w_full() } else { g.w(px(430.0)).flex_shrink_0() })
            .child(telemetry_tile(
                "实时性能",
                fps_text,
                tensor_sub,
                if status.running && inferring { OK } else { MUTED },
                if status.running && inferring { OK } else { TEXT },
            ))
            .child(telemetry_tile(
                "目标追踪",
                lock_text,
                lock_sub,
                if status.locked { ACCENT } else { BORDER_STRONG },
                if status.locked { ACCENT } else { MUTED },
            ))
            .child(telemetry_tile("屏幕采集", cap_name, capture_sub, ACCENT, TEXT))
            .child(telemetry_tile(
                "鼠标输出",
                move_name,
                output_sub,
                if status.swallowed > 0 { WARN } else { OK },
                if status.swallowed > 0 { WARN } else { TEXT },
            ));

        div()
            .flex().gap_4()
            .map(|d| if stacked { d.flex_col() } else { d.flex_row() })
            .child(hero_card)
            .child(telemetry_grid)
    }
}
