use super::*;

use super::presets::BUNDLED;
use super::resolved::{probe_model, short_id, timestamp, ModelProbe};

impl ModelStore {
    /// Writes every embedded model into the library on first run and registers it
    /// under its stable id. Returns the ids it had to install.
    pub fn install_bundled(&mut self) -> Result<Vec<String>> {
        let mut installed = Vec::new();
        for model in BUNDLED {
            let dest = self.dir.join(model.file_name);
            let registered = self.entries.iter().find(|entry| entry.id == model.id);

            if registered.is_some_and(|entry| entry.path().is_file()) {
                continue;
            }
            let registered = registered.is_some();

            if !dest.exists() {
                // Ship the built-in models as the same machine-bound container
                // as external `.mbonx`, so the library never holds raw ONNX.
                let container = super::encrypted::encrypt_bytes(model.bytes)
                    .with_context(|| format!("加密内置模型 {}", model.id))?;
                fs::write(&dest, &container)
                    .with_context(|| format!("写入内置模型 {}", dest.display()))?;
            }

            let file_bytes = fs::metadata(&dest)
                .map(|meta| meta.len())
                .unwrap_or(model.bytes.len() as u64);
            let probe = ModelProbe {
                kind: model.kind,
                image_size: model.image_size,
                num_classes: model.num_classes,
                output_shape: model.output_shape.to_string(),
                file_bytes,
            };

            if registered {
                if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == model.id) {
                    entry.file_path = dest.to_string_lossy().to_string();
                    entry.num_classes = probe.num_classes;
                    entry.output_shape = probe.output_shape;
                    entry.file_bytes = probe.file_bytes;
                }
                self.save()?;
            } else {
                self.add_preset(model.id, &dest, model.name, model.description, probe)?;
            }
            installed.push(model.id.to_string());
        }
        Ok(installed)
    }

    /// Imports every `.onnx` / `.mbonx` in `dir` (top level only).
    /// Returns the names that were added plus the failures.
    pub fn import_folder(&mut self, dir: &Path) -> (Vec<String>, Vec<String>) {
        let mut added = Vec::new();
        let mut failed = Vec::new();
        let Ok(read) = fs::read_dir(dir) else {
            return (added, vec![format!("无法读取目录 {}", dir.display())]);
        };

        let mut files: Vec<PathBuf> = read
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_file() && is_model_file(path)
            })
            .collect();
        files.sort();

        for path in files {
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "model".to_string());
            let probe = probe_model(&path);
            match self.add(&path, &stem, "批量导入", probe) {
                Ok(id) => added.push(format!("{stem} → {id}")),
                Err(err) => failed.push(format!("{stem}: {err}")),
            }
        }
        (added, failed)
    }

    /// Registers every preset whose external model file exists but which is not
    /// in the index yet. Returns the ids that were added.
    pub fn import_presets(&mut self) -> Vec<String> {
        let known: Vec<String> = self.entries.iter().map(|e| e.id.clone()).collect();
        let mut added = Vec::new();

        for preset in PRESETS {
            if known.iter().any(|id| id.as_str() == preset.id) {
                continue;
            }
            let Some(path) = Self::find_external(preset.id) else {
                continue;
            };
            let mut probe = probe_model(&path);
            if probe.kind == ModelKind::Auto {
                probe.kind = preset.kind;
            }
            if probe.image_size <= 0 {
                probe.image_size = preset.image_size;
            }

            let name = preset.name;
            if self
                .entries
                .iter()
                .any(|entry| entry.name.eq_ignore_ascii_case(name))
            {
                continue;
            }
            if self
                .add_preset(preset.id, &path, name, "内置预设（外部文件）", probe)
                .is_ok()
            {
                added.push(preset.id.to_string());
            }
        }
        added
    }

    /// Copies `source` into the library and appends it to the index under a
    /// generated `custom_xxxxxxxx` id.
    pub fn add(
        &mut self,
        source: &Path,
        name: &str,
        description: &str,
        probe: ModelProbe,
    ) -> Result<String> {
        let id = format!("custom_{}", short_id());
        self.insert(&id, source, name, description, probe, true)
    }

    /// Registers a bundled preset under its stable id (`sjz1`, `wa`, ...).
    pub fn add_preset(
        &mut self,
        preset_id: &str,
        source: &Path,
        name: &str,
        description: &str,
        probe: ModelProbe,
    ) -> Result<String> {
        self.insert(preset_id, source, name, description, probe, false)
    }

    fn insert(
        &mut self,
        id: &str,
        source: &Path,
        name: &str,
        description: &str,
        probe: ModelProbe,
        auto_rename: bool,
    ) -> Result<String> {
        if !source.exists() {
            bail!("模型文件不存在: {}", source.display());
        }
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();
        if ext != "onnx" && ext != "mbonx" {
            bail!("模型文件必须是 .onnx 或 .mbonx 格式");
        }

        let name = name.trim();
        if name.is_empty() {
            bail!("模型名称不能为空");
        }
        let mut final_name = name.to_string();
        if auto_rename {
            let mut suffix = 2;
            while self
                .entries
                .iter()
                .any(|e| e.name.eq_ignore_ascii_case(&final_name))
            {
                final_name = format!("{name}_{suffix}");
                suffix += 1;
                if suffix > 999 {
                    bail!("同名模型过多: {name}");
                }
            }
        } else if self
            .entries
            .iter()
            .any(|e| e.name.eq_ignore_ascii_case(&final_name))
        {
            bail!("已存在名为 \"{name}\" 的模型");
        }

        let file_name = format!("{id}.{ext}");
        let dest = self.dir.join(&file_name);
        if source != dest.as_path() {
            fs::copy(source, &dest).with_context(|| format!("复制模型到 {}", dest.display()))?;
        }
        let file_bytes = if probe.file_bytes > 0 {
            probe.file_bytes
        } else {
            fs::metadata(&dest).map(|m| m.len()).unwrap_or(0)
        };

        let now = timestamp();
        let entry = ModelEntry {
            id: id.to_string(),
            name: final_name,
            file_path: dest.to_string_lossy().to_string(),
            icon_path: String::new(),
            builtin_icon: String::new(),
            description: description.trim().to_string(),
            is_builtin: false,
            allowed_roles: vec!["通用".to_string()],
            model_type: probe.kind,
            output_format: OutputFormat::Auto,
            image_size: probe.image_size,
            num_classes: probe.num_classes,
            output_shape: probe.output_shape,
            file_bytes,
            params: None,
            created: now.clone(),
            modified: now,
        };
        self.entries.push(entry);
        self.save()?;
        Ok(id.to_string())
    }
}
