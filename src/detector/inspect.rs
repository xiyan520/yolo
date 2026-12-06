use ort::tensor::TensorElementType;

use super::*;
use crate::models::OutputFormat;

pub(crate) struct ModelSignature {
    pub input: [i64; 4],
    pub output: [i64; 3],
    pub family: ModelKind,
    pub layout: Layout,
}

pub(crate) fn inspect_model(
    session: &Session,
    kind: ModelKind,
    format: OutputFormat,
) -> Result<ModelSignature> {
    anyhow::ensure!(
        session.inputs.len() == 1 && session.outputs.len() == 1,
        "检测模型须有一个图像输入和一个检测输出"
    );
    let input = tensor_shape::<4>(&session.inputs[0].input_type, "输入")?;
    let output = tensor_shape::<3>(&session.outputs[0].output_type, "输出")?;
    anyhow::ensure!(
        matches!(input[0], -1 | 1) && input[1] == 3,
        "需要单批次 RGB NCHW 输入，实际为 {input:?}"
    );
    anyhow::ensure!(
        matches!(output[0], -1 | 1),
        "需要单批次检测输出，实际为 {output:?}"
    );
    anyhow::ensure!(
        input[2] < 0 || input[3] < 0 || input[2] == input[3],
        "需要方形输入，实际为 {input:?}"
    );

    let metadata = session.metadata().ok();
    let read = |key| metadata.as_ref().and_then(|m| m.custom(key).ok().flatten());
    if let Some(task) = read("task") {
        anyhow::ensure!(
            task.eq_ignore_ascii_case("detect"),
            "当前只支持检测模型，模型任务为 {task}"
        );
    }
    let embedded_nms = read("nms").as_deref().is_some_and(truthy)
        || read("args").as_deref().is_some_and(|args| {
            args.trim_matches(['{', '}'])
                .split(',')
                .filter_map(|item| item.split_once(':'))
                .any(|(key, val)| key.trim().trim_matches(['\'', '"']) == "nms" && truthy(val))
        });
    let end_to_end = read("end2end").as_deref().is_some_and(truthy);
    let classes = crate::classes::class_names(session).map_or(0, |names| names.len());
    let layout = choose_layout(output, classes, kind, format, embedded_nms || end_to_end)?;

    let family = match (
        layout.format,
        read("description").unwrap_or_default().to_ascii_lowercase(),
    ) {
        (OutputFormat::RawObjectness, _) => ModelKind::YoloV5,
        (_, _) if end_to_end => ModelKind::Yolo26,
        (_, desc) if desc.contains("yolo26") => ModelKind::Yolo26,
        (_, desc) if desc.contains("yolo11") => ModelKind::Yolo11,
        (_, _) if matches!(kind, ModelKind::Yolo11 | ModelKind::Yolo26) => kind,
        _ => ModelKind::YoloV8,
    };
    Ok(ModelSignature {
        input,
        output,
        family,
        layout,
    })
}

fn tensor_shape<const N: usize>(value: &ValueType, label: &str) -> Result<[i64; N]> {
    match value {
        ValueType::Tensor {
            ty: TensorElementType::Float32,
            dimensions,
            ..
        } => dimensions
            .as_slice()
            .try_into()
            .map_err(|_| anyhow::anyhow!("{label}需要 {N} 维 FP32 张量，实际为 {dimensions:?}")),
        _ => anyhow::bail!("{label}需要 FP32 张量，实际为 {value:?}"),
    }
}

fn truthy(value: &str) -> bool {
    let value = value.trim().trim_matches(['\'', '"']);
    value.eq_ignore_ascii_case("true") || value == "1"
}

