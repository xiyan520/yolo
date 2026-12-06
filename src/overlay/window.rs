use super::*;

pub(super) fn dash_visible(dash: i32, position: i32) -> bool {
    match dash {
        1 => position.rem_euclid(10) < 5,
        2 => position.rem_euclid(4) < 2,
        _ => true,
    }
}

/// Tiny 3x5 bitmap font: digits plus `m` (the only letters a distance label
/// needs). Each row uses the low three bits.
pub(super) fn glyph(ch: char) -> [u8; 5] {
    match ch {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b001, 0b001, 0b001],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        'm' => [0b101, 0b111, 0b101, 0b101, 0b101],
        _ => [0, 0, 0, 0, 0],
    }
}

/// Drains any pending window messages so the overlay thread stays responsive
/// (the loop never blocks on `GetMessage`).
pub fn pump() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Converts `#RRGGBB` (as stored in the configuration) into `0xRRGGBB`.
pub fn parse_color(text: &str) -> u32 {
    let trimmed = text.trim().trim_start_matches('#');
    u32::from_str_radix(trimmed, 16).unwrap_or(0xFF00FF)
}
