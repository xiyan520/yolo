//! Model library, ported from `PDAI_GUI.ModelManager` / `ModelInfo`.
//!
//! Storage layout matches the original program so an existing install can be
//! reused:
//!
//! ```text
//! %APPDATA%\DesktopHelper\Models\models.json   index (List<ModelInfo>)
//! %APPDATA%\DesktopHelper\Models\custom_XXXXXXXX.onnx   (or .mbonx)
//! ```

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

/// Mirrors `PDAI_GUI.Services.ModelType` (YOLOv5 = 0, YOLOv8 = 1, YOLO11 = 2,
/// Auto = 3) so `models.json` stays byte-compatible; `Yolo26` = 4 is a rewrite-only
/// extension for the end-to-end head (no NMS, `[1, max_det, 6]`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ModelKind {
    #[default]
    YoloV5,
    YoloV8,
    Yolo11,
    Auto,
    /// Ultralytics YOLO26: NMS-free end-to-end output `[1, max_det, 6]`.
    Yolo26,
}

impl ModelKind {
    pub fn label(self) -> &'static str {
        match self {
            ModelKind::YoloV5 => "YOLOv5",
            ModelKind::YoloV8 => "YOLOv8",
            ModelKind::Yolo11 => "YOLO11",
            ModelKind::Yolo26 => "YOLO26",
            ModelKind::Auto => "自动",
        }
    }

    pub fn from_label(label: &str) -> Self {
        match label.to_lowercase().as_str() {
            "yolov5" | "v5" => ModelKind::YoloV5,
            "yolov8" | "v8" => ModelKind::YoloV8,
            "yolo11" | "v11" => ModelKind::Yolo11,
            "yolo26" | "v26" => ModelKind::Yolo26,
            _ => ModelKind::Auto,
        }
    }

    /// 从文件名猜模型族（`三角洲v11 320.onnx` → YOLO11，`v26m` → YOLO26）。
    /// 猜不到就交给自动探测。
    pub fn infer_from_name(name: &str) -> Self {
        let lower = name.to_lowercase();
        if lower.contains("v26") {
            ModelKind::Yolo26
        } else if lower.contains("v11") {
            ModelKind::Yolo11
        } else if lower.contains("v8") {
            ModelKind::YoloV8
        } else if lower.contains("v5") {
            ModelKind::YoloV5
        } else {
            ModelKind::Auto
        }
    }

    /// Digits written to `models.json` by Newtonsoft for the enum value.
    pub fn raw(self) -> u8 {
        match self {
            ModelKind::YoloV5 => 0,
            ModelKind::YoloV8 => 1,
            ModelKind::Yolo11 => 2,
            ModelKind::Auto => 3,
            ModelKind::Yolo26 => 4,
        }
    }

    pub fn from_raw(value: u8) -> Self {
        match value {
            0 => ModelKind::YoloV5,
            1 => ModelKind::YoloV8,
            2 => ModelKind::Yolo11,
            4 => ModelKind::Yolo26,
            _ => ModelKind::Auto,
        }
    }
}

/// Newtonsoft writes the enum as a number, but hand-edited files may contain a
/// name; accept both.
fn de_model_kind<'de, D>(deserializer: D) -> std::result::Result<ModelKind, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::Number(number) => {
            ModelKind::from_raw(number.as_u64().unwrap_or(3) as u8)
        }
        serde_json::Value::String(text) => ModelKind::from_label(&text),
        _ => ModelKind::Auto,
    })
}

fn ser_model_kind<S>(kind: &ModelKind, serializer: S) -> std::result::Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_u8(kind.raw())
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum OutputFormat {
    #[default]
    Auto,
    Raw,
    RawObjectness,
    Xyxy,
    Cxcywh,
    NormalizedCxcywh,
}

