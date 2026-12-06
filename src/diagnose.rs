//! Reports the same ONNX input and output signature used by the detector.
use ort::session::Session;
use ort::value::ValueType;

use crate::detector::inspect_model;
use crate::models::{ModelKind, OutputFormat};

#[derive(Clone, Debug)]
pub struct ModelDiagnostic {
    pub input_height: i32,
    pub num_classes: i32,
    pub family: ModelKind,
    pub format: String,
    pub error: Option<String>,
}

impl ModelDiagnostic {
    pub fn summary(&self) -> String {
        self.error.as_ref().map_or_else(
            || format!("{} · {} 类", self.format, self.num_classes),
            |err| format!("诊断失败: {err}"),
        )
    }
}

pub fn diagnose(session: &Session, declared: ModelKind, format: OutputFormat) -> ModelDiagnostic {
    match inspect_model(session, declared, format) {
        Ok(signature) => ModelDiagnostic {
            input_height: signature.input[2].max(signature.input[3]).max(0) as i32,
            num_classes: signature.layout.classes as i32,
            family: signature.family,
            format: format!(
                "{} · {} · 输入 {:?} → 输出 {:?}",
                signature.family.label(),
                signature.layout.format.label(),
                signature.input,
                signature.output
            ),
            error: None,
        },
        Err(error) => {
            let input_height = session
                .inputs
                .first()
                .and_then(|input| match &input.input_type {
                    ValueType::Tensor { dimensions, .. } => dimensions.get(2).copied(),
                    _ => None,
                })
                .unwrap_or(0)
                .max(0) as i32;
            ModelDiagnostic {
                input_height,
                num_classes: 0,
                family: declared,
                format: String::new(),
                error: Some(format!("{error:#}")),
            }
        }
    }
}
