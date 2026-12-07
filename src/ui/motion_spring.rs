//! Closed-form damped springs. Retargeting preserves displacement and velocity.
pub(super) struct SpringSpec {
    pub stiffness: f32,
    pub damping: f32,
    pub mass: f32,
    pub tolerance: f32,
}

pub(super) const SNAPPY: SpringSpec = SpringSpec {
    stiffness: 500.0,
    damping: 35.0,
    mass: 0.7,
    tolerance: 0.002,
};
pub(super) const RESPONSIVE: SpringSpec = SpringSpec {
    stiffness: 380.0,
    damping: 30.0,
    mass: 0.8,
    tolerance: 0.13,
};
pub(super) const SMOOTH: SpringSpec = SpringSpec {
    stiffness: 260.0,
    damping: 28.0,
    mass: 1.0,
    tolerance: 0.003,
};
pub(super) const SOFT: SpringSpec = SpringSpec {
    stiffness: 180.0,
    damping: 24.0,
    mass: 1.1,
    tolerance: 0.003,
};

#[derive(Clone, Copy, Debug)]
pub(super) struct Spring {
    pub value: f32,
    pub speed: f32,
}

impl Spring {
    pub fn at(value: f32) -> Self {
        Self { value, speed: 0.0 }
    }

    /// Exact underdamped solution for the presets above. This gives the same
    /// trajectory across refresh rates without an Euler integration loop.
    pub fn advance(
        &mut self,
        target: f32,
        seconds: f32,
        preset: &SpringSpec,
        animated: bool,
    ) -> bool {
        if !animated || seconds > 0.25 {
            *self = Self::at(target);
            return false;
        }
        let displacement = self.value - target;
        if displacement.abs() <= preset.tolerance && self.speed.abs() <= preset.tolerance * 18.0 {
            *self = Self::at(target);
            return false;
        }
        let decay = preset.damping / (2.0 * preset.mass);
        let frequency = (preset.stiffness / preset.mass - decay * decay).sqrt();
        let component = (self.speed + decay * displacement) / frequency;
        let (sin, cos) = (frequency * seconds).sin_cos();
        let wave = displacement * cos + component * sin;
        let envelope = (-decay * seconds).exp();
        self.value = target + envelope * wave;
        self.speed = envelope * (frequency * (component * cos - displacement * sin) - decay * wave);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retarget_keeps_speed_at_the_moment_of_interruption() {
        let mut spring = Spring::at(0.0);
        spring.advance(100.0, 0.035, &RESPONSIVE, true);
        let before = spring;
        spring.advance(0.0, 0.0, &RESPONSIVE, true);
        assert!((spring.value - before.value).abs() < 0.0001);
        assert!((spring.speed - before.speed).abs() < 0.001);
        for _ in 0..120 {
            spring.advance(0.0, 1.0 / 120.0, &RESPONSIVE, true);
        }
        assert_eq!(spring.value, 0.0);
        assert_eq!(spring.speed, 0.0);
    }

    #[test]
    fn refresh_rates_follow_the_same_trajectory() {
        let mut spring60 = Spring::at(0.0);
        let mut spring144 = spring60;
        for _ in 0..5 {
            spring60.advance(100.0, 1.0 / 60.0, &RESPONSIVE, true);
        }
        for _ in 0..12 {
            spring144.advance(100.0, 1.0 / 144.0, &RESPONSIVE, true);
        }
        assert!((spring60.value - spring144.value).abs() < 0.0001);
        assert!(!spring144.advance(40.0, 1.0 / 144.0, &RESPONSIVE, false));
        assert_eq!(spring144.value, 40.0);
        assert_eq!(spring144.speed, 0.0);
    }
}
