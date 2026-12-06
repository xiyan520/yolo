use super::*;

#[test]
fn strong_near_box_confirms_in_25ms() {
    assert_eq!(confirm_ms(0.30, 80.0, 0.90, 0.45), 25.0);
}

#[test]
fn mid_box_uses_the_base_40ms() {
    assert_eq!(confirm_ms(0.18, 40.0, 0.90, 0.45), 40.0);
}

#[test]
fn weak_far_box_waits_longer() {
    assert_eq!(confirm_ms(0.08, 8.0, 0.30, 0.45), 68.0);
}

#[test]
fn secondary_aim_key_accepts_fire_but_rejects_duplicates() {
    assert!(special_key(2, 1, true));
    assert!(special_key(1, 2, true));
    assert!(!special_key(2, 2, true));
    assert!(!special_key(0, 1, true));
    assert!(!special_key(2, 1, false));
}
