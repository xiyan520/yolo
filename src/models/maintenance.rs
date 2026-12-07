use super::*;

use super::resolved::{timestamp, ModelProbe, ResolvedModel};
use crate::file_io::{cleanup_file, publish_file};

impl ModelStore {
    /// 把库内文件就地封装成当前安装的容器：只有明文才处理，已封装或旧版
    /// 容器（`load` 报错）原样保留，交给 `reseal_library` 或迁移提示。
    pub(super) fn seal_in_place(&self, path: &Path) -> Result<()> {
        if !matches!(super::encrypted::load(path), Ok(None)) {
            return Ok(());
        }
        let plain = fs::read(path).with_context(|| format!("读取 {}", path.display()))?;
        let container = super::encrypted::encrypt_bytes(&plain)?;
        crate::file_io::publish_file(path, &container, true)
    }

    pub fn save_model_settings(
        &mut self,
        id: &str,
        description: &str,
        model_type: ModelKind,
        output_format: OutputFormat,
        image_size: i32,
        params: ModelParams,
        probe: Option<&ModelProbe>,
    ) -> Result<()> {
        let Some(pos) = self.entries.iter().position(|entry| entry.id == id) else {
            bail!("模型已变更，请重新打开编辑");
        };
        let previous = self.entries[pos].clone();
        let entry = &mut self.entries[pos];
        entry.description = description.trim().to_string();
        entry.model_type = model_type;
        entry.output_format = output_format;
        entry.image_size = image_size.max(0);
        entry.params = Some(params);
        if let Some(probe) = probe {
            if probe.num_classes > 0 {
                entry.num_classes = probe.num_classes;
            }
            if !probe.output_shape.is_empty() {
                entry.output_shape = probe.output_shape.clone();
            }
            if probe.file_bytes > 0 {
                entry.file_bytes = probe.file_bytes;
            }
        }
        entry.modified = timestamp();
        if let Err(err) = self.save() {
            self.entries[pos] = previous;
            return Err(err);
        }
        Ok(())
    }

    pub fn update_probe(&mut self, id: &str, probe: &ModelProbe) -> Result<()> {
        let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) else {
            return Ok(());
        };
        if entry.model_type == ModelKind::Auto && probe.kind != ModelKind::Auto {
            entry.model_type = probe.kind;
        }
        if entry.image_size <= 0 && probe.image_size > 0 {
            entry.image_size = probe.image_size;
        }
        if probe.num_classes > 0 {
            entry.num_classes = probe.num_classes;
        }
        if !probe.output_shape.is_empty() {
            entry.output_shape = probe.output_shape.clone();
        }
        if probe.file_bytes > 0 {
            entry.file_bytes = probe.file_bytes;
        }
        self.save()
    }

    pub fn remove(&mut self, id: &str) -> Result<Option<String>> {
        let Some(pos) = self.entries.iter().position(|e| e.id == id) else {
            bail!("模型不存在: {id}");
        };
        let entry = self.entries.remove(pos);
        if let Err(error) = self.save() {
            self.entries.insert(pos, entry);
            return Err(error);
        }
        Ok(self.cleanup_unreferenced(&entry.path()))
    }

    pub fn save(&mut self) -> Result<()> {
        let text = serde_json::to_string_pretty(&self.entries)?;
        match publish_file(&self.index_path, text.as_bytes(), true) {
            Ok(()) => {
                self.last_error = None;
                Ok(())
            }
            Err(err) => {
                self.last_error = Some(format!("写入模型索引失败: {err:#}"));
                Err(err.context("写入模型索引"))
            }
        }
    }

    /// Resolves an entry to its readable ONNX path.
    pub fn resolve(&self, id: &str) -> Result<ResolvedModel> {
        let Some(entry) = self.get(id) else {
            bail!("模型不存在: {id}");
        };
        Ok(ResolvedModel {
            entry: entry.clone(),
            path: entry.path(),
        })
    }

    fn cleanup_unreferenced(&self, path: &Path) -> Option<String> {
        if self
            .entries
            .iter()
            .any(|entry| Path::new(&entry.file_path) == path)
        {
            return None;
        }
        cleanup_file(path)
    }
}

#[cfg(test)]
mod tests;
