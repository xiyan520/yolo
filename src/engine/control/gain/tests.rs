use super::*;

#[test]
fn level_five_reproduces_the_original_counts() {
    let cfg = Config { speed_x: 1740, aim_deadzone: 2, ..Config::default() };
    let (x, _) = screen_delta(
        &cfg,
        320,
        320,
        AimCorrection { delta: (10.0, 0.0), moving: false },
    );
    assert!((3.8..=4.4).contains(&x), "level 5, 10 px -> {x} counts");
}

#[test]
fn a_moving_target_does_not_get_the_static_dead_band() {
    let cfg = Config { speed_x: 1740, aim_deadzone: 2, ..Config::default() };
    let correction = |moving| AimCorrection { delta: (1.5, 0.0), moving };
    let (moving_x, _) = screen_delta(&cfg, 320, 320, correction(true));
    assert!(moving_x > 0.0, "moving x={moving_x}");
    assert_eq!(screen_delta(&cfg, 320, 320, correction(false)), (0.0, 0.0));
}

#[test]
fn the_ratio_is_the_only_speed_knob() {
    let slow = Config { speed_x: Config::speed_for_level(3), ..Config::default() };
    let fast = Config { speed_x: Config::speed_for_level(15), ..Config::default() };
    let correction = AimCorrection { delta: (20.0, -10.0), moving: true };
    let (sx, sy) = screen_delta(&slow, 320, 320, correction);
    let (fx, fy) = screen_delta(&fast, 320, 320, correction);
    let want = f64::from(
        crate::aim::edge::converge_ratio(fast.speed_level()) as f32
            / crate::aim::edge::converge_ratio(slow.speed_level()) as f32,
    );
    assert!((f64::from(fx / sx) - want).abs() < 1e-3, "x: {sx} -> {fx}");
    assert!((f64::from(fy / sy) - want).abs() < 1e-3, "y: {sy} -> {fy}");
}

#[test]
fn the_output_never_exceeds_the_error_or_changes_its_direction() {
    let cfg = Config { speed_x: Config::speed_for_level(20), ..Config::default() };
    for delta in [(40.0, 0.0), (-3.0, 7.0), (0.0, -100.0), (2.0, 2.0)] {
        let (x, y) = screen_delta(
            &cfg,
            320,
            320,
            AimCorrection { delta, moving: true },
        );
        assert!(x * delta.0 >= 0.0 && y * delta.1 >= 0.0, "{delta:?} -> {x},{y}");
        assert!(x.abs() <= delta.0.abs().max(0.001), "{delta:?} -> {x}");
        assert!(y.abs() <= delta.1.abs().max(0.001), "{delta:?} -> {y}");
    }
}
