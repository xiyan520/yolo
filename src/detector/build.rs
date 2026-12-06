use super::*;

use crate::models::ModelEntry;

enum ModelSource<'a> {
    Path(&'a Path),
    Bytes(&'a [u8]),
}

impl Detector {
    /// A fixed graph dictates the size. For dynamic graphs the requested size
    /// takes precedence over the model library's size hint.
    pub fn new(
        model_path: &Path,
        entry: &ModelEntry,
        requested_size: i32,
        conf: f32,
        device: i32,
        gpu_index: i32,
    ) -> Result<Self> {
        if !model_path.exists() {
            anyhow::bail!("model not found: {}", model_path.display());
        }
        Self::build(
            ModelSource::Path(model_path),
            &model_path.display().to_string(),
            entry,
            requested_size,
            conf,
            device,
            gpu_index,
        )
    }

    /// Decrypted `.mbonx` path: ONNX Runtime consumes the bytes directly, so no
    /// plaintext model is written to disk.
    pub fn new_from_bytes(
        bytes: &[u8],
        label: &str,
        entry: &ModelEntry,
        requested_size: i32,
        conf: f32,
        device: i32,
        gpu_index: i32,
    ) -> Result<Self> {
        Self::build(
            ModelSource::Bytes(bytes),
            label,
            entry,
            requested_size,
            conf,
            device,
            gpu_index,
        )
    }

    fn build(
        source: ModelSource<'_>,
        label: &str,
        entry: &ModelEntry,
        requested_size: i32,
        conf: f32,
        device: i32,
        gpu_index: i32,
    ) -> Result<Self> {
        // Provider preference: TensorRT → DirectML → CPU. Each step is tried for
        // real; a failure logs why and drops to the next one, so a bad setting can
        // never leave the engine without a session.
        let mut provider = match device {
            DEVICE_TENSORRT if crate::backend::trt_available() => Provider::Trt,
            DEVICE_DML | DEVICE_TENSORRT => Provider::Dml,
            _ => Provider::Cpu,
        };
        if device == DEVICE_TENSORRT && provider != Provider::Trt {
            crate::logwarn!("[detector] TensorRT 未检测到 nvinfer 运行时，改用 DirectML");
        }

        // The target's `YoloDetector.BuildSession` retries DirectML on adapter 0 before it
        // gives up on the GPU: a stale adapter index (Basic Render Driver, or a
        // second card that cannot create a DML device) must not turn into a
        // 50 ms CPU fallback when GPU 0 works.
        let mut gpu_index = gpu_index;
        let mut built = None;
        while built.is_none() {
            match Self::create_session(&source, provider, gpu_index) {
                Ok(session) => built = Some(session),
                Err(err) => {
                    let next = match provider {
                        Provider::Trt => {
                            crate::logwarn!(
                                "[detector] TensorRT 初始化失败（{err}），改用 DirectML"
                            );
                            Provider::Dml
                        }
                        Provider::Dml if gpu_index != 0 => {
                            crate::logwarn!(
                                "[detector] GPU 索引 {gpu_index} 无法建立 DirectML（{err}），改用 GPU 0"
                            );
                            gpu_index = 0;
                            Provider::Dml
                        }
                        Provider::Dml => {
                            crate::logwarn!("[detector] DirectML 不可用（{err}），改用 CPU");
                            Provider::Cpu
                        }
                        Provider::Cpu => return Err(err),
                    };
                    provider = next;
                }
            }
        }
        let session = built.expect("session");
        let device_label = match provider {
            Provider::Trt => "TensorRT",
            Provider::Dml => "DirectML",
            Provider::Cpu => "CPU",
        };

        let input_name = session
            .inputs
            .first()
            .map(|i| i.name.clone())
            .context("model exposes no inputs")?;

        let signature = inspect_model(&session, entry.model_type, entry.output_format)?;
        let [_, _, height, width] = signature.input;
        let img_size = resolve_input_size(height, width, requested_size, entry.image_size)?;
        let output_name = session.outputs[0].name.clone();
        let layout = signature.layout;
        crate::logln!(
            "[detector] {} loaded ({device_label}), input {img_size}x{img_size}, output {:?} · {} · {} 类",
            label,
            signature.output,
            layout.format.label(),
            layout.classes,
        );

        let input = Tensor::from_array((
            [1usize, 3, img_size, img_size],
            vec![0.0; img_size * img_size * 3],
        ))
        .context("allocate model input tensor")?;
        // The target runs two warmup inferences before starting its worker
        // (`InferenceLoop.WarmupIterations`). DirectML compiles kernels on the
        // first run; without this the first live frame pays that cost.
        for _ in 0..2 {
            let _ = session.run(vec![(input_name.as_str(), input.view())]);
        }
        Ok(Self {
            session,
            input_name,
            output_name,
            img_size,
            conf,
            iou: 0.45,
            layout,
            input,
            device_label,
            timing: Timing::default(),
        })
    }

    fn create_session(
        source: &ModelSource<'_>,
        provider: Provider,
        gpu_index: i32,
    ) -> Result<Session> {
        let builder = Session::builder()
            .context("onnxruntime session builder")?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .with_parallel_execution(false)?
            // DirectML requires sequential execution with memory patterns disabled.
            .with_memory_pattern(false)?;
        // `IVE_ORT_PROFILE=<prefix>`: ORT per-node profile for diagnosing
        // provider placement and slow nodes. Off by default, no runtime cost.
        let builder = match std::env::var_os("IVE_ORT_PROFILE") {
            Some(path) => builder.with_profiling(path)?,
            None => builder,
        };
        // CPU fallback follows the target's defaults (ORT picks the thread
        // count, spinning on). Measured on 320 YOLO26m: 4 threads/no-spin
        // 55.1 ms → all logical cores + spin 49.9 ms. DirectML ignores the
        // thread count; spinning measured slightly slower there.
        let (threads, spin) = if provider == Provider::Cpu {
            (
                std::thread::available_parallelism().map_or(1, |count| count.get()),
                true,
            )
        } else {
            (1, false)
        };
        let builder = builder
            .with_intra_threads(threads)?
            .with_intra_op_spinning(spin)?;

        let builder = match provider {
            Provider::Trt => builder.with_execution_providers([
                TensorRTExecutionProvider::default().build(),
                DirectMLExecutionProvider::default()
                    .with_device_id(gpu_index)
                    .build(),
            ])?,
            Provider::Dml => {
                builder.with_execution_providers([DirectMLExecutionProvider::default()
                    .with_device_id(gpu_index)
                    .build()
                    .error_on_failure()])?
            }
            Provider::Cpu => {
                builder.with_execution_providers([CPUExecutionProvider::default().build()])?
            }
        };

        match source {
            ModelSource::Path(path) => builder
                .commit_from_file(*path)
                .with_context(|| format!("load onnx model {}", path.display())),
            ModelSource::Bytes(bytes) => builder
                .commit_from_memory(bytes)
                .context("load decrypted onnx model"),
        }
    }

    pub fn class_count(&self) -> usize {
        self.layout.classes
    }

    /// Timing of the most recent `infer` call.
    pub fn timing(&self) -> Timing {
        self.timing
    }

    /// The live ONNX session, used for metadata (class names) and diagnostics.
    pub fn session(&self) -> &Session {
        &self.session
    }
}

fn resolve_input_size(height: i64, width: i64, requested: i32, entry: i32) -> Result<usize> {
    if height > 0 && width > 0 && height != width {
        anyhow::bail!("模型输入为 {width}×{height}，当前要求正方形输入");
    }
    let fixed = height.max(width);
    if fixed > 0 {
        if requested > 0 && i64::from(requested) != fixed {
            anyhow::bail!(
                "模型要求 {fixed}×{fixed}，当前设置为 {requested}×{requested}，可改为自动"
            );
        }
        return Ok(fixed as usize);
    }
    Ok(if requested > 0 {
        requested as usize
    } else if entry > 0 {
        entry as usize
    } else {
        640
    })
}

#[cfg(test)]
mod tests {
    use super::resolve_input_size;

    #[test]
    fn fixed_input_checks_the_override_and_ignores_the_entry_hint() {
        assert_eq!(resolve_input_size(320, 320, 0, 640).unwrap(), 320);
        assert_eq!(resolve_input_size(320, 320, 320, 0).unwrap(), 320);
        assert_eq!(resolve_input_size(-1, 320, 0, 640).unwrap(), 320);
        assert!(resolve_input_size(320, 320, 640, 0).is_err());
        assert!(resolve_input_size(320, 640, 0, 0).is_err());
    }

    #[test]
    fn dynamic_input_uses_requested_size_then_entry_then_default() {
        assert_eq!(resolve_input_size(-1, -1, 960, 320).unwrap(), 960);
        assert_eq!(resolve_input_size(-1, -1, 0, 320).unwrap(), 320);
        assert_eq!(resolve_input_size(-1, -1, 0, 0).unwrap(), 640);
    }
}
