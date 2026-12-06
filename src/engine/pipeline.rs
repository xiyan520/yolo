use super::*;

use super::driver::Driver;

use crate::predict::SmoothedBox;

/// Everything one captured + inferred frame produces before target selection.
pub(super) struct Frame {
    pub(super) img_size: usize,
    pub(super) capture_size: usize,
    pub(super) frame_dt_ms: f32,
    pub(super) sampled_at: Instant,
    pub(super) background_shift: Option<(f32, f32)>,
    pub(super) predictions: Vec<YoloPrediction>,
    /// Predicted + eased geometry, for the overlay only.
    pub(super) smoothed: Vec<SmoothedBox>,
    pub(super) enabled: Vec<bool>,
    pub(super) head_labels: Vec<i32>,
}

/// Scene displacement in model pixels caused by our own previous mouse output.
/// Moving the mouse right moves the camera right, so the content moves left.
pub(super) fn self_shift(
    last_sent: (i32, i32),
    img_size: usize,
    capture_size: usize,
) -> Option<(f32, f32)> {
    if last_sent == (0, 0) {
        return None;
    }
    let scale = img_size as f32 / capture_size as f32;
    Some((
        -(last_sent.0 as f32) * scale,
        -(last_sent.1 as f32) * scale,
    ))
}

impl Frame {
    /// Geometry used by the aim point: the detection selected **this frame**,
    /// exactly like `AimEngine.ProcessFrame` → `ComputeAimPixel`. The port used
    /// to aim at a time-filtered box; that box is also panned by the estimated
    /// camera shift, so any error in the shift estimate became a permanent
    /// left/right offset between the crosshair and the locked part.
    pub(super) fn stable_box(&self, index: usize) -> Option<YoloPrediction> {
        self.predictions.get(index).copied()
    }
}

