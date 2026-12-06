use super::*;

fn state() -> ConfigState {
    ConfigState::new(Config {
        current_model: "active".into(),
        ..Config::default()
    })
}

#[test]
fn rejected_reload_preserves_active_settings_and_live_edits() {
    let mut state = state();
    let capture = state.active.capture_method;
    state.edit(
        |cfg| {
            cfg.current_model = "broken".into();
            cfg.capture_method = 1 - capture;
        },
        false,
    );
    let (id, requested) = state.snapshot().unwrap();
    assert_eq!(requested.current_model, "broken");
    assert_eq!(requested.capture_method, 1 - capture);
    state.edit(|cfg| cfg.speed_x = 2000, false);
    assert_eq!(state.snapshot().unwrap().0, id);
    assert!(state.finish(id, Err("capture failed".into())));
    assert_eq!(state.active.current_model, "active");
    assert_eq!(state.active.capture_method, capture);
    assert_eq!(state.active.speed_x, 2000);
    assert_eq!(state.error.as_deref(), Some("capture failed"));
    assert!(state.snapshot().is_none());
}

#[test]
fn stale_results_cannot_commit_or_discard_the_latest_request() {
    let mut state = state();
    state.edit(|cfg| cfg.image_size = 320, false);
    let old = state.snapshot().unwrap().0;
    state.edit(|cfg| cfg.image_size += 320, false);
    let (latest, requested) = state.snapshot().unwrap();
    assert_eq!(requested.image_size, 640);
    assert!(!state.finish(old, Ok("stale")));
    assert!(!state.finish(old, Err("stale failure".into())));
    assert_eq!(state.active.current_model, "active");
    state.edit(|cfg| cfg.speed_x = 2100, false);
    assert!(state.finish(latest, Ok("active")));
    assert_eq!(state.active.image_size, 640);
    assert_eq!(state.active.speed_x, 2100);
    assert!(state.error.is_none());
}

#[test]
fn deleting_an_active_model_invalidates_in_flight_work_but_keeps_the_next_selection() {
    let mut state = state();
    state.edit(|cfg| cfg.current_model = "replacement".into(), false);
    let in_flight = state.snapshot().unwrap().0;
    assert!(state.remove_model("active"));
    assert!(state.active.current_model.is_empty());
    assert!(!state.finish(in_flight, Ok("replacement")));
    let (next, requested) = state.snapshot().unwrap();
    assert_eq!(requested.current_model, "replacement");
    assert!(state.finish(next, Ok("replacement")));
    assert_eq!(state.active.current_model, "replacement");
}

#[test]
fn deleting_a_pending_model_falls_back_to_the_active_model() {
    let mut state = state();
    state.edit(|cfg| cfg.current_model = "pending".into(), false);
    assert!(!state.remove_model("pending"));
    assert_eq!(state.snapshot().unwrap().1.current_model, "active");
}
