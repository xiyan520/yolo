//! `NebulaForgeX.Core.Aim.AimPartLevel`: five aim-part steps used by the
//! client's part-up/part-down hotkeys.
//!
//! The target cycles levels `[head, upper chest, centre, thigh, leg]`, which
//! map to aim parts `[4, 2, 0, -3, -5]`. `FromAimPart` picks the nearest step,
//! so a config value that is not one of those five still has a position in the
//! cycle.

const LEVEL_TO_PART: [i32; 5] = [4, 2, 0, -3, -5];

pub fn part_of_level(level: i32) -> i32 {
    LEVEL_TO_PART[level.clamp(1, 5) as usize - 1]
}

/// `AimPartLevel.FromAimPart`: nearest level, ties resolve to the lower level.
pub fn level_of_part(part: i32) -> i32 {
    let mut best = 3;
    let mut best_distance = i32::MAX;
    for (index, level_part) in LEVEL_TO_PART.iter().enumerate() {
        let distance = (level_part - part).abs();
        if distance < best_distance {
            best_distance = distance;
            best = index as i32 + 1;
        }
    }
    best
}

/// `RuntimeHotkeys.TickAdjustmentHotkeys`: up goes toward the head, down toward
/// the legs, wrapping at both ends.
pub fn cycle(part: i32, up: bool) -> i32 {
    let level = level_of_part(part);
    let next = if up {
        if level <= 1 { 5 } else { level - 1 }
    } else if level >= 5 {
        1
    } else {
        level + 1
    };
    part_of_level(next)
}

/// `AimEngine.ResolveAimPart`: sniper wins over special, then `SwitchMode`
/// forces a fixed part.
#[allow(clippy::too_many_arguments)]
pub fn resolve(
    aim_part: i32,
    aim_part2: i32,
    aim_part3: i32,
    part2_follow: bool,
    part3_follow: bool,
    switch_mode: i32,
    special: bool,
    sniper: bool,
) -> i32 {
    let value = if sniper {
        if part3_follow { aim_part } else { aim_part3 }
    } else if special {
        if part2_follow { aim_part } else { aim_part2 }
    } else {
        aim_part
    };
    let value = match switch_mode {
        1 => 4,
        2 => 0,
        3 => -5,
        _ => value,
    };
    value.clamp(-5, 5)
}

/// `AimEngine.ResolveTriggerAimPart`: trigger part with the same `SwitchMode`
/// override as normal aiming.
pub fn resolve_trigger(trigger_part: i32, switch_mode: i32) -> i32 {
    let value = match switch_mode {
        1 => 4,
        2 => 0,
        3 => -5,
        _ => trigger_part,
    };
    value.clamp(-5, 5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_levels_map_to_the_target_parts() {
        let parts: Vec<i32> = (1..=5).map(part_of_level).collect();
        assert_eq!(parts, vec![4, 2, 0, -3, -5]);
    }

    #[test]
    fn nearest_level_uses_the_first_tie() {
        assert_eq!(level_of_part(0), 3);
        assert_eq!(level_of_part(1), 2);
        assert_eq!(level_of_part(-5), 5);
        assert_eq!(level_of_part(99), 1);
    }

    #[test]
    fn cycling_wraps_at_both_ends() {
        assert_eq!(cycle(4, true), -5);
        assert_eq!(cycle(4, false), 2);
        assert_eq!(cycle(-5, false), 4);
        assert_eq!(cycle(-5, true), -3);
    }

    #[test]
    fn resolve_follows_the_target_precedence() {
        // special uses AimPart when following, otherwise AimPart2
        assert_eq!(resolve(0, 2, 4, true, false, 0, true, false), 0);
        assert_eq!(resolve(0, 2, 4, false, false, 0, true, false), 2);
        // sniper wins over special
        assert_eq!(resolve(0, 2, 4, false, false, 0, true, true), 4);
        assert_eq!(resolve(0, 2, 4, false, true, 0, false, true), 0);
        // SwitchMode forces head / centre / legs
        assert_eq!(resolve(0, 2, 4, true, false, 1, false, false), 4);
        assert_eq!(resolve(4, 2, 4, true, false, 2, false, true), 0);
        assert_eq!(resolve(0, 2, 4, true, false, 3, false, false), -5);
    }

    #[test]
    fn trigger_part_obeys_switch_mode() {
        assert_eq!(resolve_trigger(2, 0), 2);
        assert_eq!(resolve_trigger(2, 1), 4);
        assert_eq!(resolve_trigger(2, 2), 0);
        assert_eq!(resolve_trigger(2, 3), -5);
    }
}
