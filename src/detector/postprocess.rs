use super::decode::iou;
use super::*;

pub(super) fn decode_predictions(
    layout: Layout,
    shape: &[i64],
    data: &[f32],
    img_size: usize,
    confidence: f32,
    iou_threshold: f32,
) -> Result<Vec<YoloPrediction>> {
    let [1, a, b] = shape else {
        anyhow::bail!("运行时检测输出需要单批三维张量，实际为 {shape:?}");
    };
    let (rows, feats) = if layout.transposed {
        (*b, *a)
    } else {
        (*a, *b)
    };
    anyhow::ensure!(
        rows >= 0
            && feats == layout.feats as i64
            && (rows as usize).checked_mul(layout.feats) == Some(data.len()),
        "检测输出形状与已识别布局不符：{shape:?}，预期 {} 个特征",
        layout.feats
    );
    let rows = rows as usize;
    let raw = matches!(
        layout.format,
        OutputFormat::Raw | OutputFormat::RawObjectness
    );
    let mut predictions = Vec::with_capacity(rows.min(64));
    for row in 0..rows {
        let get = |feature| {
            if layout.transposed {
                data[feature * rows + row]
            } else {
                data[row * layout.feats + feature]
            }
        };
        let (score, label) = if raw {
            let has_objectness = layout.format == OutputFormat::RawObjectness;
            let objectness = if has_objectness { get(4) } else { 1.0 };
            let offset = if has_objectness { 5 } else { 4 };
            let mut score = f32::NEG_INFINITY;
            let mut label = 0;
            for c in 0..layout.classes {
                let value = get(offset + c);
                if value > score {
                    score = value;
                    label = c as i32;
                }
            }
            (score * objectness, label)
        } else {
            let class = get(5);
            if !class.is_finite()
                || class < 0.0
                || class.fract() != 0.0
                || class >= i32::MAX as f32
                || (layout.classes > 0 && class >= layout.classes as f32)
            {
                continue;
            }
            (get(4), class as i32)
        };
        if !score.is_finite() || score <= confidence {
            continue;
        }
        let [a, b, c, d] = [get(0), get(1), get(2), get(3)];
        let size = img_size as f32;
        // `YoloDetector.DecodeV8` / `DecodeNmsed`: a tensor whose four
        // coordinates are all inside 0..1 is normalized, not pixel-valued.
        let normalized = [a, b, c, d].iter().all(|v| (0.0..=1.0).contains(v));
        let [left, top, right, bottom] = if layout.format == OutputFormat::Xyxy {
            let scale = if normalized { size } else { 1.0 };
            [
                a.min(c) * scale,
                b.min(d) * scale,
                a.max(c) * scale,
                b.max(d) * scale,
            ]
        } else {
            let scale = if layout.format == OutputFormat::NormalizedCxcywh
                || (layout.format == OutputFormat::Raw && normalized)
            {
                size
            } else {
                1.0
            };
            [
                (a - c * 0.5) * scale,
                (b - d * 0.5) * scale,
                (a + c * 0.5) * scale,
                (b + d * 0.5) * scale,
            ]
        };
        // Target clamps every decoded edge to [0, imageSize - 1].
        let limit = size - 1.0;
        let left = left.clamp(0.0, limit);
        let top = top.clamp(0.0, limit);
        let right = right.clamp(0.0, limit);
        let bottom = bottom.clamp(0.0, limit);
        if [left, top, right, bottom].iter().all(|x| x.is_finite()) && right > left && bottom > top
        {
            predictions.push(YoloPrediction {
                label,
                score,
                left,
                top,
                right,
                bottom,
            });
        }
    }

    if layout.format == OutputFormat::Xyxy {
        Ok(predictions)
    } else {
        Ok(nms(predictions, iou_threshold))
    }
}

