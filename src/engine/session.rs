use super::*;

pub(super) fn window_client_size(hwnd: windows::Win32::Foundation::HWND) -> Option<(i32, i32)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
    unsafe {
        let mut rect = RECT::default();
        GetClientRect(hwnd, &mut rect).ok()?;
        Some((rect.right - rect.left, rect.bottom - rect.top))
    }
}

/// Everything that has to be rebuilt when the model changes.
/// Capture side length: model input multiplied by `捕获倍率`, kept even so the
/// centre stays on a pixel boundary.
pub(super) fn scaled_capture_size(cfg: &Config, img_size: usize) -> usize {
    let (screen_w, screen_h) = primary_size();
    scaled_capture_size_for(cfg, img_size, screen_w.min(screen_h).max(64) as usize)
}

pub(crate) fn scaled_capture_size_for(cfg: &Config, img_size: usize, short_edge: usize) -> usize {
    let scale = cfg.capture_scale.clamp(1.0, 8.0);
    let size = (img_size as f32 * scale).round() as usize;
    size.max(img_size).min(short_edge).min(4096)
}

/// Box-averaging downscale of a BGRA frame. `src` is `n × n`, `dst` becomes
/// `m × m`; `n` must be a multiple of `m` (it always is here, since the capture
/// size is the model size times a whole-number factor).
pub(crate) fn downscale_bgra(src: &[u8], src_size: usize, dst_size: usize, dst: &mut Vec<u8>) {
    let need = dst_size * dst_size * 4;
    if dst.len() != need {
        dst.resize(need, 0);
    }
    if src_size == dst_size {
        dst.copy_from_slice(&src[..need]);
        return;
    }
    let factor = src_size / dst_size;
    if factor == 0 || src_size % dst_size != 0 {
        // Fall back to nearest sampling rather than mis-indexing.
        for y in 0..dst_size {
            let sy = y * src_size / dst_size;
            for x in 0..dst_size {
                let sx = x * src_size / dst_size;
                let s = (sy * src_size + sx) * 4;
                let d = (y * dst_size + x) * 4;
                dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
            }
        }
        return;
    }

    let count = (factor * factor) as u32;
    for y in 0..dst_size {
        for x in 0..dst_size {
            let mut sums = [0u32; 4];
            for dy in 0..factor {
                let row = (y * factor + dy) * src_size;
                for dx in 0..factor {
                    let s = (row + x * factor + dx) * 4;
                    sums[0] += src[s] as u32;
                    sums[1] += src[s + 1] as u32;
                    sums[2] += src[s + 2] as u32;
                    sums[3] += src[s + 3] as u32;
                }
            }
            let d = (y * dst_size + x) * 4;
            for c in 0..4 {
                dst[d + c] = (sums[c] / count) as u8;
            }
        }
    }
}

pub(super) struct Session {
    pub(super) detector: Detector,
    /// Side length actually captured, bounded by the screen.
    pub(super) capture_size: usize,
    /// Scratch buffer for the downscaled frame.
    pub(super) scaled: Vec<u8>,
    pub(super) resolved: ResolvedModel,
    pub(super) diagnostic: crate::diagnose::ModelDiagnostic,
}

pub(super) fn open_session(shared: &Shared, cfg: &Config) -> Result<Session> {
    let store = shared
        .store
        .lock()
        .map_err(|_| anyhow::anyhow!("model store poisoned"))?;

    let id = if !cfg.current_model.trim().is_empty() {
        cfg.current_model.trim().to_string()
    } else {
        store
            .entries()
            .first()
            .map(|e| e.id.clone())
            .context("模型库为空：请先在界面上添加一个 .onnx 模型")?
    };

    let resolved = store
        .resolve(&id)
        .with_context(|| format!("加载模型 {id}"))?;
    drop(store);

    let entry = resolved.entry.clone();
    let decrypted = crate::models::encrypted::load(&resolved.path)
        .with_context(|| format!("解密模型 {}", entry.name))?;
    let detector = match &decrypted {
        Some(bytes) => Detector::new_from_bytes(
            bytes,
            &entry.name,
            &entry,
            cfg.image_size,
            cfg.confidence.max(0.01) * 0.4,
            cfg.device,
            cfg.gpu_index,
        ),
        None => Detector::new(
            &resolved.path,
            &entry,
            cfg.image_size,
            // 推理层留低一档的门槛，真正的阈值在 `keep_prediction` 里卡：模型自带的
            // 分数截断若与界面上的「置信度」相同，预热点会被重复卡两次。
            cfg.confidence.max(0.01) * 0.4,
            cfg.device,
            cfg.gpu_index,
        ),
    }
    .with_context(|| format!("初始化推理器 ({})", entry.name))?;
    let capture_size = scaled_capture_size(&cfg, detector.img_size);
    let diagnostic = diagnose(
        detector.session(),
        resolved.entry.model_type,
        resolved.entry.output_format,
    );
    if let Some(err) = &diagnostic.error {
        crate::logwarn!("[diagnose] {}: {err}", resolved.entry.name);
    }

    Ok(Session {
        detector,
        capture_size,
        scaled: Vec::new(),
        resolved,
        diagnostic,
    })
}

