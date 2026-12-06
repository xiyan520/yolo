use super::*;

#[derive(Clone)]
pub(super) struct SelectOption {
    pub(super) value: i32,
    pub(super) label: SharedString,
    pub(super) detail: Option<SharedString>,
    pub(super) disabled: bool,
}

impl SelectOption {
    pub(super) fn new(value: i32, label: impl Into<SharedString>) -> Self {
        Self {
            value,
            label: label.into(),
            detail: None,
            disabled: false,
        }
    }

    pub(super) fn with_detail(
        value: i32,
        label: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        disabled: bool,
    ) -> Self {
        Self {
            value,
            label: label.into(),
            detail: Some(detail.into()),
            disabled,
        }
    }
}

/// 部位下拉：5（头顶）到 -5（腿），值与 `crate::aim::part_label` 对齐。
pub(super) fn part_options() -> Vec<SelectOption> {
    (-5..=5)
        .rev()
        .map(|part| SelectOption::new(part, format!("{part} · {}", crate::aim::part_label(part))))
        .collect()
}

pub(super) fn part_value_label(part: i32) -> String {
    format!("{part} · {}", crate::aim::part_label(part))
}

pub(super) const SCALE_STEPS: &[(i32, f32, &str)] = &[
    (10, 1.0, "1.0x（原版视野）"),
    (15, 1.5, "1.5x 视野"),
    (20, 2.0, "2.0x 视野"),
    (30, 3.0, "3.0x 视野"),
    (40, 4.0, "4.0x 视野"),
    (60, 6.0, "6.0x 视野"),
];

pub(super) fn scale_value(scale: f32) -> i32 {
    SCALE_STEPS
        .iter()
        .find(|(_, v, _)| (*v - scale).abs() < 0.01)
        .map(|(id, _, _)| *id)
        .unwrap_or((scale * 10.0).round() as i32)
}

pub(super) fn scale_label(scale: f32) -> String {
    if (scale - 1.0).abs() < 0.01 {
        "1.0x（原版视野）".to_string()
    } else {
        format!("{:.1}x 视野", scale)
    }
}

pub(super) fn scale_options() -> Vec<SelectOption> {
    SCALE_STEPS
        .iter()
        .map(|(id, _, label)| SelectOption::new(*id, *label))
        .collect()
}

pub(super) fn enabled_values(options: &[SelectOption]) -> Vec<i32> {
    options
        .iter()
        .filter(|option| !option.disabled)
        .map(|option| option.value)
        .collect()
}

pub(super) fn option_index(current: i32, options: &[SelectOption]) -> usize {
    enabled_values(options)
        .iter()
        .position(|value| *value == current)
        .unwrap_or(0)
}
