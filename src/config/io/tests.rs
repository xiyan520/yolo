use super::*;

#[test]
fn a_stale_level_is_replaced_by_the_speed_derived_one() {
    let mut cfg = Config {
        speed_x: 1290,
        aim_speed_level: 20,
        formula_version: 4,
        ..Config::default()
    };
    assert!(cfg.normalize());
    assert_eq!(cfg.speed_level(), 3);
    assert_eq!(cfg.aim_speed_level, 3);
}

#[test]
fn an_old_config_migrates_its_level_into_the_speed_first() {
    let mut cfg = Config {
        speed_x: 1300,
        aim_speed_level: 15,
        formula_version: 3,
        ..Config::default()
    };
    assert!(cfg.normalize());
    assert_eq!(cfg.speed_x, Config::speed_for_level(15));
    assert_eq!(cfg.speed_level(), 15);
    assert_eq!(cfg.aim_speed_level, 15);
}

#[test]
fn v2_speed_x_restore_is_currently_overwritten_by_v4_pending_decision() {
    // 记录现状，等待 R-08 决策；这不是“正确兼容契约”的背书。
    // 当前语义：v3 的 1300/1300 恢复只对 speed_y 留下结果；speed_x 由档位反解。
    let mut cfg = Config {
        formula_version: 2,
        speed_x: 333,
        speed_y: 148,
        aim_speed_level: 5,
        ..Config::default()
    };
    assert!(cfg.normalize());
    assert_eq!(cfg.formula_version, 4);
    assert_eq!(cfg.speed_x, Config::speed_for_level(5));
    assert_eq!(cfg.speed_y, 1300);
    assert_eq!(cfg.aim_speed_level, 5);
}

#[test]
fn normalize_is_idempotent_and_merges_legacy_fields() {
    let mut cfg = Config {
        formula_version: 2,
        speed_x: 333,
        speed_y: 148,
        range_hotkey1: 60,
        range_hotkey2: 90,
        aim_part: 1,
        aim_part2: 4,
        aim_part2_follow: false,
        image_size: 640,
        class_filter_on: false,
        move_method: 99,
        glass_transition: 999,
        switch_mode: 9,
        ..Config::default()
    };
    assert!(cfg.normalize());
    assert_eq!(cfg.range_hotkey2, 60);
    assert_eq!(
        (cfg.aim_part, cfg.aim_part2, cfg.aim_part2_follow),
        (1, 1, true)
    );
    assert_eq!(cfg.image_size, 0);
    assert!(cfg.class_filter_on);
    assert_eq!(cfg.move_method, MOVE_SENDINPUT);
    assert_eq!(cfg.glass_transition, 420);
    assert_eq!(cfg.switch_mode, 3);

    let snapshot = serde_json::to_value(&cfg).unwrap();
    assert!(!cfg.normalize());
    assert_eq!(serde_json::to_value(&cfg).unwrap(), snapshot);
}

#[test]
fn migration_matrix_lands_on_v4_and_stays_stable() {
    for version in 0..=4 {
        for (speed, level) in [(333, 5), (350, 5), (1300, 15), (1740, 20)] {
            let mut cfg = Config {
                formula_version: version,
                speed_x: speed,
                speed_y: 150,
                aim_speed_level: level,
                ..Config::default()
            };
            cfg.normalize();
            assert_eq!(cfg.formula_version, 4);
            assert_eq!(cfg.aim_speed_level, Config::level_from_speed(cfg.speed_x));
            let snapshot = serde_json::to_value(&cfg).unwrap();
            assert!(!cfg.normalize(), "version {version}, speed {speed}");
            assert_eq!(serde_json::to_value(&cfg).unwrap(), snapshot);
        }
    }
}

#[test]
fn missing_fields_use_defaults_and_upgrade_to_v4() {
    // 旧文件可能只有少数中文键；缺失字段必须落到默认值，再走同一条迁移。
    let mut cfg: Config = serde_json::from_str("{}").unwrap();
    assert_eq!(cfg.current_model, "");
    assert_eq!(cfg.capture_method, Config::default().capture_method);
    // `公式版本` has a field-level `default`, so a missing key is 0 (old),
    // not Config::default().normalize's 3; both migrate to v4.
    assert_eq!(cfg.formula_version, 0);
    assert!(cfg.normalize());
    assert_eq!(cfg.formula_version, 4);
    assert_eq!(cfg.speed_x, Config::speed_for_level(cfg.aim_speed_level));
}

#[test]
fn normalized_config_roundtrips_through_json() {
    let mut cfg = Config {
        formula_version: 2,
        speed_x: 333,
        speed_y: 148,
        aim_speed_level: 5,
        ..Config::default()
    };
    cfg.normalize();
    let text = serde_json::to_string(&cfg).unwrap();
    let mut decoded: Config = serde_json::from_str(&text).unwrap();
    assert!(!decoded.normalize());
    assert_eq!(
        serde_json::to_value(&cfg).unwrap(),
        serde_json::to_value(&decoded).unwrap()
    );
}

#[test]
fn speed_level_edges_are_clamped() {
    assert_eq!(Config::level_from_speed(0), 1);
    assert_eq!(Config::level_from_speed(i32::MAX), Config::MAX_SPEED_LEVEL);
    for level in [1, Config::MAX_SPEED_LEVEL] {
        assert_eq!(
            Config::level_from_speed(Config::speed_for_level(level)),
            level
        );
    }
}

#[test]
fn malformed_json_falls_back_to_defaults_and_repairs_the_file() {
    use crate::test_dir::TestDir;
    let dir = TestDir::new();
    let path = dir.path().join("config.json");
    std::fs::write(&path, "{ this is not json").unwrap();

    let cfg = Config::load_or_create(&path);
    assert_eq!(cfg.formula_version, 4);
    assert_eq!(cfg.current_model, Config::default().current_model);

    let text = std::fs::read_to_string(&path).unwrap();
    let mut reparsed: Config = serde_json::from_str(&text).unwrap();
    assert!(!reparsed.normalize());
    assert_eq!(reparsed.formula_version, 4);
}

#[test]
fn in_range_custom_values_are_preserved() {
    let level = 12;
    let mut cfg = Config {
        formula_version: 4,
        speed_x: Config::speed_for_level(level),
        aim_speed_level: level,
        glass_env: 50,
        glass_transition: 300,
        humanize_sigma: 10,
        switch_mode: 2,
        aim_hotkey_cycle: 2,
        aim_adsorb: 50,
        move_method: MOVE_MAKCU,
        disguise: 2,
        ..Config::default()
    };
    assert!(!cfg.normalize());
    assert_eq!(cfg.speed_x, Config::speed_for_level(level));
    assert_eq!(cfg.glass_env, 50);
    assert_eq!(cfg.glass_transition, 300);
    assert_eq!(cfg.humanize_sigma, 10);
    assert_eq!(cfg.switch_mode, 2);
    assert_eq!(cfg.aim_hotkey_cycle, 2);
    assert_eq!(cfg.aim_adsorb, 50);
    assert_eq!(cfg.move_method, MOVE_MAKCU);
    assert_eq!(cfg.disguise, 2);
}
