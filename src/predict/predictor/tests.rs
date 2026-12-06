use super::*;
use std::time::Duration;

fn box_at(x: f32) -> YoloPrediction {
    YoloPrediction {
        label: 0,
        score: 1.0,
        left: x - 20.0,
        right: x + 20.0,
        top: 20.0,
        bottom: 80.0,
    }
}

#[test]
fn velocity_follows_capture_time_with_irregular_frame_intervals() {
    let mut predictor = BoxPredictor::new();
    let start = Instant::now();
    for ms in [0, 7, 22, 30, 47, 55, 75, 90, 102, 119, 141, 160] {
        let observed = start + Duration::from_millis(ms);
        predictor.process(&[box_at(80.0 + ms as f32 * 0.4)], observed, None);
    }
    let (vx, vy) = predictor.velocity(0);
    assert!((0.37..0.41).contains(&vx), "estimated velocity: {vx}");
    assert!(vy.abs() < 1e-6);
}

#[test]
fn stationary_box_jitter_does_not_produce_velocity() {
    let mut predictor = BoxPredictor::new();
    let start = Instant::now();
    for frame in 0..40 {
        let observed = start + Duration::from_millis(frame * 8);
        let jitter = if frame % 2 == 0 { 1.0 } else { -1.0 };
        predictor.process(&[box_at(80.0 + jitter)], observed, None);
        assert_eq!(predictor.velocity(0), (0.0, 0.0));
    }
}

#[test]
fn camera_pan_is_separated_from_target_velocity_and_keeps_identity() {
    let mut stationary = BoxPredictor::new();
    let mut moving = BoxPredictor::new();
    let mut uncompensated = BoxPredictor::new();
    let start = Instant::now();
    for frame in 0..21 {
        let observed = start + Duration::from_millis(frame * 8);
        let x = 140.0 - frame as f32 * 3.0;
        let shift = (frame > 0).then_some((-3.0, 0.0));
        stationary.process(&[box_at(x)], observed, shift);
        let moving_box = box_at(x + 2.0 * frame as f32);
        moving.process(&[moving_box], observed, shift);
        uncompensated.process(&[moving_box], observed, None);
    }
    assert_eq!(stationary.velocity(0), (0.0, 0.0));
    assert!((0.22..=0.25).contains(&moving.velocity(0).0));
    assert!(uncompensated.velocity(0).0 < 0.0);
}

#[test]
fn the_overlay_box_is_led_ahead_of_the_current_detection() {
    let mut predictor = BoxPredictor::new();
    predictor.configure(PredictionMode::Aggressive, 100, 80);
    let start = Instant::now();
    let mut overlay = Vec::new();
    for frame in 0..24 {
        let observed = start + Duration::from_millis(frame * 8);
        overlay = predictor.process(&[box_at(100.0 + frame as f32 * 2.0)], observed, None);
    }
    // Aim uses the raw detection (left = 146 - 20); only the drawn box carries
    // the lead.
    assert!(overlay[0].left > 126.0 + 4.0);
}

#[test]
fn track_id_follows_the_target_across_detection_reordering() {
    let mut predictor = BoxPredictor::new();
    let start = Instant::now();
    predictor.process(&[box_at(80.0), box_at(200.0)], start, None);
    let left = predictor.track_id(0).unwrap();
    let right = predictor.track_id(1).unwrap();
    assert_ne!(left, right);

    predictor.process(
        &[box_at(200.0), box_at(80.0)],
        start + Duration::from_millis(8),
        None,
    );
    assert_eq!(predictor.track_id(0), Some(right));
    assert_eq!(predictor.track_id(1), Some(left));
}