fn nms(mut boxes: Vec<YoloPrediction>, threshold: f32) -> Vec<YoloPrediction> {
    const MAX_DETECTIONS: usize = 300;
    boxes.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut kept: Vec<YoloPrediction> = Vec::with_capacity(boxes.len().min(MAX_DETECTIONS));
    for candidate in boxes {
        if kept
            .iter()
            .any(|best| best.label == candidate.label && iou(best, &candidate) >= threshold)
        {
            continue;
        }
        kept.push(candidate);
        if kept.len() == MAX_DETECTIONS {
            break;
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_boxes_keep_pixel_coordinates_and_use_the_highest_score() {
        let layout = Layout {
            format: OutputFormat::Raw,
            feats: 6,
            classes: 2,
            transposed: true,
        };
        let rows = decode_predictions(
            layout,
            &[1, 6, 2],
            &[12., 14., 14., 14., 8., 8., 6., 6., 0.991, 0.2, 0.999, 0.9],
            320,
            0.25,
            0.45,
        )
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].label, rows[0].score, rows[0].left, rows[0].top),
            (1, 0.999, 8., 11.)
        );
        assert!(decode_predictions(layout, &[1, 7, 2], &[0.; 14], 320, 0.25, 0.45).is_err());
    }

    #[test]
    fn objectness_contributes_to_yolov5_score() {
        let layout = Layout {
            format: OutputFormat::RawObjectness,
            feats: 7,
            classes: 2,
            transposed: false,
        };
        let data = [
            30., 30., 10., 10., 0.25, 0.99, 0.4, 50., 50., 10., 10., 0.8, 0.5, 0.75,
        ];
        let rows = decode_predictions(layout, &[1, 2, 7], &data, 320, 0.3, 0.45).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].label, 1);
        assert!((rows[0].score - 0.6).abs() < 1e-6);
    }

    #[test]
    fn final_boxes_keep_overlap_order_and_pixel_coordinates() {
        let layout = Layout {
            format: OutputFormat::Xyxy,
            feats: 6,
            classes: 1,
            transposed: false,
        };
        let rows = decode_predictions(
            layout,
            &[1, 2, 6],
            &[10., 10., 20., 20., 0.8, 0., 30., 30., 40., 40., 0.9, 0.],
            640,
            0.25,
            0.45,
        )
        .unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (rows[0].score, rows[1].score, rows[0].right),
            (0.8, 0.9, 20.0)
        );
    }

    #[test]
    fn normalized_boxes_are_scaled_to_model_pixels() {
        let layout = Layout {
            format: OutputFormat::Xyxy,
            feats: 6,
            classes: 1,
            transposed: false,
        };
        let rows = decode_predictions(
            layout,
            &[1, 1, 6],
            &[0.1, 0.2, 0.5, 0.6, 0.9, 0.],
            640,
            0.25,
            0.45,
        )
        .unwrap();
        let box_ = rows[0];
        assert!((box_.left - 64.0).abs() < 0.01);
        assert!((box_.top - 128.0).abs() < 0.01);
        assert!((box_.right - 320.0).abs() < 0.01);
        assert!((box_.bottom - 384.0).abs() < 0.01);
    }

    #[test]
    fn a_normalized_raw_tensor_is_scaled_by_the_model_size() {
        let layout = Layout {
            format: OutputFormat::Raw,
            feats: 6,
            classes: 2,
            transposed: true,
        };
        let rows = decode_predictions(
            layout,
            &[1, 6, 1],
            &[0.5, 0.5, 0.2, 0.2, 0.1, 0.9],
            320,
            0.25,
            0.45,
        )
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert!((rows[0].left - 128.0).abs() < 0.01);
        assert!((rows[0].right - 192.0).abs() < 0.01);
    }

    #[test]
    fn nms_is_class_aware_and_caps_sorted_detections() {
        let same_box = YoloPrediction {
            label: 0,
            score: 0.95,
            left: 0.,
            top: 0.,
            right: 10.,
            bottom: 10.,
        };
        let mut boxes = vec![
            same_box,
            YoloPrediction {
                score: 0.94,
                ..same_box
            },
            YoloPrediction {
                label: 1,
                score: 0.93,
                ..same_box
            },
        ];
        boxes.extend((1..330).map(|i| YoloPrediction {
            left: i as f32 * 20.,
            right: i as f32 * 20. + 10.,
            score: 0.9,
            ..same_box
        }));
        let kept = nms(boxes, 0.45);
        assert_eq!(kept.len(), 300);
        assert_eq!((kept[0].score, kept[1].label), (0.95, 1));
        assert!(kept.iter().all(|p| p.score != 0.94));
        // Target suppresses on `IoU >= threshold`, so identical boxes go at 1.0.
        assert_eq!(nms(vec![same_box, same_box], 1.0).len(), 1);
    }
}
