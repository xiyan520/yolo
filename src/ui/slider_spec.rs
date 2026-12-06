//! Numeric slider specification and shared row layout.

use gpui::{Bounds, Pixels};

use super::*;

#[derive(Clone, Copy)]
pub(super) struct SliderSpec {
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub precision: u8,
    pub unit: &'static str,
    pub prefix: &'static str,
    pub zero_label: Option<&'static str>,
    pub part_label: bool,
}

impl SliderSpec {
    pub(super) const fn new(
        min: f32,
        max: f32,
        step: f32,
        precision: u8,
        unit: &'static str,
    ) -> Self {
        Self {
            min,
            max,
            step,
            precision,
            unit,
            prefix: "",
            zero_label: None,
            part_label: false,
        }
    }

    pub(super) const fn integer(min: i32, max: i32, unit: &'static str) -> Self {
        Self::new(min as f32, max as f32, 1.0, 0, unit)
    }

    pub(super) const fn percent(min: i32, max: i32) -> Self {
        Self::new(min as f32, max as f32, 1.0, 0, "%")
    }

    pub(super) const fn part() -> Self {
        let mut spec = Self::new(-5.0, 5.0, 1.0, 0, "");
        spec.part_label = true;
        spec
    }

    pub(super) const fn with_prefix(mut self, prefix: &'static str) -> Self {
        self.prefix = prefix;
        self
    }

    pub(super) const fn with_zero_label(mut self, label: &'static str) -> Self {
        self.zero_label = Some(label);
        self
    }

    pub(super) fn sanitize(&self, value: f32) -> f32 {
        if !value.is_finite() {
            return self.min;
        }
        let clamped = value.clamp(self.min, self.max);
        if self.step <= 0.0 {
            return clamped;
        }
        let steps = ((clamped - self.min) / self.step).round();
        let snapped = (self.min + steps * self.step).clamp(self.min, self.max);
        let factor = 10f32.powi(self.precision as i32);
        (snapped * factor).round() / factor
    }

    /// Display-only clamp: keeps a stored value (e.g. 512 px) truthful instead
    /// of snapping it to the step grid before the user touches the slider.
    pub(super) fn clamp_value(&self, value: f32) -> f32 {
        if !value.is_finite() {
            return self.min;
        }
        let factor = 10f32.powi(self.precision as i32);
        (value.clamp(self.min, self.max) * factor).round() / factor
    }

    pub(super) fn ratio(&self, value: f32) -> f32 {
        ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    pub(super) fn raw(&self, value: f32) -> String {
        format!("{:.*}", self.precision as usize, value)
    }

    pub(super) fn format(&self, value: f32) -> String {
        if let Some(label) = self.zero_label {
            if value.abs() < 0.000_1 {
                return label.to_string();
            }
        }
        let number = self.raw(value);
        if self.part_label {
            return format!("{number} · {}", crate::aim::part_label(value as i32));
        }
        format!("{}{}{}", self.prefix, number, self.unit)
    }
}

#[derive(Clone, Copy)]
pub(super) struct SliderDrag {
    pub field: &'static str,
    pub is_modal: bool,
    pub value: f32,
}

pub(super) fn value_at(position: gpui::Point<Pixels>, bounds: Bounds<Pixels>, spec: SliderSpec) -> f32 {
    let x: f32 = position.x.into();
    let left: f32 = bounds.origin.x.into();
    let width: f32 = bounds.size.width.into();
    if width <= 0.0 {
        return spec.min;
    }
    spec.sanitize(spec.min + ((x - left) / width).clamp(0.0, 1.0) * (spec.max - spec.min))
}


pub(super) fn setting_block(
    label: &'static str,
    input: Div,
    track: Div,
    spec: SliderSpec,
    live: f32,
    error: Option<String>,
) -> Div {
    div()
        .flex().flex_col().gap_1().px_3().py_2().rounded_2xl()
        .hover(|s| s.bg(rgb(PANEL_ALT)))
        .child(
            div().flex().flex_row().items_center().justify_between().gap_3()
                .child(div().text_sm().text_color(rgb(MUTED)).child(label))
                .child(input),
        )
        .when_some(error, |row, err| {
            row.child(div().text_xs().text_color(rgb(DANGER)).child(err))
        })
        .child(track)
        .when(!spec.part_label, |row| {
            row.child(
                div().flex().flex_row().items_center().justify_between()
                    .text_xs().text_color(rgb(DIM))
                    .child(spec.format(spec.min))
                    .child(spec.format(live))
                    .child(spec.format(spec.max)),
            )
        })
}
