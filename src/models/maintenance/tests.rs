use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;

use super::*;
use crate::test_dir::TestDir;

fn fixture() -> (TestDir, ModelStore, PathBuf) {
    let directory = TestDir::new();
    let mut store = ModelStore::load_at(directory.path().to_path_buf());
    let source = directory.path().join("model.onnx");
    fs::write(&source, b"plain model").unwrap();
    store.entries.push(
        serde_json::from_value(serde_json::json!({
            "id": "test",
            "name": "test",
            "filePath": source,
        }))
        .unwrap(),
    );
    store.save().unwrap();
    (directory, store, source)
}

fn lock_against_rename_or_delete(path: &Path) -> File {
    const SHARE_READ_WRITE: u32 = 3;
    OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ_WRITE)
        .open(path)
        .unwrap()
}

#[test]
fn failed_index_replace_keeps_the_old_entry_and_file() {
    let (directory, mut store, source) = fixture();
    let index = fs::read(&store.index_path).unwrap();
    let _lock = lock_against_rename_or_delete(&store.index_path);

    assert!(store.remove("test").is_err());

    assert_eq!(fs::read(&source).unwrap(), b"plain model");
    assert_eq!(fs::read(&store.index_path).unwrap(), index);
    assert_eq!(store.get("test").unwrap().path(), source);
    let reopened = ModelStore::load_at(directory.path().to_path_buf());
    assert_eq!(reopened.get("test").unwrap().path(), source);
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 2);
}

#[test]
fn deletion_commits_before_reporting_blocked_cleanup() {
    let (directory, mut store, source) = fixture();
    let _lock = lock_against_rename_or_delete(&source);
    let warning = store.remove("test").unwrap().unwrap();
    assert!(warning.contains(&source.to_string_lossy().into_owned()));
    assert!(source.is_file());
    assert!(ModelStore::load_at(directory.path().to_path_buf())
        .entries()
        .is_empty());
}

#[test]
fn bundled_install_keeps_existing_registration() {
    let (directory, mut store, source) = fixture();
    let model = &super::super::presets::BUNDLED[0];
    store.entries[0].id = model.id.to_string();

    for other in &super::super::presets::BUNDLED[1..] {
        let mut entry = store.entries[0].clone();
        entry.id = other.id.to_string();
        store.entries.push(entry);
    }
    store.save().unwrap();
    let mut reopened = ModelStore::load_at(directory.path().to_path_buf());
    assert!(reopened.install_bundled().unwrap().is_empty());
    assert_eq!(reopened.get(model.id).unwrap().path(), source);
}

#[test]
fn saving_model_settings_persists_and_applies_to_config() {
    let (directory, mut store, _) = fixture();
    let params = ModelParams {
        confidence: 0.62,
        capture_scale: 2.0,
        aim_part: 4,
        aim_part2: Some(2),
        sniper_part: 3,
        trigger_part: 1,
        aim_deadzone: 4,
        aim_max_step: 60,
    };
    let probe = ModelProbe {
        kind: ModelKind::Yolo11,
        image_size: 640,
        num_classes: 7,
        output_shape: "[1, 11, 8400]".into(),
        file_bytes: 11,
    };
    store
        .save_model_settings(
            "test",
            "测试备注",
            ModelKind::Yolo11,
            OutputFormat::Raw,
            640,
            params.clone(),
            Some(&probe),
        )
        .unwrap();

    let reopened = ModelStore::load_at(directory.path().to_path_buf());
    let entry = reopened.get("test").unwrap();
    assert_eq!(entry.description, "测试备注");
    assert_eq!(entry.display_title(), "测试备注");
    assert_eq!(entry.model_type, ModelKind::Yolo11);
    assert_eq!(entry.output_format, OutputFormat::Raw);
    assert_eq!(entry.image_size, 640);
    assert_eq!(entry.num_classes, 7);
    assert_eq!(entry.output_shape, "[1, 11, 8400]");
    assert_eq!(entry.params.as_ref(), Some(&params));

    let mut cfg = crate::config::Config {
        switch_mode: 2,
        ..crate::config::Config::default()
    };
    entry.apply_to_config(&mut cfg);
    assert_eq!(cfg.switch_mode, 0);
    assert_eq!(cfg.image_size, 0);
    assert!((cfg.confidence - 0.62).abs() < 1e-6);
    assert!((cfg.capture_scale - 2.0).abs() < 1e-6);
    // 瞄准部位1/2 已合并：旧存档里的 aimPart2 不再覆盖主部位。
    assert_eq!((cfg.aim_part, cfg.aim_part2, cfg.sniper_part, cfg.trigger_part), (4, 4, 3, 1));
    assert_eq!((cfg.aim_deadzone, cfg.aim_max_step), (4, 60));
}
