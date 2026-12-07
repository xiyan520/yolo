use super::*;

use super::dialogs::{dialog_parent, register_model};
use crate::models::probe_model;

impl IveApp {
    pub(super) fn add_model(&mut self, cx: &mut Context<Self>) {
        if !self.begin_job() {
            return self.note("上一个对话框还没结束", true, cx);
        }
        let shared = self.shared.clone();
        let jobs = self.jobs.clone();
        let running = self.job_running.clone();
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new()
                .add_filter("ONNX / 加密模型", &["onnx", "mbonx"])
                .set_title("选择模型文件");
            if let Some(parent) = dialog_parent() {
                dialog = dialog.set_parent(&parent);
            }
            let picked = dialog.pick_file();
            let result = match picked {
                Some(path) => register_model(&shared, &path),
                None => JobResult::Cancelled,
            };
            if let Ok(mut queue) = jobs.lock() {
                queue.push(result);
            }
            running.store(false, std::sync::atomic::Ordering::SeqCst);
        });
        cx.notify();
    }

    pub(super) fn begin_job(&self) -> bool {
        !self
            .job_running
            .swap(true, std::sync::atomic::Ordering::SeqCst)
    }

    /// 把后台任务的结果取回 UI 线程。由 200 ms 轮询调用。
    pub(super) fn drain_jobs(&mut self, cx: &mut Context<Self>) -> bool {
        let results: Vec<JobResult> = match self.jobs.lock() {
            Ok(mut queue) => queue.drain(..).collect(),
            Err(_) => return false,
        };
        if results.is_empty() {
            return false;
        }
        for result in results {
            match result {
                JobResult::ModelSaved { entry } => {
                    let is_current = self.shared.config().current_model == entry.id;
                    let name = entry.name.clone();
                    self.discard_armed = false;
                    self.model_editor = None;
                    if is_current {
                        self.edit_settings(|cfg| entry.apply_to_config(cfg), true, cx);
                    }
                    crate::logln!("[ui] 已保存模型参数 · {name} ({})", entry.id);
                    self.motion.borrow_mut().success();
                    self.note(format!("已保存「{name}」模型参数"), false, cx);
                }
                JobResult::ModelSaveFailed(err) => {
                    if let Some(editor) = self.model_editor.as_mut() {
                        editor.saving = false;
                        editor.error = Some(err.clone());
                    }
                    self.note(format!("保存模型参数失败：{err}"), true, cx);
                }
                JobResult::Added { id, stem, detail } => {
                    self.selected = Some(id.clone());
                    let entry = with_store(&self.shared, |store| store.get(&id).cloned()).flatten();
                    crate::logln!("[ui] 添加模型 {stem} (id={id}, {detail})");
                    self.note(format!("已添加 {stem}（{detail}）"), false, cx);
                    self.edit_settings(
                        |cfg| {
                            cfg.current_model = id;
                            if let Some(entry) = &entry {
                                entry.apply_to_config(cfg);
                            }
                        },
                        true,
                        cx,
                    );
                }
                JobResult::Imported { dir, added, failed } => {
                    for name in &added {
                        crate::logln!("[ui] 批量导入 {name}");
                    }
                    for name in &failed {
                        crate::logwarn!("[ui] 导入失败 {name}");
                    }
                    let text = if failed.is_empty() {
                        format!("从 {} 导入 {} 个模型", dir.display(), added.len())
                    } else {
                        format!(
                            "导入 {} 个，失败 {} 个：{}",
                            added.len(),
                            failed.len(),
                            failed.join("; ")
                        )
                    };
                    self.note(text, !failed.is_empty(), cx);
                }
                JobResult::LogExported { bytes, target } => {
                    self.motion.borrow_mut().success();
                    self.note(
                        format!("已导出 {bytes} 字节 → {}", target.display()),
                        false,
                        cx,
                    );
                }
                JobResult::LogExportFailed(err) => self.note(err, true, cx),
                JobResult::Failed(err) => self.note(err, true, cx),
                JobResult::ProbeUpdated => {}
                JobResult::Cancelled => {}
            }
        }
        true
    }

    /// Log export uses a native save dialog, so it runs off the UI thread like
    /// model import; the footer note is the result.
    pub(super) fn export_logs(&mut self, cx: &mut Context<Self>) {
        if !self.begin_job() {
            return self.note("上一个任务还没结束", true, cx);
        }
        let jobs = self.jobs.clone();
        let running = self.job_running.clone();
        let stamp = crate::log::format_unix(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0),
        )
        .replace([':', ' '], "-");
        let stem = crate::log::path()
            .and_then(|path| path.file_stem().map(|stem| stem.to_string_lossy().to_string()))
            .unwrap_or_else(|| "ive-rs".to_string());
        std::thread::spawn(move || {
            let default_name = format!("{stem}-{stamp}.log");
            let mut dialog = rfd::FileDialog::new()
                .set_title("导出日志")
                .set_file_name(&default_name)
                .add_filter("日志", &["log", "txt"]);
            if let Some(parent) = dialog_parent() {
                dialog = dialog.set_parent(&parent);
            }
            let result = match dialog.save_file() {
                Some(target) => match crate::log::export(&target) {
                    Ok(bytes) => JobResult::LogExported { bytes, target },
                    Err(err) => JobResult::LogExportFailed(format!("导出失败：{err:#}")),
                },
                None => JobResult::Cancelled,
            };
            if let Ok(mut queue) = jobs.lock() {
                queue.push(result);
            }
            running.store(false, std::sync::atomic::Ordering::SeqCst);
        });
        cx.notify();
    }

    /// Batch-imports every model in a folder the operator picks.
    pub(super) fn import_folder(&mut self, cx: &mut Context<Self>) {
        if !self.begin_job() {
            return self.note("上一个对话框还没结束", true, cx);
        }
        let shared = self.shared.clone();
        let jobs = self.jobs.clone();
        let running = self.job_running.clone();
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new().set_title("选择模型文件夹");
            if let Some(parent) = dialog_parent() {
                dialog = dialog.set_parent(&parent);
            }
            let picked = dialog.pick_folder();
            let result = match picked {
                Some(dir) => match with_store(&shared, |store| store.import_folder(&dir)) {
                    Some((added, failed)) => JobResult::Imported { dir, added, failed },
                    None => JobResult::Failed("模型库状态异常".to_string()),
                },
                None => JobResult::Cancelled,
            };
            if let Ok(mut queue) = jobs.lock() {
                queue.push(result);
            }
            running.store(false, std::sync::atomic::Ordering::SeqCst);
        });
        cx.notify();
    }

    pub(super) fn import_orphans(&mut self, cx: &mut Context<Self>) {
        let orphans = with_store(&self.shared, |store| store.orphans()).unwrap_or_default();
        if orphans.is_empty() {
            return self.note("模型目录中没有待导入的文件", false, cx);
        }

        let mut imported = 0usize;
        let mut failed = Vec::new();
        for path in orphans {
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "model".to_string());
            let probe = probe_model(&path);
            let outcome = with_store(&self.shared, |store| {
                store.add(&path, &stem, "扫描导入", probe)
            });
            match outcome {
                Some(Ok(_)) => imported += 1,
                Some(Err(err)) => failed.push(format!("{stem}: {err}")),
                None => failed.push(format!("{stem}: 模型库状态异常")),
            }
        }

        if failed.is_empty() {
            self.note(format!("已导入 {imported} 个模型"), false, cx);
        } else {
            self.note(
                format!(
                    "导入 {imported} 个，失败 {} 个：{}",
                    failed.len(),
                    failed.join("; ")
                ),
                true,
                cx,
            );
        }
    }

    /// Registers any preset model found in `Resources\\`, the exe directory or
    /// `Mods\\`.
    pub(super) fn import_presets(&mut self, cx: &mut Context<Self>) {
        let added = with_store(&self.shared, |store| store.import_presets()).unwrap_or_default();
        if added.is_empty() {
            let missing: Vec<&str> = PRESETS
                .iter()
                .filter(|preset| ModelStore::find_external(preset.id).is_none())
                .map(|preset| preset.id)
                .collect();
            self.note(
                format!("没有新的预设模型可导入；未找到文件：{}", missing.join(", ")),
                true,
                cx,
            );
        } else {
            self.note(format!("已导入预设：{}", added.join(", ")), false, cx);
        }
    }
}
