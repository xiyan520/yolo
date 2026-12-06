//! YOLO inference through ONNX Runtime (DirectML or CPU), ported from
//! `YOLOv5Detector` / `YOLOv8Detector` in the original assembly.

use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};
use ort::execution_providers::{CPUExecutionProvider, DirectMLExecutionProvider};
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::{Tensor, ValueType};

use crate::config::{DEVICE_DML, DEVICE_TENSORRT};
use ort::execution_providers::TensorRTExecutionProvider;

/// Which execution provider the session was built with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Provider {
    Cpu,
    Dml,
    Trt,
}
use crate::models::{ModelKind, OutputFormat};

#[derive(Debug, Clone, Copy)]
pub struct YoloPrediction {
    pub label: i32,
    pub score: f32,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl YoloPrediction {
    pub fn center(&self) -> (f32, f32) {
        (
            (self.left + self.right) * 0.5,
            (self.top + self.bottom) * 0.5,
        )
    }

    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }
}

/// Output layout decoded from the ONNX graph metadata.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Layout {
    pub(crate) format: OutputFormat,
    pub(crate) feats: usize,
    pub(crate) classes: usize,
    pub(crate) transposed: bool,
}

/// Per-frame timing of the last inference, in milliseconds. Split so a slow
/// pipeline can be pinned to the host-side conversion, the EP or the decode.
#[derive(Debug, Clone, Copy, Default)]
pub struct Timing {
    pub preprocess_ms: f32,
    pub run_ms: f32,
    pub postprocess_ms: f32,
}

pub struct Detector {
    session: Session,
    input_name: String,
    output_name: String,
    pub img_size: usize,
    conf: f32,
    iou: f32,
    layout: Layout,
    /// CPU-backed input tensor reused by the sequential inference session.
    input: Tensor<f32>,
    pub device_label: &'static str,
    /// Timing of the most recent `infer` call.
    timing: Timing,
}

mod build;
mod decode;
mod infer;
mod inspect;
mod postprocess;
pub(crate) use inspect::inspect_model;
