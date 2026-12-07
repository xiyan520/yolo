use std::time::Instant;

use super::driver::Driver;
use super::mouse::MouseOutput;
use super::*;

pub fn start(shared: Arc<Shared>) -> JoinHandle<()> {
    std::thread::Builder::new()
        .name(crate::hide::thread_name())
        .spawn(move || {
            shared.request_startup();
            while let Some((session, capture, mouse)) = wait_for_session(&shared, |cfg| {
                let session = open_session(&shared, cfg)?;
                let capture = Capture::new(
                    session.capture_size,
                    cfg.capture_method,
                    &cfg.window_title,
                )
                .context("初始化截屏")?;
                let mouse = MouseOutput::start(shared.clone(), cfg.clone())?;
                let model_id = session.resolved.entry.id.clone();
                Ok(((session, capture, mouse), model_id))
            }) {
                let outcome =
                    Driver::new(shared.clone(), shared.config(), session, capture, mouse).run();
                if let Err(err) = outcome {
                    crate::logwarn!("[engine] 停止: {err:#}");
                    shared.update_status(|status| {
                        status.running = false;
                        status.error = Some(format!("{err:#}"));
                    });
                    break;
                }
            }
        })
        .expect("spawn engine thread")
}

fn wait_for_session<T>(
    shared: &Shared,
    mut prepare: impl FnMut(&Config) -> Result<(T, String)>,
) -> Option<T> {
    while !shared.stopping() {
        let Some((id, cfg)) = shared.reload_snapshot() else {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        let started = Instant::now();
        match prepare(&cfg) {
            Ok((prepared, model_id)) => {
                crate::logln!(
                    "[engine] 会话初始化 {:.1} ms",
                    started.elapsed().as_secs_f64() * 1000.0
                );
                if !shared.stopping() && shared.finish_reload(id, Ok(&model_id)) {
                    return Some(prepared);
                }
            }
            Err(err) => {
                crate::logwarn!(
                    "[engine] 初始化会话失败 ({:.1} ms): {err:#}",
                    started.elapsed().as_secs_f64() * 1000.0
                );
                shared.finish_reload(id, Err(format!("初始化会话失败：{err:#}")));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;
    use crate::test_dir::TestDir;

    #[test]
    fn startup_failure_waits_for_a_new_request_and_recovers() {
        let dir = TestDir::new();
        let path = dir.path().join("config.json");
        let shared = Shared::new(
            Config {
                current_model: "invalid".into(),
                ..Config::default()
            },
            ModelStore::load_at(dir.path().join("models")),
            path.clone(),
        );
        shared.request_startup();
        let (attempted, attempts) = mpsc::channel();
        let (ready, allow_commit) = mpsc::channel();
        let worker_state = shared.clone();
        let worker = std::thread::spawn(move || {
            wait_for_session(&worker_state, |cfg| {
                attempted.send(cfg.current_model.clone()).unwrap();
                if cfg.current_model == "recovered" {
                    allow_commit
                        .recv_timeout(Duration::from_secs(2))
                        .context("commit gate")?;
                    Ok((42, cfg.current_model.clone()))
                } else {
                    anyhow::bail!("invalid model");
                }
            })
        });
        let first = attempts.recv_timeout(Duration::from_secs(2));
        let repeated = attempts.recv_timeout(Duration::from_millis(100));
        let error = shared.status().error;
        let edit = shared.edit_settings(|cfg| cfg.current_model = "recovered".into(), true);
        let second = attempts.recv_timeout(Duration::from_secs(2));
        let pending_disk = std::fs::read_to_string(&path)
            .map(|text| serde_json::from_str::<Config>(&text).unwrap().current_model);
        let _ = ready.send(());
        if second.is_err() {
            shared.request_stop();
        }
        let result = worker.join().unwrap();
        assert_eq!(first.unwrap(), "invalid");
        assert!(matches!(repeated, Err(mpsc::RecvTimeoutError::Timeout)));
        assert!(error.unwrap().contains("invalid model"));
        edit.unwrap();
        assert_eq!(second.unwrap(), "recovered");
        assert_eq!(pending_disk.unwrap(), "invalid");
        assert_eq!(result, Some(42));
        assert_eq!(Config::load_or_create(&path).current_model, "recovered");
        assert!(shared.status().error.is_none());
    }

    #[test]
    fn closing_while_waiting_does_not_start_another_session() {
        let dir = TestDir::new();
        let shared = Shared::new(
            Config::default(),
            ModelStore::load_at(dir.path().join("models")),
            dir.path().join("config.json"),
        );
        shared.request_stop();
        shared.request_startup();
        let result = wait_for_session::<()>(&shared, |_| panic!("wait should stop"));
        assert!(result.is_none());
    }
}
