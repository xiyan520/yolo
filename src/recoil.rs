//! 压枪：目标 `AimEngine.ProcessFrame` 的纵向补偿。
//!
//! 每处理一帧只加一次 `max(1, 强度/3)` 像素：没有起转、没有释放状态、
//! 没有横向补偿、没有亚像素累加。瞄准键按住且目标在范围内时，它并入瞄准
//! 点一起乘 `ConvergeRatio`、一起进 `ShapeMove`；没有瞄准输出时按原值
//! 直落（目标 `Move(0, num11)`）。

/// 一帧的纵向压枪像素（模型/采集像素）。
pub fn step_y(left_down: bool, selected: bool, enabled: bool, strength: i32) -> i32 {
    if left_down && selected && enabled && strength > 0 {
        (strength / 3).max(1)
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_step_is_strength_over_three_with_a_floor_of_one() {
        assert_eq!(step_y(true, true, true, 15), 5);
        assert_eq!(step_y(true, true, true, 60), 20);
        assert_eq!(step_y(true, true, true, 3), 1);
        assert_eq!(step_y(true, true, true, 1), 1);
        assert_eq!(step_y(true, true, true, 0), 0);
    }

    #[test]
    fn recoil_needs_the_physical_button_a_selected_target_and_the_switch() {
        assert_eq!(step_y(false, true, true, 60), 0);
        assert_eq!(step_y(true, false, true, 60), 0);
        assert_eq!(step_y(true, true, false, 60), 0);
        assert_eq!(step_y(true, true, true, 60), 20);
    }

    #[test]
    fn every_processed_frame_gets_the_same_step_without_a_ramp() {
        // 目标没有起转/释放状态：第一帧和第一千帧相同，也不会累加。
        let first = step_y(true, true, true, 60);
        let later = step_y(true, true, true, 60);
        assert_eq!(first, later);
        assert_eq!(first, 20);
    }
}