impl OutputFormat {
    pub const OPTIONS: [Self; 6] = [
        Self::Auto,
        Self::Raw,
        Self::RawObjectness,
        Self::Xyxy,
        Self::Cxcywh,
        Self::NormalizedCxcywh,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "自动识别",
            Self::Raw => "原始类别分数",
            Self::RawObjectness => "原始 YOLOv5",
            Self::Xyxy => "成品 xyxy",
            Self::Cxcywh => "像素 cxcywh",
            Self::NormalizedCxcywh => "归一化 cxcywh",
        }
    }

    fn is_auto(&self) -> bool {
        *self == Self::Auto
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ModelEntry {
    pub id: String,
    pub name: String,
    #[serde(rename = "filePath", default)]
    pub file_path: String,
    #[serde(rename = "iconPath", default)]
    pub icon_path: String,
    #[serde(rename = "builtInIconUri", default)]
    pub builtin_icon: String,
    #[serde(default)]
    pub description: String,
    #[serde(rename = "isBuiltIn", default)]
    pub is_builtin: bool,
    #[serde(rename = "allowedRoles", default)]
    pub allowed_roles: Vec<String>,
    #[serde(
        rename = "modelType",
        default,
        deserialize_with = "de_model_kind",
        serialize_with = "ser_model_kind"
    )]
    pub model_type: ModelKind,
    #[serde(rename = "outputFormat", default, skip_serializing_if = "OutputFormat::is_auto")]
    pub output_format: OutputFormat,
    #[serde(rename = "imageSize", default)]
    pub image_size: i32,
    #[serde(rename = "numClasses", default)]
    pub num_classes: i32,
    #[serde(rename = "outputShape", default)]
    pub output_shape: String,
    #[serde(rename = "fileBytes", default)]
    pub file_bytes: u64,
    #[serde(rename = "params", default, skip_serializing_if = "Option::is_none")]
    pub params: Option<ModelParams>,
    #[serde(rename = "createdTime", default)]
    pub created: String,
    #[serde(rename = "modifiedTime", default)]
    pub modified: String,
}

impl ModelEntry {
    /// 显示标题：有备注优先显示备注，未填写备注时回退到模型名称。
    pub fn display_title(&self) -> &str {
        let note = self.description.trim();
        if note.is_empty() {
            &self.name
        } else {
            note
        }
    }

    pub fn path(&self) -> PathBuf {
        PathBuf::from(&self.file_path)
    }

    pub fn file_name(&self) -> String {
        Path::new(&self.file_path)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default()
    }

    pub fn kind_label(&self) -> String {
        if self.model_type == ModelKind::Auto {
            "自动".to_string()
        } else {
            self.model_type.label().to_string()
        }
    }

    pub fn size_label(&self) -> String {
        if self.image_size > 0 {
            format!("{}×{}", self.image_size, self.image_size)
        } else {
            "模型内定".to_string()
        }
    }

    pub fn file_size_label(&self) -> String {
        format_bytes(self.file_bytes)
    }

    pub fn classes_label(&self) -> String {
        if self.num_classes > 0 {
            format!("{} 类", self.num_classes)
        } else {
            "—".to_string()
        }
    }

    /// Applies this model's per-model parameters onto `cfg`; resolution stays
    /// automatic so the detector always uses the model's own input size.
    pub fn apply_to_config(&self, cfg: &mut crate::config::Config) {
        cfg.image_size = 0;
        if let Some(params) = &self.params {
            params.apply_to(cfg);
            // Model-specific parts are an explicit selection; a global forced
            // part would otherwise silently override them.
            cfg.switch_mode = 0;
        }
    }
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else if bytes > 0 {
        format!("{bytes} B")
    } else {
        "—".to_string()
    }
}

pub(crate) mod encrypted;
mod keyring;
/// Plain `.onnx` or this install's sealed container.
pub(crate) fn is_model_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("onnx") || e.eq_ignore_ascii_case("mbonx"))
}

mod external;
mod install;
mod maintenance;
mod params;
mod presets;
mod resolved;
mod store;

pub use params::ModelParams;
pub use presets::PRESETS;
pub use resolved::{ModelProbe, ResolvedModel};
pub(crate) use resolved::probe_model;
pub use store::ModelStore;
