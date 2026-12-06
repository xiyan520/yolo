/// State of every virtual key this frame.
///
/// The hotkey capture diffs two snapshots instead of using
/// `GetAsyncKeyState`'s low bit: that bit is cleared by *any* call for the same
/// key, and the aiming loop polls every bound hotkey each frame — so the bit was
/// almost always gone by the time the scanner looked. Snapshotting uses the high
/// bit, which nothing clears.
pub fn snapshot_keys() -> [bool; 256] {
    let mut out = [false; 256];
    for vk in 1..=255usize {
        out[vk] = key_down(vk as i32);
    }
    out
}

/// Human-readable name for a virtual-key code (only the keys people bind).
pub fn vk_name(vk: i32) -> String {
    match vk {
        -1 | 0 => "未设置".to_string(),
        1 => "鼠标左键".to_string(),
        2 => "鼠标右键".to_string(),
        3 => "中键".to_string(),
        4 => "鼠标侧键1".to_string(),
        5 => "鼠标侧键2".to_string(),
        8 => "Backspace".to_string(),
        9 => "Tab".to_string(),
        13 => "Enter".to_string(),
        16 => "Shift".to_string(),
        17 => "Ctrl".to_string(),
        18 => "Alt".to_string(),
        19 => "Pause".to_string(),
        20 => "CapsLock".to_string(),
        27 => "Esc".to_string(),
        32 => "Space".to_string(),
        33 => "PageUp".to_string(),
        34 => "PageDown".to_string(),
        35 => "End".to_string(),
        36 => "Home".to_string(),
        37 => "←".to_string(),
        38 => "↑".to_string(),
        39 => "→".to_string(),
        40 => "↓".to_string(),
        45 => "Insert".to_string(),
        46 => "Delete".to_string(),
        48..=57 => format!("{}", vk - 48),
        65..=90 => format!("{}", (b'A' + (vk - 65) as u8) as char),
        96..=105 => format!("小键盘{}", vk - 96),
        112..=123 => format!("F{}", vk - 111),
        160 => "左Shift".to_string(),
        161 => "右Shift".to_string(),
        162 => "左Ctrl".to_string(),
        163 => "右Ctrl".to_string(),
        164 => "左Alt".to_string(),
        165 => "右Alt".to_string(),
        186..=192 | 219..=222 => format!("符号键 {}", vk),
        _ => format!("VK {}", vk),
    }
}

/// Current cursor position, used only by the diagnostic swallow counter.
pub(super) fn cursor_pos() -> Option<(i32, i32)> {
    let mut point = windows::Win32::Foundation::POINT::default();
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut point)
            .ok()
            .map(|_| (point.x, point.y))
    }
}

/// `GetAsyncKeyState` wrapper matching `App.IsKeyDown`.
pub fn key_down(vk: i32) -> bool {
    if vk <= 0 {
        return false;
    }
    unsafe {
        (windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk) as u16 & 0x8000) != 0
    }
}
