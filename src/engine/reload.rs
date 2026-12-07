use super::driver::Driver;
use super::mouse::MouseOutput;
use super::*;
use crate::predict::SceneMotion;

impl Driver {
    /// Returns false when the previous model was deleted and no replacement
    /// opened. The engine thread then waits for the next request.
    pub(super) fn reload(&mut self) -> bool {
        let Some((id, cfg)) = self.shared.reload_snapshot() else {
            return true;
        };
        let started = Instant::now();
        self.mouse.clear();
        crate::logln!("[engine] 重新加载模型/设置");
        let session = match open_session(&self.shared, &cfg) {
            Ok(session) => session,
            Err(error) => {
                return self.report_reload_failure(id, error);
            }
        };
        let capture = match self
            .capture
            .prepare_reload(session.capture_size, cfg.capture_method)
        {
            Ok(capture) => capture,
            Err(error) => return self.report_reload_failure(id, error.context("初始化截屏")),
        };
        if self.shared.stopping() || !self.shared.is_current_reload(id) {
            return true;
        }

        // Serial devices can be exclusive. Open the new input only after the
        // detector/capture are ready, and after the old worker releases its handle.
        let old_method = self.mouse.method;
        self.mouse.stop();
        let replacement = MouseOutput::start(self.shared.clone(), cfg.clone()).and_then(|worker| {
            if worker.method == cfg.move_method
                || (cfg.move_method == self.cfg.move_method && worker.method == old_method)
            {
                Ok(worker)
            } else {
                anyhow::bail!("请求的移动方式不可用（{}）", cfg.move_method);
            }
        });
        match replacement {
            Ok(worker)
                if !self.shared.stopping()
                    && self
                        .shared
                        .finish_reload(id, Ok(&session.resolved.entry.id)) =>
            {
                self.mouse = worker;
                self.capture.commit_reload(capture, session.capture_size);
                self.install_session(session);
                crate::logln!(
                    "[reload] 会话重建 {:.1} ms",
                    started.elapsed().as_secs_f64() * 1000.0
                );
            }
            Ok(worker) => {
                drop(worker);
                if !self.shared.stopping() {
                    if let Err(error) = self.restore_mouse(old_method) {
                        crate::logwarn!("[engine] 恢复输入失败，已暂停输出: {error:#}");
                    }
                }
            }
            Err(error) => {
                let error = match self.restore_mouse(old_method) {
                    Ok(()) => error,
                    Err(restore) => {
                        error.context(format!("恢复原输入失败，已暂停输出：{restore:#}"))
                    }
                };
                return self.report_reload_failure(id, error);
            }
        }
        true
    }

    fn restore_mouse(&mut self, old_method: i32) -> Result<()> {
        let mut cfg = self.cfg.clone();
        cfg.move_method = old_method;
        let worker = MouseOutput::start(self.shared.clone(), cfg)?;
        if worker.method != old_method {
            anyhow::bail!("原移动方式不可用（{old_method}）");
        }
        self.mouse = worker;
        Ok(())
    }

    fn report_reload_failure(&self, id: u64, error: anyhow::Error) -> bool {
        crate::logwarn!("[engine] 重载失败: {error:#}");
        if !self
            .shared
            .finish_reload(id, Err(format!("重载失败：{error:#}")))
        {
            return true;
        }
        self.shared
            .store
            .lock()
            .is_ok_and(|store| store.get(&self.session.resolved.entry.id).is_some())
    }

    fn install_session(&mut self, session: Session) {
        self.cfg = self.shared.config();
        self.rt = Runtime::from_config(&self.cfg);
        self.anchor = Anchor::resolve(&self.cfg);
        self.style = overlay_style(&self.cfg);
        self.overlay = None;
        self.overlay_rect = (i32::MIN, i32::MIN);
        self.session = session;
        self.last_frame_at = None;
        self.edge_aim = EdgeState::default();
        self.predictor = BoxPredictor::new();
        self.scene_motion = SceneMotion::default();
        self.predictor.configure(
            PredictionMode::from_raw(self.cfg.predict_mode),
            self.cfg.predict_strength,
            self.cfg.smooth,
        );
        install_classes(&self.shared, &self.session, &self.cfg);
        announce_session(&self.shared, &self.session, &self.cfg, self.mouse.method);
    }
}
