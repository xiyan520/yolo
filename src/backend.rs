//! Runtime detection of execution providers and GPUs.
//!
//! `IVE.exe` shipped a single `onnxruntime.dll` next to the exe and offered
//! DirectML / TensorRT / CPU in its settings. Whether TensorRT actually worked
//! depended on a `nvinfer*.dll` being present, which the shipped build did not
//! include — so the option fell back to DirectML. We do the same, but say so:
//! the UI shows what was found instead of failing silently.

use std::path::PathBuf;

use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};

use crate::config::{DEVICE_CPU, DEVICE_DML, DEVICE_TENSORRT};

#[derive(Clone, Debug)]
pub struct Backend {
    pub device: i32,
    pub name: &'static str,
    pub available: bool,
    pub detail: String,
}

/// Everything the settings page needs to render the backend picker.
pub struct Detection {
    pub backends: Vec<Backend>,
    pub gpus: Vec<String>,
    pub ort: Option<PathBuf>,
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Looks for `onnxruntime.dll` where the loader will find it: exe dir, then PATH.
pub fn find_ort() -> Option<PathBuf> {
    let dir = exe_dir();
    let local = dir.join("onnxruntime.dll");
    if local.exists() {
        return Some(local);
    }
    if let Ok(path) = std::env::var("PATH") {
        for entry in std::env::split_paths(&path) {
            let candidate = entry.join("onnxruntime.dll");
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

fn find_dll(names: &[&str]) -> Option<PathBuf> {
    let dir = exe_dir();
    for name in names {
        let local = dir.join(name);
        if local.exists() {
            return Some(local);
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        let entries: Vec<PathBuf> = std::env::split_paths(&path).collect();
        for name in names {
            for entry in &entries {
                let candidate = entry.join(name);
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// Enumerates DXGI adapters; index in this list is the `GPU 索引` value.
pub fn gpu_adapters() -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return out;
        };
        let mut index = 0u32;
        loop {
            let Ok(adapter) = factory.EnumAdapters1(index) else {
                break;
            };
            if let Ok(desc) = adapter.GetDesc1() {
                let raw = &desc.Description;
                let len = raw.iter().position(|c| *c == 0).unwrap_or(raw.len());
                let name = String::from_utf16_lossy(&raw[..len]);
                if !name.trim().is_empty() {
                    out.push(name);
                }
            }
            index += 1;
            if index > 16 {
                break;
            }
        }
    }
    out
}

/// Probes what the shipped `onnxruntime.dll` can actually run.
pub fn detect() -> Detection {
    let ort = find_ort();
    let gpus = gpu_adapters();

    // DirectML: the provider ships inside onnxruntime.dll, but it needs the
    // DirectML.dll runtime next to it or on PATH.
    let dml_dll = find_dll(&["DirectML.dll"]);
    let dml_detail = match (&ort, &dml_dll) {
        (None, _) => "找不到 onnxruntime.dll".to_string(),
        (Some(_), None) => "缺少 DirectML.dll".to_string(),
        (Some(ort), Some(dml)) => format!(
            "{} + {}",
            ort.file_name().unwrap_or_default().to_string_lossy(),
            dml.file_name().unwrap_or_default().to_string_lossy()
        ),
    };
    let dml_available = ort.is_some() && dml_dll.is_some() && !gpus.is_empty();

    // TensorRT: needs the nvinfer runtime; without it the EP cannot be created.
    let nvinfer = find_dll(&["nvinfer_10.dll", "nvinfer.dll", "nvinfer_8.dll"]);
    let trt_available = ort.is_some() && nvinfer.is_some();
    let trt_detail = match &nvinfer {
        Some(dll) => format!(
            "{} · {}",
            dll.file_name().unwrap_or_default().to_string_lossy(),
            if gpus.is_empty() {
                "无可用 GPU".to_string()
            } else {
                format!("{} 个 GPU", gpus.len())
            }
        ),
        None => "缺少 nvinfer 运行时（原版发行包也没有）".to_string(),
    };

    Detection {
        backends: vec![
            Backend {
                device: DEVICE_DML,
                name: "DirectML",
                available: dml_available,
                detail: dml_detail,
            },
            Backend {
                device: DEVICE_TENSORRT,
                name: "TensorRT",
                available: trt_available,
                detail: trt_detail,
            },
            Backend {
                device: DEVICE_CPU,
                name: "CPU",
                available: true,
                detail: format!(
                    "{} 线程 · {}",
                    std::thread::available_parallelism()
                        .map(|n| n.get())
                        .unwrap_or(0),
                    if ort.is_some() {
                        "onnxruntime 已就绪"
                    } else {
                        "onnxruntime 缺失"
                    }
                ),
            },
        ],
        gpus,
        ort,
    }
}

/// Human-readable label for the GPU index stored in the config.
pub fn gpu_label(gpus: &[String], index: i32) -> String {
    if gpus.is_empty() {
        return if index < 0 {
            "默认".to_string()
        } else {
            format!("#{index}")
        };
    }
    let idx = index.max(0) as usize;
    match gpus.get(idx) {
        Some(name) => format!("#{idx} {name}"),
        None => format!("#{idx}"),
    }
}

static CACHE: std::sync::OnceLock<Detection> = std::sync::OnceLock::new();

/// Cached probe: PATH scanning is not something to repeat every frame.
pub fn cached() -> &'static Detection {
    CACHE.get_or_init(detect)
}

pub fn trt_available() -> bool {
    cached()
        .backends
        .iter()
        .any(|backend| backend.device == DEVICE_TENSORRT && backend.available)
}
