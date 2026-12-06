use super::*;

use crate::models::{ModelKind, ModelParams, ModelProbe, OutputFormat};

#[derive(Clone, Debug)]
pub(super) struct ModelEditor {
    pub id: String,
    pub name: String,
    pub file_name: String,
    pub has_saved_params: bool,
    pub probed_shape: String,
    pub probed_classes: i32,
    pub model_type: ModelKind,
    pub output_format: OutputFormat,
    pub image_size: i32,
    pub params: ModelParams,
    pub saving: bool,
    pub dirty: bool,
    pub error: Option<String>,
}

pub(super) const MODAL_KINDS: [ModelKind; 5] = [
    ModelKind::Auto,
    ModelKind::YoloV5,
    ModelKind::YoloV8,
    ModelKind::Yolo11,
    ModelKind::Yolo26,
];

impl IveApp {
    pub(super) fn open_model_editor(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.armed() {
            return;
        }
        self.open_dropdown = None;
        let Some(entry) = with_store(&self.shared, |store| store.get(&id).cloned()).flatten() else {
            return self.note("未找到该模型条目", true, cx);
        };
        let has_saved_params = entry.params.is_some();
        let file_name = entry.file_name();
        let mut params = entry
            .params
            .clone()
            .unwrap_or_else(|| ModelParams::from_config(&self.cfg));
        // 热键1/2 共用瞄准部位：旧存档的第二个部位不再显示，保存时一并归并。
        params.aim_part2 = Some(params.aim_part);
        self.pending = None;
        self.discard_armed = false;
        self.focus_modal = true;
        self.model_editor = Some(ModelEditor {
            id: entry.id,
            name: entry.name,
            file_name,
            has_saved_params,
            probed_shape: entry.output_shape,
            probed_classes: entry.num_classes,
            model_type: entry.model_type,
            output_format: entry.output_format,
            image_size: entry.image_size,
            params,
            saving: false,
            dirty: false,
            error: None,
        });
        cx.notify();
    }

    pub(super) fn close_model_editor(&mut self, cx: &mut Context<Self>) {
        if self.model_editor.as_ref().is_some_and(|ed| ed.saving) {
            return;
        }
        if self
            .model_editor
            .as_ref()
            .is_some_and(|ed| ed.dirty)
            && !self.discard_armed
        {
            self.discard_armed = true;
            self.note("有未保存的修改：再点一次「取消」放弃", true, cx);
            cx.notify();
            return;
        }
        self.discard_armed = false;
        self.open_dropdown = None;
        self.model_editor = None;
        cx.notify();
    }

    pub(super) fn save_model_editor(&mut self, cx: &mut Context<Self>) {
        if self.model_editor.as_ref().is_none_or(|ed| ed.saving) || !self.begin_job() {
            return;
        }
        self.discard_armed = false;
        self.open_dropdown = None;
        let Some(editor) = self.model_editor.as_mut() else {
            return;
        };
        editor.saving = true;
        editor.error = None;
        let draft = editor.clone();
        let shared = self.shared.clone();
        let jobs = self.jobs.clone();
        let running = self.job_running.clone();
        cx.notify();

        std::thread::spawn(move || {
            let outcome = (|| -> anyhow::Result<ModelEntry> {
                let model = with_store(&shared, |store| store.resolve(&draft.id))
                    .ok_or_else(|| anyhow::anyhow!("模型库状态异常"))??;
                let session = ort::session::Session::builder()?.commit_from_file(&model.path)?;
                let sig = crate::detector::inspect_model(
                    &session,
                    draft.model_type,
                    draft.output_format,
                )?;
                let fixed = sig.input[2].max(sig.input[3]);
                if fixed > 0 && draft.image_size > 0 && i64::from(draft.image_size) != fixed {
                    anyhow::bail!(
                        "该模型固定输入为 {fixed}×{fixed}，不能设为 {}（可设为自动）",
                        draft.image_size
                    );
                }
                let probe = ModelProbe {
                    kind: sig.family,
                    image_size: fixed.max(0) as i32,
                    num_classes: sig.layout.classes as i32,
                    output_shape: format!("{:?}", sig.output),
                    file_bytes: std::fs::metadata(&model.path).map(|m| m.len()).unwrap_or(0),
                };
                drop(session);

                with_store(&shared, |store| {
                    store.save_model_settings(
                        &draft.id,
                        draft.model_type,
                        draft.output_format,
                        draft.image_size,
                        draft.params.clone(),
                        Some(&probe),
                    )?;
                    store
                        .get(&draft.id)
                        .cloned()
                        .ok_or_else(|| anyhow::anyhow!("模型条目已丢失"))
                })
                .ok_or_else(|| anyhow::anyhow!("模型库状态异常"))?
            })();

            if let Ok(mut queue) = jobs.lock() {
                queue.push(match outcome {
                    Ok(entry) => JobResult::ModelSaved { entry },
                    Err(err) => JobResult::ModelSaveFailed(format!("{err:#}")),
                });
            }
            running.store(false, std::sync::atomic::Ordering::SeqCst);
        });
    }

    pub(super) fn modal_select(&mut self, field: &'static str, value: i32, cx: &mut Context<Self>) {
        self.open_dropdown = None;
        let Some(ed) = self.model_editor.as_mut() else {
            return;
        };
        if ed.saving {
            return;
        }
        match field {
            "modal_kind" => {
                if let Some(kind) = MODAL_KINDS.get(value.max(0) as usize) {
                    ed.model_type = *kind;
                }
            }
            "modal_format" => {
                if let Some(fmt) = OutputFormat::OPTIONS.get(value.max(0) as usize) {
                    ed.output_format = *fmt;
                }
            }
            "modal_capture_scale" => {
                if let Some((_, scale, _)) =
                    super::dropdown::SCALE_STEPS.iter().find(|(id, _, _)| *id == value)
                {
                    ed.params.capture_scale = *scale;
                }
            }
            "aim_part" => ed.params.aim_part = value.clamp(-5, 5),
            "sniper_part" => ed.params.sniper_part = value.clamp(-5, 5),
            "trigger_part" => ed.params.trigger_part = value.clamp(-5, 5),
            _ => {}
        }
        ed.dirty = true;
        cx.notify();
    }
}
