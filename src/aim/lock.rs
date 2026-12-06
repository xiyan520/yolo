/// 锁定的目标这一帧的几何（缺失帧按自身速度滑行）。
#[derive(Clone, Copy, Debug)]
pub struct LockedTarget {
    pub width: f32,
    pub height: f32,
    /// px/ms，跟踪器给的置信度加权速度。只用于区分静止/移动路径
    /// （滤波框 vs 原始框、死区大小）和诊断；不再生成提前量。
    pub velocity: (f32, f32),
    /// 这一帧检测列表里的下标；滑行帧为 `None`。
    pub index: Option<usize>,
    /// 与身体框配套的头部框中心（图像坐标），部位 4 直接瞄它；横坐标也
    /// 用头框中线，否则侧身时身体框中线会落在头的一侧。没有匹配到头框时
    /// 退回框高百分比公式。
    pub head: Option<(f32, f32)>,
}

impl LockedTarget {
    /// Keep the motion state and extrapolation on the same size-dependent gate.
    fn motion_strength(&self) -> f32 {
        let threshold = (self.height.max(self.width) * 0.0005).clamp(0.025, 0.055);
        let speed = self.velocity.0.hypot(self.velocity.1);
        ((speed - threshold) / threshold).clamp(0.0, 1.0)
    }

    pub fn is_moving(&self) -> bool {
        self.motion_strength() > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_motion_still_selects_the_moving_path_but_jitter_does_not() {
        let target = LockedTarget {
            width: 12.0, height: 35.0,
            velocity: (0.05, 0.0), index: Some(0), head: None,
        };
        assert!(target.is_moving());
        let jitter = LockedTarget { velocity: (0.02, 0.0), ..target };
        assert!(!jitter.is_moving());
    }
}
