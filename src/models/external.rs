use super::*;

impl ModelStore {
    pub fn find_external(id: &str) -> Option<PathBuf> {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        let lower = id.to_lowercase();
        let direct = [
            exe_dir.join("Resources").join(format!("{id}.onnx")),
            exe_dir.join("Resources").join(format!("{id}.mbonx")),
            exe_dir.join(format!("{id}.onnx")),
            exe_dir.join(format!("{id}.mbonx")),
        ];
        for path in direct {
            if path.exists() {
                return Some(path);
            }
        }

        let mods = crate::paths::plugin_dir();
        let candidates = [
            mods.join(format!("{id}.onnx")),
            mods.join(format!("{id}.mbonx")),
            mods.join(id).join(format!("{id}.onnx")),
            mods.join(id).join(format!("{id}.mbonx")),
            mods.join(id).join("model.onnx"),
            mods.join(id).join("model.mbonx"),
        ];
        for path in candidates {
            if path.exists() {
                return Some(path);
            }
        }

        let dir = mods.join(id);
        if dir.is_dir() {
            if let Ok(read) = fs::read_dir(&dir) {
                let mut found: Vec<PathBuf> = read
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| is_model_file(path))
                    .collect();
                found.sort();
                if let Some(path) = found.into_iter().next() {
                    return Some(path);
                }
            }
        }

        // Last resort: any .onnx under Mods whose file name mentions the id.
        let mut stack = vec![mods];
        let mut scanned = 0usize;
        while let Some(dir) = stack.pop() {
            scanned += 1;
            if scanned > 4096 {
                break;
            }
            let Ok(read) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if !is_model_file(&path) {
                    continue;
                }
                let stem = path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if stem.contains(&lower) {
                    return Some(path);
                }
            }
        }
        None
    }

}
