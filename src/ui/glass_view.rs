//! Connects component bounds and custom painting to the glass state.
use gpui::{canvas, Corners};

use super::super::glass::Optics;
use super::super::glass_panel::set_control;
use super::super::glass_scene::BAND_HEIGHT;
use super::*;

const NAV: &str = "navigation";

impl IveApp {
    pub(in crate::ui) fn glass_material(
        &self,
        scene: GlassScene,
        id: impl Into<SharedString>,
    ) -> GlassMaterial {
        self.glass.borrow_mut().material(Key(scene, id.into()))
    }

    pub(in crate::ui) fn nav_material(&self) -> GlassMaterial {
        self.glass_material(GlassScene::Scene, NAV)
    }

    pub(in crate::ui) fn glass_geometry(
        &self,
        scene: GlassScene,
        id: impl Into<SharedString>,
    ) -> impl IntoElement {
        self.glass_layer(scene, id.into(), None)
    }

    pub(in crate::ui) fn nav_optics(&self, material: GlassMaterial) -> impl IntoElement {
        self.glass_layer(GlassScene::Scene, NAV.into(), Some(material))
    }

    pub(in crate::ui) fn glass_card_surface(
        &self,
        id: SharedString,
        material: GlassMaterial,
    ) -> impl IntoElement {
        self.glass_layer(GlassScene::Paper, id, Some(material))
    }

