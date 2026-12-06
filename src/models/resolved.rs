use super::*;

/// A model resolved to a readable ONNX path.
pub struct ResolvedModel {
    pub entry: ModelEntry,
    pub path: PathBuf,
}

/// Model metadata extracted from file size and ONNX graph inspection.
#[derive(Clone, Debug, Default)]
pub struct ModelProbe {
    pub kind: ModelKind,
    pub image_size: i32,
    pub num_classes: i32,
    pub output_shape: String,
    pub file_bytes: u64,
}

/// Inspect a stored or newly imported ONNX model through the same signature as inference.
pub(crate) fn probe_model(path: &Path) -> ModelProbe {
    let file_bytes = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let decrypted = match super::encrypted::load(path) {
        Ok(decrypted) => decrypted,
        Err(err) => {
            crate::logwarn!("[models] 无法打开 {}: {err:#}", path.display());
            return ModelProbe {
                file_bytes,
                ..ModelProbe::default()
            };
        }
    };
    let session = match &decrypted {
        Some(bytes) => ort::session::Session::builder()
            .and_then(|builder| builder.commit_from_memory(bytes)),
        None => ort::session::Session::builder()
            .and_then(|builder| builder.commit_from_file(path)),
    };
    let Ok(session) = session else {
        return ModelProbe {
            file_bytes,
            ..ModelProbe::default()
        };
    };
    let diagnostic = crate::diagnose::diagnose(&session, ModelKind::Auto, OutputFormat::Auto);
    let output_shape = crate::detector::inspect_model(&session, ModelKind::Auto, OutputFormat::Auto)
        .map(|sig| format!("{:?}", sig.output))
        .unwrap_or_default();
    ModelProbe {
        kind: diagnostic.family,
        image_size: diagnostic.input_height,
        num_classes: diagnostic.num_classes,
        output_shape,
        file_bytes,
    }
}

pub(super) fn short_id() -> String {
    let mut rng = rand::thread_rng();
    let value: u32 = rand::Rng::gen(&mut rng);
    format!("{:08x}", value)
}

pub(super) fn timestamp() -> String {
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    crate::log::format_unix(unix)
}
