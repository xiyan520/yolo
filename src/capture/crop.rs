/// Target `CaptureCrop.CenterCrop`: keep the square inside the surface instead
/// of letting a target near the screen edge move the `BitBlt`/DXGI/WGC crop out
/// of bounds.
pub(super) fn clamp_crop(
    center_x: i32,
    center_y: i32,
    size: usize,
    surface_w: i32,
    surface_h: i32,
) -> (i32, i32) {
    let size = (size as i32).max(32);
    let offset = |center: i32, surface: i32| {
        if surface < size {
            0
        } else {
            (center - size / 2).clamp(0, surface - size)
        }
    };
    (offset(center_x, surface_w), offset(center_y, surface_h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_stays_inside_the_surface() {
        assert_eq!(clamp_crop(0, 0, 320, 1920, 1080), (0, 0));
        assert_eq!(clamp_crop(1920, 1080, 320, 1920, 1080), (1600, 760));
        assert_eq!(clamp_crop(960, 540, 320, 1920, 1080), (800, 380));
        assert_eq!(clamp_crop(10, 10, 320, 100, 100), (0, 0));
    }
}