/// Only use the model-library family to break ties. The class table and actual
/// feature width can prove that an older preset was labelled incorrectly.
fn choose_layout(
    output: [i64; 3],
    class_count: usize,
    kind: ModelKind,
    format: OutputFormat,
    processed: bool,
) -> Result<Layout> {
    use OutputFormat::*;
    let [_, a, b] = output;
    let layout = |format, transposed, feats, classes| Layout {
        format,
        transposed,
        feats,
        classes,
    };
    if processed || matches!(format, Xyxy | Cxcywh | NormalizedCxcywh) {
        anyhow::ensure!(
            !processed || matches!(format, Auto | Xyxy),
            "图中已标记成品 xyxy，输出格式设置与模型冲突"
        );
        let transposed = if b == 6 {
            false
        } else if a == 6 {
            true
        } else {
            anyhow::bail!("成品检测需要六个通道，实际输出为 {output:?}");
        };
        return Ok(layout(
            if format == Auto { Xyxy } else { format },
            transposed,
            6,
            class_count,
        ));
    }

    if class_count > 0 {
        let mut matches = Vec::with_capacity(2);
        for (raw, offset) in [(Raw, 4), (RawObjectness, 5)] {
            if format != Auto && format != raw {
                continue;
            }
            let feats = class_count + offset;
            for (transposed, axis) in [(false, b), (true, a)] {
                if axis == feats as i64 {
                    matches.push(layout(raw, transposed, feats, class_count));
                }
            }
        }
        if format == Auto && matches.len() > 1 && kind != ModelKind::Auto {
            let expected = if kind == ModelKind::YoloV5 {
                RawObjectness
            } else {
                Raw
            };
            matches.retain(|candidate| candidate.format == expected);
        }
        if let [matched] = matches.as_slice() {
            anyhow::ensure!(
                format != Auto || matched.transposed || matched.feats != 6,
                "六列输出可能是原始检测或成品框，请在模型页选择输出格式"
            );
            return Ok(*matched);
        }
        anyhow::bail!(
            "输出 {output:?} 与 {class_count} 类的格式无法唯一匹配，请在模型页核对输出格式"
        );
    }

    let (transposed, width) = match (a, b) {
        (a, b) if b < 0 && a > 0 => (true, a),
        (a, b) if a < 0 && b > 0 => (false, b),
        (a, b) if a > 0 && a < b => (true, a),
        (a, b) if b > 0 && b < a => (false, b),
        _ => anyhow::bail!("无法识别类别轴，输出为 {output:?}，请使用带类别元数据的检测导出"),
    };
    anyhow::ensure!(
        width != 6 || format != Auto,
        "六列输出可能是原始检测或成品框，请在模型页选择输出格式"
    );
    let objectness = format == RawObjectness
        || (format == Auto
            && (kind == ModelKind::YoloV5 || (kind == ModelKind::Auto && width == 85)));
    let minimum = if objectness { 5 } else { 4 };
    anyhow::ensure!(width > minimum, "输出 {output:?} 没有可识别的类别分数");
    Ok(layout(
        if objectness { RawObjectness } else { Raw },
        transposed,
        width as usize,
        (width - minimum) as usize,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_two_classes_on_feature_axis_and_requires_explicit_ambiguous_rows() {
        let layout =
            choose_layout([1, 6, 8400], 2, ModelKind::Auto, OutputFormat::Auto, false).unwrap();
        assert!(layout.transposed);
        assert_eq!(layout.format, OutputFormat::Raw);
        assert!(
            choose_layout([1, 8400, 6], 2, ModelKind::Auto, OutputFormat::Auto, false).is_err()
        );
        assert_eq!(
            choose_layout([1, 8400, 6], 2, ModelKind::Auto, OutputFormat::Raw, false)
                .unwrap()
                .classes,
            2
        );
    }

    #[test]
    fn class_metadata_overrides_stale_presets_and_identifies_dynamic_rows() {
        let layout =
            choose_layout([1, 13, -1], 9, ModelKind::YoloV5, OutputFormat::Auto, false).unwrap();
        assert_eq!(layout.format, OutputFormat::Raw);
        assert!(layout.transposed);
        let layout =
            choose_layout([1, -1, 7], 2, ModelKind::Auto, OutputFormat::Auto, false).unwrap();
        assert_eq!(layout.format, OutputFormat::RawObjectness);
        assert!(!layout.transposed);
    }

    #[test]
    fn a_metadata_free_coco_v5_export_keeps_legacy_auto_detection() {
        let layout =
            choose_layout([1, 25200, 85], 0, ModelKind::Auto, OutputFormat::Auto, false).unwrap();
        assert_eq!(layout.format, OutputFormat::RawObjectness);
        assert_eq!(layout.classes, 80);
        let manual =
            choose_layout([1, 25200, 85], 0, ModelKind::Auto, OutputFormat::Raw, false).unwrap();
        assert_eq!(manual.classes, 81);
    }

    #[test]
    fn processed_metadata_validates_width_and_rejects_an_incompatible_override() {
        let layout =
            choose_layout([1, 300, 6], 9, ModelKind::Auto, OutputFormat::Auto, true).unwrap();
        assert_eq!(layout.format, OutputFormat::Xyxy);
        assert!(choose_layout([1, 300, 8], 9, ModelKind::Auto, OutputFormat::Auto, true).is_err());
        assert!(
            choose_layout([1, 300, 6], 9, ModelKind::Auto, OutputFormat::Cxcywh, true).is_err()
        );
    }
}
