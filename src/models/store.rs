use super::*;
use super::presets::BUNDLED;

pub struct ModelStore {
    pub(super) dir: PathBuf,
    pub(super) index_path: PathBuf,
    pub(super) entries: Vec<ModelEntry>,
    /// Set when the last save failed, surfaced in the UI.
    pub last_error: Option<String>,
}

impl ModelStore {
    pub fn models_dir() -> PathBuf {
        let base = std::env::var("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."));
        base.join("DesktopHelper").join("Models")
    }

    pub fn load() -> Self {
        Self::load_at(Self::models_dir())
    }

    pub(crate) fn load_at(dir: PathBuf) -> Self {
        let index_path = dir.join("models.json");
        let mut store = Self {
            dir,
            index_path,
            entries: Vec::new(),
            last_error: None,
        };
        if let Err(err) = fs::create_dir_all(&store.dir) {
            store.last_error = Some(format!("创建模型目录失败: {err}"));
            return store;
        }
        match fs::read_to_string(&store.index_path) {
            Ok(text) => match serde_json::from_str::<Vec<ModelEntry>>(&text) {
                Ok(mut entries) => {
                    entries.retain(|entry| entry.is_builtin || Path::new(&entry.file_path).exists());
                    for entry in &mut entries {
                        if entry.file_bytes == 0 {
                            entry.file_bytes = fs::metadata(&entry.file_path)
                                .map(|m| m.len())
                                .unwrap_or(0);
                        }
                        if entry.output_shape.is_empty() {
                            if let Some(b) = BUNDLED.iter().find(|b| b.id == entry.id) {
                                entry.num_classes = b.num_classes;
                                entry.output_shape = b.output_shape.to_string();
                            }
                        }
                    }
                    store.entries = entries;
                }
                Err(err) => {
                    store.last_error = Some(format!("models.json 解析失败: {err}"));
                }
            },
            Err(_) => {}
        }
        store
    }

    /// 外部模型目录：程序目录下的 `Mods`（文件名即模型 id，丢进去就能用）。
    pub fn mods_dir() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join("Mods")))
            .unwrap_or_else(|| PathBuf::from("Mods"))
    }

    /// 把 `Mods/` 下的 `.onnx` 按文件名注册进模型库。
    /// 已存在同 id、或已指向同一路径的条目跳过；返回本次新注册的 id。
    pub fn register_mods(&mut self) -> Vec<String> {
        let mods = Self::mods_dir();
        let Ok(read) = fs::read_dir(&mods) else {
            return Vec::new();
        };
        let mut added = Vec::new();
        let mut files: Vec<PathBuf> = read
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .filter(|path| {
                path.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("onnx"))
            })
            .collect();
        files.sort();
        for path in files {
            let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().to_string()) else {
                continue;
            };
            let id = stem.trim().to_string();
            if id.is_empty() {
                continue;
            }
            let full = path.to_string_lossy().to_string();
            if self.entries.iter().any(|entry| entry.id == id || entry.file_path == full) {
                continue;
            }
            let probe = probe_model(&path);
            let kind = if probe.kind == ModelKind::Auto {
                ModelKind::infer_from_name(&stem)
            } else {
                probe.kind
            };
            self.entries.push(ModelEntry {
                id: id.clone(),
                name: stem.clone(),
                file_path: full,
                icon_path: String::new(),
                builtin_icon: String::new(),
                description: "Mods 目录自动注册".to_string(),
                is_builtin: false,
                allowed_roles: Vec::new(),
                model_type: kind,
                output_format: OutputFormat::Auto,
                image_size: probe.image_size,
                num_classes: probe.num_classes,
                output_shape: probe.output_shape,
                file_bytes: probe.file_bytes,
                params: None,
                created: String::new(),
                modified: String::new(),
            });
            added.push(id);
        }
        if !added.is_empty() && self.save().is_err() {
            self.last_error = Some("写入 models.json 失败（Mods 注册结果未保存）".to_string());
        }
        added
    }

    pub fn entries(&self) -> &[ModelEntry] {
        &self.entries
    }

    pub fn get(&self, id: &str) -> Option<&ModelEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Files present in the model folder that the index does not know about
    /// (typically copied in by hand).
    pub fn orphans(&self) -> Vec<PathBuf> {
        let known: Vec<String> = self
            .entries
            .iter()
            .map(|e| e.file_name().to_lowercase())
            .collect();
        let Ok(read) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        read.flatten()
            .map(|e| e.path())
            .filter(|path| {
                let name = path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if name == "models.json" || known.contains(&name) {
                    return false;
                }
                path.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("onnx"))
            })
            .collect()
    }
}
