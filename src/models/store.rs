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
        crate::paths::models_dir()
    }

    pub fn load() -> Self {
        Self::load_at(Self::models_dir())
    }

    pub(crate) fn load_at(dir: PathBuf) -> Self {
        let index_path = dir.join(format!("{}.idx", crate::paths::tag()));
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
        if let Ok(text) = fs::read_to_string(&store.index_path) {
            match serde_json::from_str::<Vec<ModelEntry>>(&text) {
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
                    store.last_error = Some(format!("模型索引解析失败: {err}"));
                }
            }
        }
        store
    }

    /// 外部模型目录：与插件同一个目录（默认 `<root>\m` 下的 `p`），文件名即模型 id。
    pub fn mods_dir() -> PathBuf {
        crate::paths::plugin_dir()
    }

    /// 把 `Mods/` 下的 `.onnx` / `.mbonx` 按文件名注册进模型库。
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
            .filter(|path| is_model_file(path))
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
            self.last_error = Some("写入模型索引失败（Mods 注册结果未保存）".to_string());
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
        let index_name = self
            .index_path
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        read.flatten()
            .map(|e| e.path())
            .filter(|path| {
                let name = path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if name == index_name || known.contains(&name) {
                    return false;
                }
                is_model_file(path)
            })
            .collect()
    }
}
