use super::*;

fn send(input: &mut Input, movement: (i32, i32)) -> bool {
    if movement == (0, 0) {
        return false;
    }
    input.move_rel(movement.0, movement.1);
    true
}

/// Edge Move: target `AimCommandExecutor` sets `bezier = KmBezierEnabled &&
/// method != 7`, so the pump curves the aim instead of the ≤6 px linear split.
/// Recoil already rides this vector (target's `aimPxY += num11`).
fn send_edge(input: &mut Input, aim: (i32, i32), duration_ms: i32) -> bool {
    if aim == (0, 0) {
        return false;
    }
    input.move_aim_bezier(aim.0, aim.1, duration_ms);
    true
}

fn jittered_interval() -> Duration {
    // 固定 120 Hz 节拍本身是可匹配的时序指纹，抖 ±10% 不改变输出能力。
    OUTPUT_INTERVAL.mul_f64(0.9 + rand::random::<f64>() * 0.2)
}

pub(super) fn run(
    mut input: Input,
    shared: &Shared,
    latest: &Mutex<Option<Request>>,
    shutdown: &AtomicBool,
    left_down: &AtomicBool,
) {
    let mut next = Instant::now();
    let mut seen = None;
    let mut last_shot: Option<Instant> = None;

    while !shutdown.load(Ordering::Acquire) && !shared.stopping() {
        let mut now = Instant::now();
        if now < next {
            // `publish` / `clear` unpark the worker: a new frame's move must
            // start immediately, not at the next 120 Hz tick (up to 8 ms late).
            // A timeout here is the regular tick for trigger hold/release.
            std::thread::park_timeout(next - now);
            if shutdown.load(Ordering::Acquire) || shared.stopping() {
                continue;
            }
            now = Instant::now();
        }
        next = now + jittered_interval();
        let request = latest.lock().ok().and_then(|slot| *slot);
        let usable = request.filter(|request| {
            shared.inferring()
                && !shared.reload.load(Ordering::Relaxed)
                && request.config_gen == shared.config_gen.load(Ordering::SeqCst)
                && now.saturating_duration_since(request.at) < MAX_FRAME_AGE
        });
        let mut keep_trigger = false;
        if let Some(request) = usable {
            let fresh = seen != Some(request.frame);
            seen = Some(request.frame);
            match request.action {
                Action::Trigger {
                    key,
                    movement,
                    interval,
                } if key_down(key) => {
                    keep_trigger = interval.is_none();
                    if fresh {
                        send(&mut input, movement);
                        if let Some(interval) = interval {
                            if last_shot.is_none_or(|at| now.duration_since(at) >= interval) {
                                input.press_left();
                                std::thread::sleep(Duration::from_millis(2));
                                input.release_left();
                                last_shot = Some(Instant::now());
                            }
                        } else if !input.left_down() {
                            input.press_left();
                        }
                    }
                }
                Action::Edge {
                    binding,
                    aim,
                    duration_ms,
                } if binding.active(input.left_down()) => {
                    if fresh {
                        send_edge(&mut input, aim, duration_ms);
                    }
                }
                Action::Recoil(dx, dy) if key_down(1) && fresh => {
                    send(&mut input, (dx, dy));
                }
                _ => {}
            }
        } else {
            seen = request.map(|request| request.frame);
        }
        if !keep_trigger {
            input.release_left();
        }
        left_down.store(input.left_down(), Ordering::Relaxed);
    }

    input.release_left();
    left_down.store(false, Ordering::Relaxed);
}