impl Driver {
    /// Grabs the next fresh frame and runs the detector. `Ok(None)` means this
    /// iteration was consumed (capture error, stale desktop frame, infer error).
    pub(super) fn capture_frame(&mut self, idle_interval: Duration) -> Result<Option<Frame>> {
        let img_size = self.session.detector.img_size;
        let capture_size = self.session.capture_size;

        let capture_started = Instant::now();
        let (frame, frame_time) = match self
            .capture
            .grab(self.anchor.center.0, self.anchor.center.1)
        {
            Ok(result) => result,
            Err(err) => {
                publish_error(&self.shared, format!("截屏失败: {err}"));
                std::thread::sleep(idle_interval);
                return Ok(None);
            }
        };

        // 桌面这一帧没更新：模型看到的是同一张图，再推理、再瞄准只会把同一份
        // 误差重复施加。游戏 60–144 fps、我们的循环 300–500 fps，不挡就会在
        // 一个游戏帧里推四五次修正——这正是「锁定后左右小幅乱晃」。
        let Some(frame_time) = frame_time else {
            // 桌面没有新画面。每秒最多打一行，说明循环被屏幕刷新率牵着走
            // （这正是想要的行为：一个游戏帧只推一次修正）。
            self.stale_frames += 1;
            if self.stale_frames == 120
                && self
                    .wait_logged
                    .is_none_or(|at| at.elapsed() >= Duration::from_secs(1))
            {
                crate::logln!("[capture] 等待桌面新画面 · 循环已跟随刷新率");
                self.wait_logged = Some(Instant::now());
            }
            std::thread::sleep(Duration::from_millis(1));
            return Ok(None);
        };
        self.stale_frames = 0;
        let sampled_at = frame_time.at;
        if self.last_frame_at.is_some_and(|previous| sampled_at <= previous) {
            // A fallback capture may have a newer timestamp than the first
            // frame returned by a recovered duplication chain.
            return Ok(None);
        }

        // 真实帧间隔：压枪、跟随、提前量都按它积分，不再假设 60 fps。
        // 必须量「两次真正处理的帧」之间——桌面没更新的空转会把这个值压到 1 ms，
        // 于是压枪只按 1/30 的量输出。
        let frame_dt_ms = self
            .last_frame_at
            .map(|at| sampled_at.duration_since(at).as_secs_f32() * 1000.0)
            .unwrap_or(16.7)
            .clamp(0.5, 100.0);
        let frame = if self.session.capture_size != img_size {
            downscale_bgra(
                frame,
                self.session.capture_size,
                img_size,
                &mut self.session.scaled,
            );
            &self.session.scaled[..]
        } else {
            frame
        };
        let capture_ms = capture_started.elapsed().as_secs_f64() * 1000.0;

        let raw = match self.session.detector.infer(frame) {
            Ok(preds) => preds,
            Err(err) => {
                publish_error(&self.shared, format!("推理失败: {err}"));
                std::thread::sleep(idle_interval);
                return Ok(None);
            }
        };
        self.last_frame_at = Some(sampled_at);
        self.frames += 1;
        if std::env::var_os("IVE_DUMP_FRAME").is_some() {
            let dump_at = std::env::var("IVE_DUMP_AT")
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(1);
            if self.frames == dump_at {
                match crate::replay::save_bmp("frame0.bmp", frame, img_size) {
                    Ok(()) => crate::logln!("[debug] 已保存 frame0.bmp ({img_size}x{img_size})"),
                    Err(err) => crate::logwarn!("[debug] 保存帧失败: {err:#}"),
                }
            }
        }
        {
            let timing = self.session.detector.timing();
            self.perf_frames += 1;
            self.perf_capture += capture_ms;
            self.perf_pre += timing.preprocess_ms as f64;
            self.perf_run += timing.run_ms as f64;
            self.perf_post += timing.postprocess_ms as f64;
        }

        let (enabled, head_labels) = self
            .shared
            .classes
            .lock()
            .map(|c| {
                // 头部类别有两个用途：头框落在身体框里时去重，以及给部位 4
                // 提供瞄准锚点。锚点不跟类别开关走——关掉头部类别只是不让
                // 单独的远距离头框成为候选，不影响用它校准身体框的瞄点。
                let heads: Vec<i32> = c
                    .entries
                    .iter()
                    .filter(|entry| crate::classes::is_head_name(&entry.name))
                    .map(|entry| entry.id)
                    .collect();
                (c.enabled_table(), heads)
            })
            .unwrap_or_default();

        // 分数门槛：身体类按 `置信度`，头部类按低一档。
        let predictions: Vec<YoloPrediction> = raw
            .into_iter()
            .filter(|p| keep_prediction(p, self.cfg.confidence, img_size))
            .collect();

        let analysis_started = Instant::now();
        let background_shift = self.scene_motion.observe(
            frame, img_size, &predictions, frame_dt_ms < 100.0,
        );
        // 画面位移估计在快速拉枪时最容易失败（整帧都在动、超出搜索窗）。我们
        // 刚发出的 counts 本身就是这次位移：按开环假设换算回模型像素、取反向，
        // 当作兜底。没有它，跟踪器会把相机自己的移动当成目标速度，提前量反向
        // 把瞄点拉到目标后面，然后再弹回来——这就是拉枪一顿一顿的来源。
        let own_shift = self_shift(self.rt.last_sent, img_size, capture_size);
        let background_shift = background_shift.or(own_shift);
        let smoothed = self.predictor.process(&predictions, sampled_at, background_shift);
        self.perf_post += analysis_started.elapsed().as_secs_f64() * 1000.0;

        Ok(Some(Frame {
            img_size,
            capture_size,
            frame_dt_ms,
            sampled_at,
            background_shift,
            predictions,
            smoothed,
            enabled,
            head_labels,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pred() -> YoloPrediction {
        YoloPrediction {
            label: 0,
            score: 0.9,
            left: 100.0,
            top: 100.0,
            right: 140.0,
            bottom: 300.0,
        }
    }

    fn frame() -> Frame {
        Frame {
            img_size: 320,
            capture_size: 320,
            frame_dt_ms: 8.0,
            sampled_at: Instant::now(),
            background_shift: None,
            predictions: vec![pred()],
            smoothed: vec![SmoothedBox {
                left: 90.0,
                top: 90.0,
                width: 60.0,
                height: 220.0,
            }],
            enabled: vec![true],
            head_labels: Vec::new(),
        }
    }

    #[test]
    fn our_own_move_compensates_as_the_opposite_scene_shift() {
        assert_eq!(self_shift((0, 0), 320, 320), None);
        // 320 capture -> 320 model: a +4 count move shifts the scene -4.
        assert_eq!(self_shift((4, -2), 320, 320), Some((-4.0, 2.0)));
        // 640 capture -> 320 model: the same move is half as large in model px.
        assert_eq!(self_shift((4, -2), 320, 640), Some((-2.0, 1.0)));
    }

    #[test]
    fn stable_box_is_the_current_detection_not_the_filtered_overlay_box() {
        let frame = frame();
        let stable = frame.stable_box(0).unwrap();
        assert_eq!(
            (stable.left, stable.top, stable.right, stable.bottom),
            (100.0, 100.0, 140.0, 300.0)
        );
        assert!(frame.stable_box(1).is_none());
    }
}
