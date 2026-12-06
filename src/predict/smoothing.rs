use super::*;

#[derive(Debug, Clone, Copy, Default)]
pub struct SmoothedBox {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl SmoothedBox {
    pub(crate) fn from_prediction(box_: &YoloPrediction) -> Self {
        Self {
            left: box_.left as f64,
            top: box_.top as f64,
            width: (box_.right - box_.left) as f64,
            height: (box_.bottom - box_.top) as f64,
        }
    }

    pub(super) fn center(&self) -> (f64, f64) {
        (self.left + self.width * 0.5, self.top + self.height * 0.5)
    }

    pub(super) fn right(&self) -> f64 {
        self.left + self.width
    }

    pub(super) fn bottom(&self) -> f64 {
        self.top + self.height
    }

    pub(super) fn iou(&self, other: &Self) -> f64 {
        let x1 = self.left.max(other.left);
        let y1 = self.top.max(other.top);
        let x2 = self.right().min(other.right());
        let y2 = self.bottom().min(other.bottom());
        let inter = (x2 - x1).max(0.0) * (y2 - y1).max(0.0);
        if inter <= 0.0 {
            return 0.0;
        }
        let area_a = self.width.max(0.0) * self.height.max(0.0);
        let area_b = other.width.max(0.0) * other.height.max(0.0);
        let union = area_a + area_b - inter;
        if union > 0.0 {
            inter / union
        } else {
            0.0
        }
    }
}

/// Exponential smoother with a time constant, so its response is identical at
/// 30 fps and 180 fps.
#[derive(Clone, Copy)]
pub(super) struct Smooth {
    pub(super) value: f64,
}

impl Smooth {
    pub(super) fn new(value: f64) -> Self {
        Self { value }
    }

    pub(super) fn update(&mut self, measurement: f64, dt_ms: f64, tau_ms: f64) {
        if dt_ms <= 0.0 || tau_ms <= 0.0 {
            self.value = measurement;
            return;
        }
        let alpha = 1.0 - (-dt_ms / tau_ms).exp();
        self.value += (measurement - self.value) * alpha;
    }

    pub(super) fn snap(&mut self, measurement: f64) {
        self.value = measurement;
    }
}

