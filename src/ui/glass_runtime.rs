//! Holds backdrop and transition state for each rendered glass component.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::Rgba;

use super::glass::{GlassMaterial, GlassParams, GlassScene};
use super::glass_compute::{compute, resolve};
use super::glass_scene::{Backdrop, Region};
use super::*;

const SAMPLE_INTERVAL: Duration = Duration::from_millis(67);
#[path = "glass_view.rs"]
mod view;

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key(GlassScene, SharedString);

struct Slot {
    displayed: GlassMaterial,
    from: GlassMaterial,
    target: GlassMaterial,
    started: Instant,
    duration: Duration,
    backdrop: Backdrop,
    region: Region,
    measured: Option<Region>,
    parent: Rgba,
    colors: (u32, u32),
    sampled: Instant,
    params: GlassParams,
    seen: u64,
}

impl Slot {
    fn new(
        scene: GlassScene,
        region: Region,
        parent: Rgba,
        params: GlassParams,
        now: Instant,
    ) -> Self {
        let backdrop = Backdrop::sample(scene, region, parent);
        let mat = compute(scene, &backdrop, params);
        Self {
            displayed: mat,
            from: mat,
            target: mat,
            started: now,
            duration: Duration::ZERO,
            backdrop,
            region,
            measured: None,
            parent,
            colors: (SCENE, CANVAS),
            sampled: now,
            params,
            seen: 0,
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    fn update(
        &mut self,
        scene: GlassScene,
        width: f32,
        parent: Rgba,
        params: GlassParams,
        now: Instant,
        animate: bool,
    ) -> bool {
        self.update_with(scene, width, parent, params, (SCENE, CANVAS), now, animate)
    }

    #[allow(clippy::too_many_arguments)]
    fn update_with(
        &mut self,
        scene: GlassScene,
        width: f32,
        parent: Rgba,
        params: GlassParams,
        colors: (u32, u32),
        now: Instant,
        animate: bool,
    ) -> bool {
        let region = self
            .measured
            .unwrap_or_else(|| Region::initial(scene, width));
        let relevant_parent = if scene == GlassScene::Panel {
            parent
        } else {
            self.parent
        };
        let same_flat_surface = scene == GlassScene::Dialog
            || (scene != GlassScene::Scene
                && self.region.y >= super::glass_scene::BAND_HEIGHT
                && region.y >= super::glass_scene::BAND_HEIGHT);
        let palette_changed = self.colors != colors;
        let background_changed =
            (!same_flat_surface && self.region != region) || self.parent != relevant_parent;
        let waiting = background_changed && now.duration_since(self.sampled) < SAMPLE_INTERVAL;
        let sample = (background_changed && !waiting) || palette_changed;
        let settings_changed = self.params != params;
        if sample || settings_changed {
            let old = self.target;
            if sample {
                self.region = region;
                self.parent = relevant_parent;
                self.colors = colors;
                self.backdrop = Backdrop::sample_with(scene, region, relevant_parent, colors);
                self.sampled = now;
            }
            self.params = params;
            let target = compute(scene, &self.backdrop, params);
            if old != target {
                self.from = self.displayed;
                self.target = target;
                self.started = now;
                let large = (old.luminance - target.luminance).abs() >= 0.22;
                let ms = if large {
                    params.transition_ms.clamp(320.0, 420.0)
                } else if params.mode == crate::config::GLASS_CUSTOM {
                    params.transition_ms
                } else {
                    params.transition_ms.clamp(180.0, 280.0)
                };
                self.duration = Duration::from_secs_f32(ms / 1000.0);
            }
        }
        let elapsed = now.duration_since(self.started);
        if !animate || elapsed >= self.duration {
            self.duration = Duration::ZERO;
            // Keep a valid previous polarity when settling, including idle redraws.
            if self.displayed != self.target || sample {
                let mut material = self.target;
                resolve(
                    &mut material,
                    &self.backdrop,
                    Some(self.displayed.text),
                    4.65,
                );
                self.target = material;
                self.displayed = material;
            }
            return waiting;
        }
        let t = elapsed.as_secs_f32() / self.duration.as_secs_f32();
        let ease = t * t * (3.0 - 2.0 * t);
        let mut material = GlassMaterial::appearance_between(self.from, self.target, ease);
        resolve(
            &mut material,
            &self.backdrop,
            Some(self.displayed.text),
            4.65,
        );
        self.displayed = material;
        true
    }
}

pub(super) struct GlassEngine {
    slots: HashMap<Key, Slot>,
    frame: u64,
    width: f32,
    parent: Rgba,
    params: GlassParams,
    now: Instant,
}

impl Default for GlassEngine {
    fn default() -> Self {
        Self {
            slots: HashMap::new(),
            frame: 0,
            width: 1024.0,
            parent: rgb(CANVAS),
            params: GlassParams::from_config(&Config::default()),
            now: Instant::now(),
        }
    }
}

impl GlassEngine {
    fn material(&mut self, key: Key) -> GlassMaterial {
        let scene = key.0;
        let slot = self.slots.entry(key).or_insert_with(|| {
            Slot::new(
                scene,
                Region::initial(scene, self.width),
                self.parent,
                self.params,
                self.now,
            )
        });
        slot.seen = self.frame;
        slot.displayed
    }

    fn update(&mut self, params: GlassParams, width: f32, colors: (u32, u32), now: Instant, animate: bool) -> bool {
        self.params = params;
        self.width = width;
        self.now = now;
        self.frame += 1;
        self.slots.retain(|_, slot| self.frame - slot.seen <= 2);

        // All page cards sit on the same canvas outside the scene band. Use
        // their current composite under controls, including during a transition.
        let reference = Key(GlassScene::Paper, "paper-reference".into());
        self.material(reference.clone());
        let paper = self
            .slots
            .get_mut(&reference)
            .expect("paper reference was inserted");
        let mut animating =
            paper.update_with(GlassScene::Paper, width, rgb(colors.1), params, colors, now, animate);
        self.parent = paper.displayed.fill;
        for (key, slot) in &mut self.slots {
            if *key != reference {
                animating |= slot.update_with(key.0, width, self.parent, params, colors, now, animate);
            }
        }
        animating
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_surfaces_sample_at_most_once_per_interval_and_settle() {
        let now = Instant::now();
        let cfg = GlassParams::from_config(&Config::default());
        let scene = GlassScene::Scene;
        let start = Region::initial(scene, 1200.0);
        let mut slot = Slot::new(scene, start, rgb(CANVAS), cfg, now);
        let moved = Region {
            y: start.y + 40.0,
            ..start
        };
        slot.measured = Some(moved);

        assert!(slot.update(
            scene,
            1200.0,
            rgb(CANVAS),
            cfg,
            now + Duration::from_millis(20),
            true
        ));
        assert_eq!(slot.region, start);
        assert!(slot.update(scene, 1200.0, rgb(CANVAS), cfg, now + SAMPLE_INTERVAL, true));
        assert_eq!(slot.region, moved);
        assert!(slot.duration >= Duration::from_millis(180));
        assert!(!slot.update(
            scene,
            1200.0,
            rgb(CANVAS),
            cfg,
            now + Duration::from_millis(500),
            true
        ));
        assert_eq!(slot.sampled, now + SAMPLE_INTERVAL);
        assert!(slot.displayed.text_contrast >= 4.5);
    }

    #[test]
    fn material_preview_applies_before_the_sampling_interval_without_animating() {
        let now = Instant::now();
        let scene = GlassScene::Scene;
        let region = Region::initial(scene, 1200.0);
        let original = GlassParams::from_config(&Config::default());
        let mut slot = Slot::new(scene, region, rgb(CANVAS), original, now);
        let preview = GlassParams {
            mode: crate::config::GLASS_CUSTOM,
            opacity: 0.97,
            ..original
        };
        assert!(!slot.update(scene, 1200.0, rgb(CANVAS), preview, now, false));
        assert!((slot.displayed.fill.a - 0.97).abs() < 0.001);
        assert_eq!(slot.sampled, now);
        assert!(!slot.update(
            scene,
            1200.0,
            rgb(CANVAS),
            preview,
            now + Duration::from_millis(16),
            true
        ));
        assert!((slot.displayed.fill.a - 0.97).abs() < 0.001);
    }
}

pub(super) fn engine() -> Rc<RefCell<GlassEngine>> {
    Rc::new(RefCell::new(GlassEngine::default()))
}
