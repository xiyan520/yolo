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
        }
    }

    pub(super) const fn integer(min: i32, max: i32, unit: &'static str) -> Self {
        Self::new(min as f32, max as f32, 1.0, 0, unit)
    }

    pub(super) const fn percent(min: i32, max: i32) -> Self {
        Self::new(min as f32, max as f32, 1.0, 0, "%")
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
        format!("{}{}{}", self.prefix, number, self.unit)
    }
}

#[derive(Clone, Copy)]
pub(super) struct SliderDrag {
    pub field: &'static str,
    pub is_modal: bool,
    pub value: f32,
    pub overshoot: f32,
    bounds: Bounds<Pixels>,
    spec: SliderSpec,
}

impl SliderDrag {
    pub(super) fn start(field: &'static str, is_modal: bool, bounds: Bounds<Pixels>, spec: SliderSpec, at: gpui::Point<Pixels>) -> Self {
        let mut drag = Self { field, is_modal, value: spec.min, overshoot: 0.0, bounds, spec };
        drag.update(at);
        drag
    }

    pub(super) fn update(&mut self, at: gpui::Point<Pixels>) -> bool {
        let value = value_at(at, self.bounds, self.spec);
        let raw = f32::from(at.x - at.x.clamp(self.bounds.left(), self.bounds.right()));
        let cap = motion::POINTER_RETURN;
        let overshoot = raw * cap / (cap + raw.abs());
        let changed = self.value != value || (self.overshoot - overshoot).abs() > 0.02;
        self.value = value;
        self.overshoot = overshoot;
        changed
    }
}

pub(super) fn finish_drag(drag: &mut Option<SliderDrag>, field: &str, is_modal: bool) -> Option<f32> {
    drag.take_if(|drag| drag.field == field && drag.is_modal == is_modal)
        .map(|drag| drag.value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resistance_changes_the_visual_thumb_only_and_is_bounded() {
        let bounds = Bounds::new(gpui::point(px(0.0), px(0.0)), size(px(100.0), px(10.0)));
        let spec = SliderSpec::integer(0, 6, " px");
        let mut drag = SliderDrag::start("glass_refraction", false, bounds, spec, gpui::point(px(105.0), px(0.0)));
        let near = drag.overshoot;
        assert!(drag.update(gpui::point(px(800.0), px(0.0))));
        assert!(drag.overshoot > near && drag.overshoot < motion::POINTER_RETURN);
        assert_eq!(drag.value, 6.0);
        assert!(drag.update(gpui::point(px(50.0), px(0.0))));
        assert_eq!(drag.overshoot, 0.0);
        assert_eq!(drag.value, 3.0);
    }

    #[test]
    fn unrelated_mouse_up_cannot_consume_a_slider_drag() {
        let bounds = Bounds::new(gpui::point(px(0.0), px(0.0)), size(px(100.0), px(10.0)));
        let mut drag = Some(SliderDrag::start("glass_refraction", false, bounds, SliderSpec::integer(0, 6, " px"), gpui::point(px(100.0), px(0.0))));
        assert_eq!(finish_drag(&mut drag, "glass_blur", false), None);
        assert_eq!(finish_drag(&mut drag, "glass_refraction", true), None);
        assert_eq!(finish_drag(&mut drag, "glass_refraction", false), Some(6.0));
        assert!(drag.is_none());
    }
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
        .hover(|s| s.bg(rgba(0xDF_F0_EC_55)))
        .child(
            div().flex().flex_row().items_center().justify_between().gap_3()
                .child(div().text_sm().text_color(rgb(MUTED)).child(label))
                .child(input),
        )
        .when_some(error, |row, err| {
            row.child(div().text_xs().text_color(rgb(DANGER)).child(err))
        })
        .child(track)
        .child(
            div().flex().flex_row().items_center().justify_between()
                .text_xs().text_color(rgb(DIM))
                .child(spec.format(spec.min))
                .child(spec.format(live))
                .child(spec.format(spec.max)),
        )
}
