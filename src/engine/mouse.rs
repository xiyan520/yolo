use super::*;

use std::sync::mpsc::sync_channel;

const OUTPUT_INTERVAL: Duration = Duration::from_nanos(1_000_000_000 / 120);
const MAX_FRAME_AGE: Duration = Duration::from_millis(70);

#[derive(Clone, Copy)]
pub(super) enum Binding {
    Primary {
        key: i32,
        modifier: i32,
    },
    Toggle {
        key: i32,
        modifier: i32,
        held: bool,
    },
    Secondary {
        key: i32,
        primary: i32,
        modifier: i32,
        sniper: i32,
    },
}

impl Binding {
    fn active(self, synthetic_left: bool) -> bool {
        let held = |key, modifier| key_down(key) && (modifier <= 0 || key_down(modifier));
        match self {
            Self::Primary { key, modifier } => held(key, modifier),
            Self::Toggle {
                key,
                modifier,
                held: was_held,
            } => was_held || !held(key, modifier),
            Self::Secondary {
                key,
                primary,
                modifier,
                sniper,
            } => {
                (key != 1 || !synthetic_left)
                    && key_down(key)
                    && !held(primary, modifier)
                    && !key_down(sniper)
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Action {
    Trigger {
        key: i32,
        movement: (i32, i32),
        interval: Option<Duration>,
    },
    /// Edge aim: one pixel-derived move per fresh frame, gated by the binding.
    /// Recoil is already folded into `aim` when a target is in range (目标
    /// `aimPxY += num11`); the standalone straight push is `Action::Recoil`.
    Edge {
        binding: Binding,
        aim: (i32, i32),
        duration_ms: i32,
    },
    Recoil(i32, i32),
}

#[derive(Clone, Copy)]
struct Request {
    frame: u64,
    config_gen: u64,
    at: Instant,
    action: Action,
}

pub(super) struct MouseOutput {
    latest: Arc<Mutex<Option<Request>>>,
    shutdown: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    pub(super) method: i32,
    pub(super) swallowed: Arc<AtomicU64>,
    pub(super) moves: Arc<AtomicU64>,
    pub(super) left_down: Arc<AtomicBool>,
    /// Shared with `Input`: dropping the rest of a running Bezier curve.
    curve_cancel: Arc<AtomicBool>,
}

impl MouseOutput {
    pub(super) fn start(shared: Arc<Shared>, cfg: Config) -> Result<Self> {
        let latest = Arc::new(Mutex::new(None));
        let shutdown = Arc::new(AtomicBool::new(false));
        let left_down = Arc::new(AtomicBool::new(false));
        let curve_cancel = Arc::new(AtomicBool::new(false));
        let (ready, initialized) = sync_channel(1);
        let worker_latest = latest.clone();
        let worker_shutdown = shutdown.clone();
        let worker_left = left_down.clone();
        let worker_cancel = curve_cancel.clone();
        let worker = std::thread::Builder::new()
            .name(crate::hide::thread_name())
            .spawn(move || {
                let input = Input::new(&cfg, worker_cancel);
                if ready
                    .send((input.method, input.swallowed.clone(), input.moves.clone()))
                    .is_ok()
                {
                    run(
                        input,
                        &shared,
                        &worker_latest,
                        &worker_shutdown,
                        &worker_left,
                    );
                }
            })
            .context("启动鼠标输出线程")?;
        let (method, swallowed, moves) = initialized.recv().context("初始化鼠标输出")?;
        Ok(Self {
            latest,
            shutdown,
            worker: Some(worker),
            method,
            swallowed,
            moves,
            left_down,
            curve_cancel,
        })
    }

    pub(super) fn publish(&self, frame: u64, config_gen: u64, at: Instant, action: Action) {
        if let Ok(mut latest) = self.latest.lock() {
            *latest = Some(Request {
                frame,
                config_gen,
                at,
                action,
            });
        }
        // `CommandPump` signals its thread on enqueue; the worker must not wait
        // for the next 120 Hz tick, which would delay every aim move by up to 8 ms.
        self.wake();
    }

    pub(super) fn clear(&self) {
        if let Ok(mut latest) = self.latest.lock() {
            *latest = None;
        }
        self.curve_cancel.store(true, Ordering::Relaxed);
        self.wake();
    }

    /// `CommandPump.CancelPendingAimMoves`: stop the rest of the current curve.
    pub(super) fn cancel_curve(&self) {
        self.curve_cancel.store(true, Ordering::Relaxed);
        self.wake();
    }

    fn wake(&self) {
        if let Some(worker) = &self.worker {
            worker.thread().unpark();
        }
    }

    pub(super) fn stop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
    }
}

impl Drop for MouseOutput {
    fn drop(&mut self) {
        self.stop();
    }
}

mod worker;
use self::worker::run;
