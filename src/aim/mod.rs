//! Aiming maths and target locking; the live aim chain is `edge`, ported from
//! the NebulaForgeX `AimEngine`.

/// What a `部位` value means on screen. The UI and the `[aim]` log share this
/// table so the operator never has to remember that `4` is the head.
///
/// The rows follow the measured anchors in `README.md` (1.8 m body, `4` = head
/// centre at 40 % of the box height above the centre).
pub fn part_label(part: i32) -> &'static str {
    match part {
        5 => "头顶",
        4 => "头部",
        3 => "颈/下巴",
        2 => "上胸/肩",
        1 => "胸部",
        0 => "身体中心",
        -1 => "腹部",
        -2 => "胯部",
        -3 => "大腿",
        _ => "腿部",
    }
}

/// Distance readout shown next to a box. Ported from the overlay projection in
/// `OverlayService`: a 1.8 m tall player, projected onto the game window with
/// the configured vertical FOV, with the same area-based fallback as the
/// original when the FOV is unusable.
pub fn distance_estimate(box_w: f64, box_h: f64, game_height: f64, vfov: f32) -> f64 {
    if vfov > 0.0 && box_h > 0.0 && game_height > 0.0 {
        let tan_half = ((vfov as f64) * std::f64::consts::PI / 180.0 / 2.0).tan();
        if tan_half > 0.0 {
            let distance = 1.8 * game_height / (box_h * tan_half * 2.0);
            let jitter = 5.0 + distance / 10.0 * 0.5;
            return (distance + jitter).max(1.0).round();
        }
    }
    let area = box_w * box_h;
    if area > 0.0 {
        let distance = 1000.0 / (area / 100.0).max(1.0).sqrt();
        let jitter = 5.0 + distance / 10.0 * 0.5;
        (distance + jitter).max(1.0).round()
    } else {
        999.0
    }
}

mod lock;
mod part_level;
// The aim chain ported from the NebulaForgeX client. Crate-visible so the
// engine can call the pure helpers.
pub(crate) mod edge;

pub use edge::EdgeState;
pub use lock::LockedTarget;
pub use part_level::{
    cycle as cycle_part_level, resolve as resolve_aim_part, resolve_trigger,
};
