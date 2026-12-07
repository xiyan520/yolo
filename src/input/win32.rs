use super::*;

pub(super) fn send(input: INPUT) {
    unsafe {
        SendInput(&[input], size_of::<INPUT>() as i32);
    }
}

/// `mouse_event` — what the original uses for its Win32 backend (`App.MoveMouse`).
///
/// Both this and `SendInput` end up in `NtUserSendInput`, but `mouse_event` is a
/// *different user32 export*: anti-cheat hooks that filter `SendInput` (the usual
/// target, because it is the documented API) never see these calls. That is why
/// `myclass` line 7061 calls `App.MoveMouse` rather than anything newer.
/// 注入标记：`dwExtraInfo` 为 0 是通用注入器特征，硬件驱动通常带自己的标记。
/// 每次进程启动随机一个，不落盘。
fn extra_info() -> usize {
    static TAG: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *TAG.get_or_init(|| rand::random::<u32>() as usize | 1)
}

pub(super) fn mouse_event_move(dx: i32, dy: i32) {
    unsafe {
        windows::Win32::UI::Input::KeyboardAndMouse::mouse_event(
            MOUSEEVENTF_MOVE,
            dx,
            dy,
            0,
            extra_info(),
        );
    }
}

/// How the Win32 backend injects movement.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Win32Output {
    /// `mouse_event` — matches the original, survives `SendInput` hooks.
    MouseEvent,
    /// `SendInput` — the modern API, easier to detect.
    SendInput,
}

impl Win32Output {
    pub fn from_raw(value: i32) -> Self {
        match value {
            1 => Self::SendInput,
            _ => Self::MouseEvent,
        }
    }

}

pub(super) fn mouse_input(dx: i32, dy: i32, flags: MOUSE_EVENT_FLAGS) {
    send(INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: extra_info(),
            },
        },
    });
}

/// 单段最大像素（与 Aster `SmoothStepPx = 6` 一致）。
const SMOOTH_STEP_PX: i32 = 6;
/// 一帧最多拆几段（与 Aster `MaxSplitSteps = 6` 一致）。
const MAX_SPLIT_STEPS: i32 = 6;

/// 需要拆成几段发送：6 px 以内一段，其余按 6 px/段、最多 6 段。
/// 段数带 ±1 抖动：固定分段数是可匹配的时序指纹。
pub(super) fn split_steps(dx: i32, dy: i32) -> i32 {
    let x = dx.abs();
    let y = dy.abs();
    if x <= SMOOTH_STEP_PX && y <= SMOOTH_STEP_PX {
        return 1;
    }
    let steps = (x + SMOOTH_STEP_PX - 1) / SMOOTH_STEP_PX;
    let steps_y = (y + SMOOTH_STEP_PX - 1) / SMOOTH_STEP_PX;
    let jitter = (rand::random::<u32>() % 3) as i32 - 1;
    (steps.max(steps_y) + jitter).clamp(1, MAX_SPLIT_STEPS)
}
