use super::*;
use super::mouse::MouseOutput;
use super::shared::Status;
use crate::predict::SceneMotion;

/// One inference-loop instance. Every per-frame local of the old monolithic
/// `engine_loop` lives here so the stages can be split across files.
pub(super) struct Driver {
    pub(super) shared: Arc<Shared>,
    pub(super) running: Arc<AtomicBool>,
    pub(super) cfg: Config,
    pub(super) rt: Runtime,
    pub(super) edge: Edge,
    pub(super) edge_aim: EdgeState,
    pub(super) anchor: Anchor,
    pub(super) overlay: Option<Overlay>,
    pub(super) overlay_rect: (i32, i32),
    pub(super) style: OverlayStyle,
    pub(super) predictor: BoxPredictor,
    pub(super) scene_motion: SceneMotion,
    pub(super) session: Session,
    pub(super) capture: Capture,
    pub(super) mouse: MouseOutput,
    pub(super) log_tick: u32,
    pub(super) fps_window: Instant,
    pub(super) fps_frames: u32,
    pub(super) perf_frames: u32,
    pub(super) perf_capture: f64,
    pub(super) perf_pre: f64,
    pub(super) perf_run: f64,
    pub(super) perf_post: f64,
    pub(super) frames: u64,
    pub(super) last_frame_at: Option<Instant>,
    pub(super) stale_frames: u64,
    /// 上一次打印“等待桌面新画面”的时间：间歇刷新时最多每秒一行。
    pub(super) wait_logged: Option<Instant>,
    pub(super) last_render: Instant,
    /// 覆盖层空闲计时：10 秒无内容就销毁窗口，见 `render_overlay`。
    pub(super) overlay_idle: Option<Instant>,
    /// `IVE_AIM_TRACE=1`: one line per Edge frame with every aim input/output.
    pub(super) aim_trace: bool,
}

impl Driver {
    pub(super) fn new(
        shared: Arc<Shared>,
        cfg: Config,
        session: Session,
        capture: Capture,
        mouse: MouseOutput,
    ) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let mut predictor = BoxPredictor::new();
        predictor.configure(
            PredictionMode::from_raw(cfg.predict_mode),
            cfg.predict_strength,
            cfg.smooth,
        );

        install_classes(&shared, &session, &cfg);
        announce_session(&shared, &session, &cfg, mouse.method);
        let anchor = Anchor::resolve(&cfg);
        let style = overlay_style(&cfg);

        Self {
            shared,
            running,
            cfg: cfg.clone(),
            rt: Runtime::from_config(&cfg),
            edge: Edge::default(),
            edge_aim: EdgeState::default(),
            anchor,
            overlay: None,
            overlay_rect: (i32::MIN, i32::MIN),
            style,
            predictor,
            scene_motion: SceneMotion::default(),
            session,
            capture,
            mouse,
            log_tick: 0,
            fps_window: Instant::now(),
            fps_frames: 0,
            perf_frames: 0,
            perf_capture: 0.0,
            perf_pre: 0.0,
            perf_run: 0.0,
            perf_post: 0.0,
            frames: 0,
            last_frame_at: None,
            stale_frames: 0,
            wait_logged: None,
            last_render: Instant::now(),
            overlay_idle: None,
            aim_trace: std::env::var_os("IVE_AIM_TRACE").is_some(),
        }
    }

    pub(super) fn run(&mut self) -> Result<()> {
        let result = loop {
            if self.shared.stopping() {
                break Ok(());
            }
            if !self.reload() {
                break Ok(());
            }
            if let Err(error) = self.tick() {
                break Err(error);
            }
        };
        self.running.store(false, Ordering::Relaxed);
        self.mouse.stop();
        self.overlay = None;
        self.shared.update_status(|status| *status = Status::default());
        crate::logln!("[engine] 已停止");
        result
    }

    fn tick(&mut self) -> Result<()> {
        self.refresh_live_settings();
        if !self.hotkey_capture() {
            return Ok(());
        }
        self.handle_edges();
        self.handle_global_hotkeys();

        let frame_interval = Duration::from_millis(self.cfg.frame_interval());
        // 帧间隔 = 0 means "unthrottled", but an idle or failing loop must still
        // give the CPU back instead of spinning.
        let idle_interval = frame_interval.max(Duration::from_millis(8));
        let started = Instant::now();

        if !self.shared.inferring() || self.shared.stopping() {
            self.mouse.clear();
            self.rt.reset_aim_motion();
            self.rt.last_sent = (0, 0);
            std::thread::sleep(idle_interval);
            return Ok(());
        }

        let Some(frame) = self.capture_frame(idle_interval)? else {
            return Ok(());
        };
        let target = self.target(&frame);
        let recoil = self.recoil(&target);
        self.publish_mouse_output(&frame, &target, recoil);

        crate::overlay::pump();
        self.anchor.refresh();
        self.render_overlay(&frame, &target);
        self.publish_status(&frame, &target);

        let elapsed = started.elapsed();
        if elapsed < frame_interval {
            std::thread::sleep(frame_interval - elapsed);
        }
        Ok(())
    }

    fn refresh_live_settings(&mut self) {
        // Live settings: any UI edit bumps the generation. Re-read without
        // rebuilding the session so 步进 / 开关 take effect immediately.
        let gen = self.shared.config_gen.load(Ordering::SeqCst);
        if gen != self.rt.config_gen {
            self.rt.config_gen = gen;
            self.cfg = self.shared.config();
            self.rt.apply_from(&self.cfg);
            self.style = overlay_style(&self.cfg);
            self.predictor.configure(
                PredictionMode::from_raw(self.cfg.predict_mode),
                self.cfg.predict_strength,
                self.cfg.smooth,
            );
        }
    }

    fn handle_global_hotkeys(&mut self) {
        if self.edge.pressed(self.cfg.key_f4) {
            let _ = self.shared.persist();
            self.shared.request_stop();
        }
        // `F9`: hide / restore this window (`myclass.CDmVWtREGihwsmEbltJLsXkQbStt`).
        if self.edge.pressed(self.cfg.key_f9) {
            match crate::winutil::toggle_main_window() {
                Some(true) => crate::logln!("[ui] 窗口已显示"),
                Some(false) => {
                    crate::logln!("[ui] 窗口已隐藏（再按 F9 恢复）");
                    if let Some(o) = self.overlay.as_mut() {
                        o.clear();
                    }
                }
                None => crate::logwarn!("[ui] 未找到主窗口，F9 无效"),
            }
        }
        if self.edge.pressed(self.cfg.key_f10) {
            let next = !self.shared.inferring();
            self.shared.set_inferring(next);
            crate::logln!("[engine] 推理{}", if next { "已开启" } else { "已停止" });
        }
    }
}
