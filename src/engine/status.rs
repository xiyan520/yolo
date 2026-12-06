use super::*;

use super::driver::Driver;
use super::pipeline::Frame;
use super::targeting::Targeting;

impl Driver {
    pub(super) fn publish_status(&mut self, frame: &Frame, target: &Targeting) {
        self.fps_frames += 1;
        if self.fps_window.elapsed() < Duration::from_millis(500) {
            return;
        }

        let fps = self.fps_frames as f64 / self.fps_window.elapsed().as_secs_f64();
        self.fps_window = Instant::now();
        self.fps_frames = 0;
        self.log_tick += 1;
        if self.log_tick % 4 == 0 {
            crate::logln!(
                "[engine] {fps:.1} fps · {} 框 · 候选 {} · 目标 {}",
                frame.predictions.len(),
                target.candidate_count,
                target
                    .locked
                    .and_then(|t| t.index)
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| "-".to_string())
            );
            if target.candidate_count == 0 && !frame.predictions.is_empty() {
                let detail: Vec<String> = frame
                    .predictions
                    .iter()
                    .take(4)
                    .enumerate()
                    .map(|(index, p)| {
                        format!(
                            "{}: {:.0}x{:.0} @{:.2} 帧{}",
                            p.label,
                            p.width(),
                            p.height(),
                            p.score,
                            self.predictor.hits(index)
                        )
                    })
                    .collect();
                crate::logln!(
                    "[lock] 候选为空 · 瞄准中 {} · 轨道 {} · {}",
                    target.plain_active || target.trigger_active,
                    self.predictor.track_count(),
                    detail.join(" · ")
                );
            }
            if self.perf_frames > 0 {
                let n = self.perf_frames as f64;
                let total =
                    self.perf_capture + self.perf_pre + self.perf_run + self.perf_post;
                crate::logln!(
                    "[perf] 捕获 {:.1} ms · 预处理 {:.1} ms · 推理 {:.1} ms · 后处理 {:.1} ms · 合计 {:.1} ms/帧",
                    self.perf_capture / n,
                    self.perf_pre / n,
                    self.perf_run / n,
                    self.perf_post / n,
                    total / n
                );
            }
            self.perf_frames = 0;
            self.perf_capture = 0.0;
            self.perf_pre = 0.0;
            self.perf_run = 0.0;
            self.perf_post = 0.0;
        }
        if let Ok(mut status) = self.shared.status.lock() {
            status.running = true;
            status.fps = fps;
            status.boxes = frame.predictions.len();
            status.target = target.locked.and_then(|t| t.index);
            status.locked = target.locked.is_some();
            // 类别开关是 UI / 热键现场改的，两秒一次跟新，页脚不靠模型重载。
            if let Ok(classes) = self.shared.classes.lock() {
                status.class_enabled = classes.enabled_count();
                status.class_total = classes.len();
            }
            status.frames = self.frames;
            status.infer_on = self.shared.inferring();
            status.swallowed = self
                .mouse
                .swallowed
                .load(std::sync::atomic::Ordering::Relaxed);
            status.error = None;
        }
    }
}
