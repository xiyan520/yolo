use super::*;

/// 一帧的像素误差 → 鼠标 counts。与目标 `AimEngine.ProcessFrame` 完全一致：
///
/// ```text
/// move = error * ConvergeRatio     // 每帧固定比例，没有任何自适应/追赶
/// ```
///
/// 端口之前加过自适应增益、`catch_up`、慢帧补偿。它们在真实灵敏度高于
/// “1 count ≈ 1 采集像素”时会逐帧把有效增益推过 1：准星冲过目标后误差
/// 反向变大，`catch_up` 又把“反向变大”当成上一帧没拉够继续加力，形成
/// 左右 ±20–40 px 的摆动。参考实现没有这层，所以这里整体删掉，只保留
/// 静止靶的死区阻尼（它是衰减，不会把闭环增益推过 1）。
#[derive(Clone, Copy)]
pub(crate) struct AimCorrection {
    pub delta: (f32, f32),
    pub moving: bool,
}

pub(crate) fn screen_delta(
    cfg: &Config,
    img_size: usize,
    capture_size: usize,
    correction: AimCorrection,
) -> (f32, f32) {
    let to_screen = capture_size as f32 / img_size as f32;
    // 死区只压静止靶的框抖动；移动靶只保留 1 px 数值下限。
    let deadzone = if correction.moving {
        1.0
    } else {
        cfg.aim_deadzone.clamp(0, 32) as f32
    };
    let ratio = crate::aim::edge::converge_ratio(cfg.speed_level()) as f32;
    let axis = |delta: f32| {
        let screen = delta * to_screen;
        screen * damp_aim(screen.abs(), deadzone) * ratio
    };
    (axis(correction.delta.0), axis(correction.delta.1))
}

#[cfg(test)]
mod tests;
