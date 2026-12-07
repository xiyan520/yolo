//! Offline replay: runs the loaded model against a saved screenshot.
//!
//! Used to answer "why is this target not detected?" without guessing: it feeds
//! the same preprocessing the live loop uses (centre crop → resize → BGRA) and
//! prints every class score, including the ones below the configured threshold.

use std::path::Path;

use anyhow::{Context, Result};

use crate::config::Config;
use crate::detector::Detector;
use crate::models::ModelStore;

/// Box blur-free nearest/bilinear resize of an RGBA image into a BGRA buffer of
/// `size × size`.
fn to_bgra(input: &image::RgbaImage, size: usize) -> Vec<u8> {
    let resized = image::imageops::resize(
        input,
        size as u32,
        size as u32,
        image::imageops::FilterType::Triangle,
    );
    rgba_to_bgra(resized)
}

fn rgba_to_bgra(image: image::RgbaImage) -> Vec<u8> {
    let mut out = image.into_raw();
    for pixel in out.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    out
}

fn centre_square(img: &image::RgbaImage, size: usize) -> image::RgbaImage {
    let (w, h) = (img.width(), img.height());
    let side = w.min(h).min(size as u32);
    let left = (w - side) / 2;
    let top = (h - side) / 2;
    image::imageops::crop_imm(img, left, top, side, side).to_image()
}

pub fn run(image_path: &Path, cfg: &Config, store: &mut ModelStore) -> Result<()> {
    let image = image::open(image_path)
        .with_context(|| format!("读取图片 {}", image_path.display()))?
        .to_rgba8();
    println!(
        "图片 {} · {}x{}",
        image_path.display(),
        image.width(),
        image.height()
    );

    let id = if cfg.current_model.is_empty() {
        "sjz1".to_string()
    } else {
        cfg.current_model.clone()
    };
    let resolved = store
        .resolve(&id)
        .with_context(|| format!("加载模型 {id}"))?;

    // 模型库里的容器用本安装密钥封装，先解密再交给 ORT（原先这里直接按路径
    // 打开，默认内置模型就是容器，所以 `--replay` 必定失败）。
    let decrypted = crate::models::encrypted::load(&resolved.path)
        .with_context(|| format!("读取模型 {}", resolved.path.display()))?;
    let mut detector = match &decrypted {
        Some(bytes) => Detector::new_from_bytes(
            bytes,
            &resolved.entry.name,
            &resolved.entry,
            cfg.image_size,
            // Score everything: the point of the replay is to see sub-threshold hits.
            0.01,
            cfg.device,
            cfg.gpu_index,
        ),
        None => Detector::new(
            &resolved.path,
            &resolved.entry,
            cfg.image_size,
            0.01,
            cfg.device,
            cfg.gpu_index,
        ),
    }
    .with_context(|| "初始化推理器")?;

    let size = detector.img_size;
    let diagnostic = crate::diagnose::diagnose(
        detector.session(),
        resolved.entry.model_type,
        resolved.entry.output_format,
    );
    println!(
        "模型 {} · {} · 输入 {size}x{size} · 设备 {}",
        resolved.entry.name,
        diagnostic.summary(),
        detector.device_label
    );

    let names: Vec<String> = crate::classes::build(
        detector.session(),
        &id,
        resolved.entry.model_type,
        detector.class_count(),
    )
        .entries
        .iter()
        .map(|entry| format!("{}={}", entry.id, entry.name))
        .collect();
    println!("类别 {}", names.join("  "));

    // Pass 1: exactly what the live loop sees (centre square of the screen).
    let capture_size = crate::engine::scaled_capture_size_for(
        cfg,
        size,
        image.width().min(image.height()) as usize,
    );
    let cropped = centre_square(&image, capture_size);
    let captured = rgba_to_bgra(cropped);
    let mut bgra = Vec::new();
    crate::engine::downscale_bgra(&captured, capture_size, size, &mut bgra);
    report("中心裁剪", &mut detector, &bgra, size)?;

    // Pass 2: the whole frame squeezed in, so a target that sits outside the
    // centre square still shows up.
    let bgra = to_bgra(&image, size);
    report("整图缩放", &mut detector, &bgra, size)?;

    // `IVE_BENCH=<n>`: steady-state timing, same input every iteration.
    if let Some(iterations) = std::env::var("IVE_BENCH")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|n| *n > 0)
    {
        let (mut pre, mut run, mut post) = (0.0f64, 0.0f64, 0.0f64);
        for _ in 0..iterations {
            detector.infer(&bgra)?;
            let t = detector.timing();
            pre += f64::from(t.preprocess_ms);
            run += f64::from(t.run_ms);
            post += f64::from(t.postprocess_ms);
        }
        let n = f64::from(iterations);
        println!(
            "\n== 基准 · {iterations} 次 ==\n  预处理 {:.2} ms · 推理 {:.2} ms · 后处理 {:.2} ms · 合计 {:.2} ms/次",
            pre / n,
            run / n,
            post / n,
            (pre + run + post) / n,
        );
    }

    Ok(())
}

fn report(title: &str, detector: &mut Detector, bgra: &[u8], size: usize) -> Result<()> {
    let predictions = detector.infer(bgra).context("推理")?;
    let t = detector.timing();
    println!(
        "\n== {title} ==  ({:.2} + {:.2} + {:.2} ms)",
        t.preprocess_ms, t.run_ms, t.postprocess_ms,
    );

    if predictions.is_empty() {
        println!("  没有任何超过 0.01 的检测框");
        return Ok(());
    }

    let mut best: std::collections::BTreeMap<i32, (f32, usize, String)> =
        std::collections::BTreeMap::new();
    for prediction in &predictions {
        let entry = best
            .entry(prediction.label)
            .or_insert((0.0, 0, String::new()));
        entry.1 += 1;
        if prediction.score >= entry.0 {
            let (cx, cy) = prediction.center();
            entry.0 = prediction.score;
            entry.2 = format!(
                "中心({:.0},{:.0}) {:.0}x{:.0}px",
                cx,
                cy,
                prediction.width(),
                prediction.height()
            );
        }
    }
    for (label, (score, count, detail)) in best {
        println!("  类别 {label:<2} 最高 {score:.3} · {count} 个框 · {detail} (输入 {size}px)");
    }
    Ok(())
}

/// Writes a BGRA frame as a top-down 32-bit BMP so it can be re-fed to `--replay`.
pub fn save_bmp(path: &str, bgra: &[u8], size: usize) -> Result<()> {
    use std::io::Write;
    let pixel_bytes = (size * size * 4) as u32;
    let file_size = 14 + 40 + pixel_bytes;
    let mut file = std::fs::File::create(path)?;
    let mut header = Vec::with_capacity(54);
    header.extend_from_slice(b"BM");
    header.extend_from_slice(&file_size.to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes());
    header.extend_from_slice(&54u32.to_le_bytes());
    header.extend_from_slice(&40u32.to_le_bytes());
    header.extend_from_slice(&(size as i32).to_le_bytes());
    header.extend_from_slice(&(-(size as i32)).to_le_bytes());
    header.extend_from_slice(&1u16.to_le_bytes());
    header.extend_from_slice(&32u16.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    header.extend_from_slice(&pixel_bytes.to_le_bytes());
    header.extend_from_slice(&2835i32.to_le_bytes());
    header.extend_from_slice(&2835i32.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    file.write_all(&header)?;
    file.write_all(&bgra[..pixel_bytes as usize])?;
    Ok(())
}