    fn glass_layer(
        &self,
        scene: GlassScene,
        id: SharedString,
        material: Option<GlassMaterial>,
    ) -> impl IntoElement {
        let state = self.glass.clone();
        let images = self.glass_images.clone();
        let motion_state = self.motion.clone();
        let colors = (self.scene_color(), self.canvas_color());
        let scroll_mix = (-f32::from(self.scroll().offset().y) / 160.0).clamp(0.0, 1.0);
        let key_id = id.clone();
        let key = Key(scene, id);
        canvas(
            move |bounds, window, _| {
                let width = window.viewport_size().width;
                let region = Region::measured(bounds, width);
                let visible = bounds.intersect(&window.content_mask().bounds);
                if visible.size.width <= px(0.0) || visible.size.height <= px(0.0) {
                    return region;
                }
                let sample = Region::measured(visible, width);
                let mut state = state.borrow_mut();
                if let Some(slot) = state.slots.get_mut(&key) {
                    if slot.measured.replace(sample) != Some(sample)
                        && (scene == GlassScene::Scene
                            || slot.region.y < BAND_HEIGHT
                            || sample.y < BAND_HEIGHT)
                    {
                        window.on_next_frame(|window, _| window.refresh());
                    }
                }
                region
            },
            move |bounds, region, window, _| {
                let Some(mut mat) = material else { return };
                if scene == GlassScene::Paper {
                    let pointer = window.mouse_position();
                    let hovered = {
                        let motion = motion_state.borrow();
                        motion.enabled && motion.mouse_hover && bounds.contains(&pointer)
                    };
                    let mut motion = motion_state.borrow_mut();
                    let aura = motion
                        .advance(
                            SharedString::from(format!("card-aura-{key_id}")),
                            0,
                            0.0,
                            if hovered { 1.0 } else { 0.0 },
                            &super::super::motion_spring::SNAPPY,
                        )
                        .0
                        .clamp(0.0, 1.0);
                    drop(motion);
                    if aura > 0.002 && bounds.size.width > px(40.0) && bounds.size.height > px(40.0) {
                        // Inset past the 24 px rounded-3xl corners so rectangular clip never cuts corners square.
                        let clip = bounds.inset(px(16.0));
                        window.with_content_mask(
                            Some(gpui::ContentMask { bounds: clip }),
                            |window| {
                                for (r, hex, alpha_mul) in [
                                    (96.0, MIST, 0.18),
                                    (56.0, GLINT, 0.12),
                                ] {
                                    let ext = px(r);
                                    let region = Bounds::new(
                                        pointer - gpui::point(ext, ext),
                                        size(ext * 2.0, ext * 2.0),
                                    );
                                    window.paint_quad(
                                        gpui::fill(
                                            region,
                                            Rgba {
                                                a: aura * alpha_mul,
                                                ..rgb(hex)
                                            },
                                        )
                                        .corner_radii(Corners::all(ext)),
                                    );
                                }
                            },
                        );
                    }
                    let rim = Bounds::new(
                        gpui::point(bounds.origin.x + px(24.0), bounds.origin.y + px(1.0)),
                        size((bounds.size.width - px(48.0)).max(px(12.0)), px(1.0)),
                    );
                    window.paint_quad(
                        gpui::fill(
                            rim,
                            Rgba {
                                a: (mat.highlight.a * 0.92).min(0.55),
                                ..rgb(GLINT)
                            },
                        )
                        .corner_radii(Corners::all(px(0.5))),
                    );
                    return;
                }
                if motion_state.borrow().enabled {
                    mat.shadow = (mat.shadow * (1.0 + scroll_mix * 0.18)).min(0.4);
                }
                mat.paint_shadow(
                    bounds.dilate(px(1.0)),
                    bounds.size.height / 2.0 + px(1.0),
                    window,
                );
                if mat.optics.cache_key() != Optics::OFF.cache_key() && mat.fill.a < 0.999 {
                    let mut images = images.borrow_mut();
                    let lens = images.lens(region, mat.optics, colors, window);
                    let corners = Corners::all(bounds.size.height.min(bounds.size.width) / 2.0);
                    if window.paint_image(bounds, corners, lens, 0, false).is_ok() {
                        window.paint_quad(gpui::fill(bounds, mat.fill).corner_radii(corners));
                    }
                } else {
                    images.borrow_mut().clear_lens(window);
                }
                super::super::glass_optics::paint_glint(bounds, mat.highlight, window);
                let mut motion = motion_state.borrow_mut();
                let pointer = window.mouse_position();
                let visible = motion.enabled && motion.mouse_hover && bounds.contains(&pointer);
                if visible { motion.spotlight_target = Some(pointer); }
                let key: SharedString = "nav-spotlight".into();
                let glow = motion.advance(key.clone(), 0, 0.0, if visible { 1.0 } else { 0.0 }, &super::super::motion_spring::SNAPPY).0.clamp(0.0, 1.0);
                if let Some(target) = motion.spotlight_target.filter(|_| glow > 0.001) {
                    let spring = &super::super::motion_spring::RESPONSIVE;
                    let x = f32::from(target.x);
                    let y = f32::from(target.y);
                    let x = motion.advance(key.clone(), 1, x, x, spring).0;
                    let y = motion.advance(key, 2, y, y, spring).0;
                    super::super::motion_navigation::paint_spotlight(bounds, gpui::point(px(x), px(y)), glow, window);
                }
            },
        )
        .absolute()
        .top(px(if scene == GlassScene::Scene { 1.0 } else { 0.0 }))
        .bottom(px(if scene == GlassScene::Scene { 1.0 } else { 0.0 }))
        .left(px(if scene == GlassScene::Scene { 1.0 } else { 0.0 }))
        .right(px(if scene == GlassScene::Scene { 1.0 } else { 0.0 }))
    }

    pub(in crate::ui) fn sync_glass(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let preview = self
            .slider_drag
            .as_ref()
            .filter(|drag| !drag.is_modal && drag.field.starts_with("glass_"))
            .map(|drag| {
                let mut cfg = self.cfg.clone();
                set_control(&mut cfg, drag.field, drag.value.round() as i32);
                cfg
            });
        let mut params = GlassParams::from_config(preview.as_ref().unwrap_or(&self.cfg));
        let transparent = motion::transparency();
        if !transparent {
            params.mode = crate::config::GLASS_SOLID;
        }
        let animate = motion::on() && transparent && preview.is_none();
        let mut state = self.glass.borrow_mut();
        if state.update(
            params,
            f32::from(window.viewport_size().width),
            (self.scene_color(), self.canvas_color()),
            Instant::now(),
            animate,
        ) {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
    }
}
