use super::*;

use super::driver::Driver;
use super::pipeline::Frame;
use super::targeting::Targeting;

use crate::aim::edge;

impl Driver {
    pub(super) fn render_overlay(&mut self, frame: &Frame, target: &Targeting) {
        let capture_size = frame.capture_size;
        let img_size = frame.img_size;

        // 没有可画的东西就不该让覆盖层窗口常驻：空白后停留 10 秒就销毁，
        // 下次有框时再创建（代价约一帧）。
        let content = self.rt.overlay_on
            && (!frame.predictions.is_empty() || target.locked.is_some());
        if content {
            self.overlay_idle = None;
        } else {
            let since = *self.overlay_idle.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_secs(10) {
                self.overlay = None;
                self.overlay_idle = None;
            }
        }

        if content {
            if self.overlay.is_none() {
                match Overlay::new(capture_size as i32, capture_size as i32, self.cfg.disguise) {
                    Ok(o) => self.overlay = Some(o),
                    Err(err) => {
                        crate::logwarn!("[overlay] 创建失败: {err}");
                        self.rt.overlay_on = false;
                    }
                }
            }
            if let Some(o) = self.overlay.as_mut() {
                let rect = (
                    self.anchor.center.0 - capture_size as i32 / 2,
                    self.anchor.center.1 - capture_size as i32 / 2,
                );
                if rect != self.overlay_rect {
                    self.overlay_rect = rect;
                    o.set_rect(rect.0, rect.1, capture_size as i32, capture_size as i32);
                }
                // Movement feedback: exclusive-fullscreen games never move the cursor, so
                // this is a hint, not a verdict.
                let swallowed = self
                    .mouse
                    .swallowed
                    .load(std::sync::atomic::Ordering::Relaxed);
                if self.frames % 300 == 0 {
                    let moves = self
                        .mouse
                        .moves
                        .load(std::sync::atomic::Ordering::Relaxed);
                    if moves > 0 || swallowed > 0 {
                        crate::logln!(
                            "[input] 累计移动 {moves} 次 · 光标未跟随 {swallowed} 次（{}%）· 后端 {}",
                            swallowed * 100 / moves.max(1),
                            input::method_label(self.mouse.method)
                        );
                    }
                    if swallowed > 0 {
                        crate::logwarn!(
                            "[input] 有 {swallowed} 次移动没有反映到光标位置{}",
                            if self.cfg.move_method == 2 {
                                "（G HUB 走驱动栈，独显全屏时属正常）"
                            } else {
                                "（可能被输入 hook 拦截）"
                            }
                        );
                    }
                }
                if self.last_render.elapsed() >= Duration::from_millis(33) {
                    self.last_render = Instant::now();
                    let mut boxes = build_overlay_boxes(
                        &self.cfg,
                        &frame.predictions,
                        &frame.smoothed,
                        target.locked.and_then(|t| t.index),
                        img_size,
                        &self.anchor,
                    );
                    if capture_size != img_size {
                        let factor = capture_size as f64 / img_size as f64;
                        for bx in boxes.iter_mut() {
                            bx.left *= factor;
                            bx.top *= factor;
                            bx.width *= factor;
                            bx.height *= factor;
                        }
                    }
                    // Radius matches `within_fov` exactly: (img * range/100) / 2.
                    let radius = |percent: i32| -> f64 {
                        let clamped = percent.clamp(10, 200);
                        (capture_size as f64 * clamped as f64 / 100.0) * 0.5
                    };
                    let circles = [
                        (radius(self.cfg.range_hotkey1), 0x00ff00u32),
                        (radius(self.cfg.sniper_range), 0x0000ffu32),
                    ];
                    // 瞄准点用采集像素画一个绿点（原程序 `Cv2.Circle(..., 4, Green, -1)`）：
                    // 「锁定准不准」直接看这个点有没有落在人身上。扳机在输出阶段优先，
                    // 绿点跟着它实际使用的部位走。
                    let dot_part = if target.trigger_active {
                        crate::aim::resolve_trigger(self.cfg.trigger_part, self.cfg.switch_mode)
                    } else {
                        target.plain_part
                    };
                    let aim = target
                        .locked
                        .filter(|target| target.index.is_some())
                        .and_then(|locked| {
                            // 绿点必须是输出路径实际用的那个点：同一个
                            // `stable_box` + `aim_point`，热键/扳机都不例外。
                            let factor = capture_size as f64 / img_size as f64;
                            let box_ = frame.stable_box(locked.index?)?;
                            let aim = edge::aim_point(
                                &box_,
                                dot_part,
                                self.cfg.offset_x,
                                img_size,
                                locked.head,
                            );
                            let shift = (img_size / 2) as f32;
                            Some((
                                (aim.0 + shift) as f64 * factor,
                                (aim.1 + shift) as f64 * factor,
                            ))
                        });
                    o.render(&boxes, &self.style, &circles, aim);
                }
            }
        } else if let Some(o) = self.overlay.as_mut() {
            o.clear();
        }
    }
}
