use super::super::glass_scene::Region;
use super::*;

fn sample(f: impl Fn(f32, f32) -> Color) -> Backdrop {
    Backdrop::from_region(
        Region {
            x: 0.0,
            y: 0.0,
            w: 120.0,
            h: 60.0,
            viewport_width: 120.0,
        },
        f,
    )
}

fn assert_contrast(bg: &Backdrop, mat: &GlassMaterial) {
    assert!(worst(bg, channels(mat.text), mat.fill, mat.fill_hover) >= 4.5);
    assert!(worst(bg, channels(mat.icon), mat.fill, mat.fill_hover) >= 3.0);
    assert!(worst(bg, channels(mat.focus), mat.fill, mat.fill_hover) >= 3.0);
    assert!(contrast(channels(mat.pill_text), channels(mat.pill)) >= 4.5);
    assert!(contrast(channels(mat.pill_focus), channels(mat.pill)) >= 3.0);
}

#[test]
fn all_modes_keep_contrast_on_light_dark_gradient_color_image_and_mixed_backgrounds() {
    let image = image::RgbImage::from_fn(121, 61, |x, y| {
        let color = if (x / 20 + y / 10) % 2 == 0 {
            [255, 240, 20]
        } else {
            [24, 32, 100]
        };
        image::Rgb(color)
    });
    let backgrounds = [
        sample(|_, _| color(CANVAS)),
        sample(|_, _| color(SCENE)),
        sample(|_, y| mix(color(SCENE), color(CANVAS), y / 60.0)),
        sample(|_, _| color(0xFF2068)),
        sample(|x, y| {
            image
                .get_pixel(x.round() as u32, y.round() as u32)
                .0
                .map(|v| f32::from(v) / 255.0)
        }),
        sample(|x, _| color(if x < 60.0 { 0x010101 } else { 0xFAFAFA })),
    ];
    for mode in crate::config::GLASS_AUTO..=crate::config::GLASS_CUSTOM {
        let params = GlassParams::from_config(&Config {
            glass_mode: mode,
            glass_opacity: 10,
            glass_tint: 100,
            ..Config::default()
        });
        for bg in &backgrounds {
            let mat = compute(GlassScene::Scene, bg, params);
            assert_contrast(bg, &mat);
            assert!((0.10..=1.0).contains(&mat.fill.a));
        }
    }
}

#[test]
fn foreground_stays_legible_at_each_interpolated_frame() {
    let params = GlassParams::from_config(&Config::default());
    let light = sample(|_, _| color(CANVAS));
    let dark = sample(|_, _| color(SCENE));
    let light_mat = compute(GlassScene::Scene, &light, params);
    let dark_mat = compute(GlassScene::Scene, &dark, params);
    let mut previous = light_mat.text;
    assert!(luminance(channels(light_mat.text)) < 0.2);
    assert!(luminance(channels(dark_mat.text)) > 0.6);

    for frame in 0..=60 {
        let t = frame as f32 / 60.0;
        let bg = sample(|_, _| mix(color(CANVAS), color(SCENE), t));
        let mut shown = GlassMaterial::appearance_between(light_mat, dark_mat, t);
        resolve(&mut shown, &bg, Some(previous), 4.65);
        assert_contrast(&bg, &shown);
        previous = shown.text;
    }
    assert!(luminance(channels(previous)) > 0.6);
}

#[test]
fn stable_polarity_survives_small_brightness_changes() {
    let params = GlassParams::from_config(&Config::default());
    let mut previous = rgb(INK);
    for value in [0.57, 0.59, 0.56, 0.59, 0.55, 0.57] {
        let bg = sample(|_, _| [value; 3]);
        let mut mat = compute(GlassScene::Scene, &bg, params);
        resolve(&mut mat, &bg, Some(previous), 4.65);
        assert_contrast(&bg, &mat);
        assert_eq!(mat.text, previous);
        previous = mat.text;
    }
}

#[test]
fn nested_panel_uses_current_card_composite() {
    let region = Region::initial(GlassScene::Panel, 1200.0);
    let card = Rgba {
        r: 0.3,
        g: 0.4,
        b: 0.5,
        a: 0.6,
    };
    let parent = Backdrop::sample(GlassScene::Panel, region, card);
    assert_eq!(parent.body[0], surface(color(CANVAS), card));
    assert_ne!(parent.body[0], color(CANVAS));
}

#[test]
fn navigation_sample_uses_the_actual_covered_region() {
    let top = Region::initial(GlassScene::Scene, 1200.0);
    let bottom = Region {
        y: top.y + 42.0,
        ..top
    };
    let a = Stats::measure(&Backdrop::sample(GlassScene::Scene, top, rgb(CANVAS)));
    let b = Stats::measure(&Backdrop::sample(GlassScene::Scene, bottom, rgb(CANVAS)));
    assert!(b.mean > a.mean + 0.15);
}
