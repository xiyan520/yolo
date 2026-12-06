use super::*;

#[derive(Clone, PartialEq)]
struct SessionSettings {
    current_model: String,
    device: i32,
    gpu_index: i32,
    capture_method: i32,
    capture_scale: f32,
    image_size: i32,
    confidence: f32,
    move_method: i32,
    win32_output: i32,
}

impl SessionSettings {
    fn from_config(cfg: &Config) -> Self {
        Self {
            current_model: cfg.current_model.clone(),
            device: cfg.device,
            gpu_index: cfg.gpu_index,
            capture_method: cfg.capture_method,
            capture_scale: cfg.capture_scale,
            image_size: cfg.image_size,
            confidence: cfg.confidence,
            move_method: cfg.move_method,
            win32_output: cfg.win32_output,
        }
    }

    fn apply(&self, cfg: &mut Config) {
        cfg.current_model = self.current_model.clone();
        cfg.device = self.device;
        cfg.gpu_index = self.gpu_index;
        cfg.capture_method = self.capture_method;
        cfg.capture_scale = self.capture_scale;
        cfg.image_size = self.image_size;
        cfg.confidence = self.confidence;
        cfg.move_method = self.move_method;
        cfg.win32_output = self.win32_output;
    }
}

struct Reload {
    id: u64,
    settings: SessionSettings,
}

pub(super) struct ConfigState {
    pub(super) active: Config,
    pub(super) error: Option<String>,
    queued: Option<Reload>,
    revision: u64,
}

impl ConfigState {
    pub(super) fn new(active: Config) -> Self {
        Self {
            active,
            error: None,
            queued: None,
            revision: 0,
        }
    }

    fn queue(&mut self, settings: SessionSettings) {
        self.revision += 1;
        self.queued = Some(Reload {
            id: self.revision,
            settings,
        });
    }

    fn edit(&mut self, edit: impl FnOnce(&mut Config), force_reload: bool) -> bool {
        let active = SessionSettings::from_config(&self.active);
        let previous = self
            .queued
            .as_ref()
            .map_or(&active, |reload| &reload.settings)
            .clone();
        previous.apply(&mut self.active);
        edit(&mut self.active);
        let requested = SessionSettings::from_config(&self.active);
        active.apply(&mut self.active);
        if force_reload || requested != previous {
            self.queue(requested);
        }
        self.queued.is_some()
    }

    fn snapshot(&self) -> Option<(u64, Config)> {
        let reload = self.queued.as_ref()?;
        let mut cfg = self.active.clone();
        reload.settings.apply(&mut cfg);
        Some((reload.id, cfg))
    }

    fn finish(&mut self, id: u64, outcome: std::result::Result<&str, String>) -> bool {
        if self.queued.as_ref().is_none_or(|reload| reload.id != id) {
            return false;
        }
        let reload = self.queued.take().expect("matching reload");
        match outcome {
            Ok(model_id) => {
                reload.settings.apply(&mut self.active);
                self.active.current_model = model_id.to_string();
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
        true
    }

    fn remove_model(&mut self, id: &str) -> bool {
        let was_active = self.active.current_model == id;
        let mut settings = self.queued.as_ref().map_or_else(
            || SessionSettings::from_config(&self.active),
            |reload| reload.settings.clone(),
        );
        let was_requested = settings.current_model == id;
        if was_active {
            self.active.current_model.clear();
        }
        if was_requested {
            settings.current_model = self.active.current_model.clone();
        }
        if was_active || was_requested {
            self.queue(settings);
        }
        was_active
    }
}

impl Shared {
    pub fn edit_settings(&self, edit: impl FnOnce(&mut Config), force_reload: bool) -> Result<()> {
        let mut state = self
            .config_state
            .lock()
            .map_err(|_| anyhow::anyhow!("配置状态异常"))?;
        let pending = state.edit(edit, force_reload);
        self.reload.store(pending, Ordering::Release);
        self.config_gen.fetch_add(1, Ordering::SeqCst);
        state.active.save(&self.config_path)
    }

    pub fn model_removed(&self, id: &str) -> Result<()> {
        let mut state = self
            .config_state
            .lock()
            .map_err(|_| anyhow::anyhow!("配置状态异常"))?;
        let was_active = state.remove_model(id);
        self.reload.store(state.queued.is_some(), Ordering::Release);
        if was_active {
            self.config_gen.fetch_add(1, Ordering::SeqCst);
            state.active.save(&self.config_path)?;
        }
        Ok(())
    }

    pub fn reloading(&self) -> bool {
        self.reload.load(Ordering::Acquire)
    }

    pub(super) fn request_startup(&self) {
        if let Ok(mut state) = self.config_state.lock() {
            if state.queued.is_none() {
                let settings = SessionSettings::from_config(&state.active);
                state.queue(settings);
                self.reload.store(true, Ordering::Release);
            }
        }
    }

    pub(super) fn reload_snapshot(&self) -> Option<(u64, Config)> {
        if self.reloading() {
            self.config_state.lock().ok()?.snapshot()
        } else {
            None
        }
    }

    pub(super) fn is_current_reload(&self, id: u64) -> bool {
        self.config_state
            .lock()
            .is_ok_and(|state| state.queued.as_ref().is_some_and(|reload| reload.id == id))
    }

    pub(super) fn finish_reload(
        &self,
        id: u64,
        outcome: std::result::Result<&str, String>,
    ) -> bool {
        let Ok(mut state) = self.config_state.lock() else {
            return false;
        };
        let success = outcome.is_ok();
        if !state.finish(id, outcome) {
            return false;
        }
        self.config_gen.fetch_add(1, Ordering::SeqCst);
        self.reload.store(false, Ordering::Release);
        if success {
            if let Err(err) = state.active.save(&self.config_path) {
                crate::logwarn!("[config] 会话已生效，保存失败: {err:#}");
                state.error = Some(format!("会话已生效，保存配置失败: {err:#}"));
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;
