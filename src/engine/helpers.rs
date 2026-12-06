use super::*;

/// 检测框短边 → 置信度折扣。近处不降；中距离平滑过渡；远处按尺度放宽，
/// 但不再在 24px 处从 1.0 直接跳到 0.7。真正的精度由后面的轨道确认兜底。
pub(super) fn confidence_scale(short: f32) -> f32 {
    if short >= 64.0 {
        1.0
    } else if short >= 24.0 {
        0.70 + 0.30 * (short - 24.0) / 40.0
    } else if short >= 12.0 {
        0.55 + 0.15 * (short - 12.0) / 12.0
    } else {
        0.55
    }
}

pub(super) fn overlay_style(cfg: &Config) -> OverlayStyle {
    OverlayStyle {
        target_color: parse_color(&cfg.overlay_target_color),
        normal_color: parse_color(&cfg.overlay_normal_color),
        thickness: cfg.overlay_thickness,
        dash: cfg.overlay_style,
        opacity: cfg.overlay_opacity,
    }
}

/// Builds the class list from the model graph and applies the saved enable
/// flags, then publishes it so the UI and the aiming loop both see it.
pub(super) fn install_classes(shared: &Shared, session: &Session, cfg: &Config) {
    let mut filter = build_classes(
        session.detector.session(),
        &session.resolved.entry.id,
        session.resolved.entry.model_type,
        session.detector.class_count(),
    );
    filter.apply_states(&cfg.class_filter);
    if !filter.is_empty() && filter.enabled_count() == 0 {
        // 一个类别都没开 = 永远没有候选，锁定会「完全不工作」而没有任何提示。
        crate::logwarn!(
            "[classes] {} 个类别一个都没启用（类别筛选把全部关掉了）——锁定不会生效，             去「识别类型」至少打开敌人身体",
            filter.len()
        );
    }
    if !filter.is_empty() {
        crate::logln!(
            "[classes] {} 个类别，启用 {} 个（{}）",
            filter.len(),
            filter.enabled_count(),
            filter
                .entries
                .iter()
                .filter(|e| e.enabled)
                .take(6)
                .map(|e| e.name.clone())
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    if let Ok(mut store) = shared.classes.lock() {
        *store = filter;
    }
}

pub(super) fn announce_session(shared: &Shared, session: &Session, cfg: &Config, move_method: i32) {
    crate::logln!(
        "[engine] 模型 {} | 输入 {}x{} | 设备 {} | 移动方式 {}",
        session.resolved.entry.name,
        session.detector.img_size,
        session.detector.img_size,
        session.detector.device_label,
        input::method_label(move_method),
    );
    crate::logln!("[diagnose] {}", session.diagnostic.summary());
    // 移动速度只体现为档位：原版 `SyncLevelFromSpeed` + `ConvergeRatioOf`。
    // 速度数值本身不再换 px→count，所以这里只打档位和收敛比。
    crate::logln!(
        "[aim] 移动速度 {}x{} → {} 档 → 收敛比 {:.2}",
        cfg.speed_x,
        cfg.speed_y,
        cfg.speed_level(),
        crate::aim::edge::converge_ratio(cfg.speed_level()),
    );
    if cfg.switch_mode != 0 {
        let forced = match cfg.switch_mode {
            1 => 4,
            2 => 0,
            3 => -5,
            _ => cfg.aim_part,
        };
        crate::logwarn!(
            "[aim] 强制部位模式 {} 覆盖瞄准部位 {} → 部位 {}（{}）；手动调部位会自动关闭强制模式",
            cfg.switch_mode,
            cfg.aim_part,
            forced,
            crate::aim::part_label(forced),
        );
    }
    if cfg.key_recoil == 1 {
        crate::logln!("[recoil] 压枪热键=左键：按住开火即压枪（不再按点射翻转开关）");
    }
    crate::logln!("[aim] 场景过滤：几何合理性 + ≥48px 身体需配套头框（无头 1.5×置信度）");
    crate::logln!(
        "[aim] 单帧位移上限 {:.0}px · 吸附模式（无预测/提前量）· 吸附强度 {}% · 死区 {}px",
        crate::aim::edge::pull_cap(cfg.speed_level()),
        cfg.aim_adsorb,
        cfg.aim_deadzone,
    );
    let (class_enabled, class_total) = shared
        .classes
        .lock()
        .map(|c| (c.enabled_count(), c.len()))
        .unwrap_or((0, 0));
    if let Ok(mut status) = shared.status.lock() {
        status.running = true;
        status.model_name = session.resolved.entry.name.clone();
        status.model_path = session.resolved.path.to_string_lossy().to_string();
        status.device = session.detector.device_label.to_string();
        status.img_size = session.detector.img_size;
        status.move_method = move_method;
        status.class_enabled = class_enabled;
        status.class_total = class_total;
        status.model_format = session.diagnostic.format.clone();
        status.num_classes = session.diagnostic.num_classes;
        status.error = None;
    }
}

pub(super) fn publish_error(shared: &Shared, message: String) {
    if let Ok(mut status) = shared.status.lock() {
        status.error = Some(message);
    }
}

/// 压枪开关。把开火键直接绑成「压枪热键」时按**按住**处理：否则每次点射都会
/// 把开关翻转一次，表现为「有时候压枪、有时候不压」。
pub(super) fn recoil_enabled(cfg: &Config, runtime_on: bool) -> bool {
    runtime_on || cfg.key_recoil == 1
}

/// 与身体框配套、且类别已启用的头部框。多个候选时取水平方向最靠近身体
/// 中心线的那个，避免把邻身/重叠的头框当成自己的头。
pub(super) fn head_of(
    boxes: &[YoloPrediction],
    head_labels: &[i32],
    body: &YoloPrediction,
) -> Option<usize> {
    let (bx, _) = body.center();
    boxes
        .iter()
        .enumerate()
        .filter(|(_, head)| {
            !std::ptr::eq(*head, body)
                && head_labels.contains(&head.label)
                && super::control::head_belongs_to(head, body)
        })
        .min_by(|(_, a), (_, b)| {
            (a.center().0 - bx).abs().total_cmp(&(b.center().0 - bx).abs())
        })
        .map(|(index, _)| index)
}

/// Center of the detection selected this frame. The reference anchors the head
/// on the current head box; a filtered (and camera-pan compensated) centre put
/// the part-4 aim point to the side of the head while pulling.
fn anchor_center(index: usize, boxes: &[YoloPrediction]) -> Option<(f32, f32)> {
    boxes.get(index).map(|box_| box_.center())
}

/// 给锁定目标挂上头部锚点；滑行帧（`index == None`）和没有配套头框时保持
/// `None`，部位 4 退回原来的框高百分比公式。
pub(super) fn attach_head(
    locked: &mut Option<LockedTarget>,
    boxes: &[YoloPrediction],
    head_labels: &[i32],
) {
    let Some(target) = locked.as_mut() else {
        return;
    };
    let Some(body_index) = target.index else {
        return;
    };
    let Some(body) = boxes.get(body_index) else {
        return;
    };
    // 锁定的本身就是一个头框时，部位 4 直接瞄框中心。
    target.head = if head_labels.contains(&body.label) {
        anchor_center(body_index, boxes)
    } else {
        head_of(boxes, head_labels, body).and_then(|index| anchor_center(index, boxes))
    };
}

pub(super) fn build_overlay_boxes(
    cfg: &Config,
    predictions: &[YoloPrediction],
    smoothed: &[crate::predict::SmoothedBox],
    target: Option<usize>,
    _img_size: usize,
    anchor: &Anchor,
) -> Vec<OverlayBox> {
    let only_target = cfg.overlay_only_target;
    predictions
        .iter()
        .enumerate()
        .filter(move |(i, _)| !only_target || Some(*i) == target)
        .map(|(i, p)| {
            let rect = smoothed
                .get(i)
                .copied()
                .unwrap_or_else(|| crate::predict::SmoothedBox {
                    left: p.left as f64,
                    top: p.top as f64,
                    width: p.width() as f64,
                    height: p.height() as f64,
                });
            OverlayBox {
                left: rect.left,
                top: rect.top,
                width: rect.width,
                height: rect.height,
                is_target: Some(i) == target,
                distance: if cfg.overlay_show_distance {
                    distance_estimate(rect.width, rect.height, anchor.size.1 as f64, cfg.vfov)
                } else {
                    0.0
                },
                show_distance: cfg.overlay_show_distance,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pred(label: i32, left: f32, top: f32, right: f32, bottom: f32) -> YoloPrediction {
        YoloPrediction { label, score: 0.9, left, top, right, bottom }
    }

    #[test]
    fn a_matching_head_box_becomes_the_part_four_anchor() {
        let body = pred(0, 100.0, 100.0, 140.0, 300.0);
        let far = pred(1, 300.0, 90.0, 330.0, 120.0);
        let head = pred(1, 105.0, 90.0, 135.0, 120.0);
        let boxes = [body, far, head];
        let found = head_of(&boxes, &[1], &boxes[0]).expect("head");
        assert_eq!(boxes[found].center(), head.center());
        let mut locked = Some(LockedTarget {
            width: body.width(), height: body.height(),
            velocity: (0.0, 0.0), index: Some(0), head: None,
        });
        attach_head(&mut locked, &boxes, &[1]);
        assert_eq!(locked.unwrap().head, Some(head.center()));
    }

    #[test]
    fn confidence_scale_is_continuous_across_the_range_bands() {
        assert_eq!(confidence_scale(80.0), 1.0);
        assert_eq!(confidence_scale(64.0), 1.0);
        assert!((confidence_scale(48.0) - 0.88).abs() < 1e-6);
        assert!((confidence_scale(24.0) - 0.70).abs() < 1e-6);
        assert!((confidence_scale(12.0) - 0.55).abs() < 1e-6);
        assert_eq!(confidence_scale(8.0), 0.55);
    }

    #[test]
    fn only_target_filters_the_overlay_to_the_locked_box() {
        let mut cfg = Config::default();
        let boxes = [
            pred(0, 10.0, 10.0, 30.0, 60.0),
            pred(0, 80.0, 10.0, 100.0, 60.0),
        ];
        let smoothed = [];
        let anchor = Anchor {
            hwnd: None,
            center: (0, 0),
            size: (1920, 1080),
            lost_reported: false,
        };
        let all = build_overlay_boxes(&cfg, &boxes, &smoothed, Some(1), 320, &anchor);
        assert_eq!(all.len(), 2);
        cfg.overlay_only_target = true;
        let only = build_overlay_boxes(&cfg, &boxes, &smoothed, Some(1), 320, &anchor);
        assert_eq!(only.len(), 1);
        assert!(only[0].is_target);
        let none = build_overlay_boxes(&cfg, &boxes, &smoothed, None, 320, &anchor);
        assert!(none.is_empty());
    }

    #[test]
    fn fire_button_as_recoil_hotkey_means_hold() {
        let mut cfg = Config::default();
        assert!(!recoil_enabled(&cfg, false));
        cfg.key_recoil = 1;
        assert!(recoil_enabled(&cfg, false));
        cfg.key_recoil = 2;
        assert!(!recoil_enabled(&cfg, false));
    }
}
