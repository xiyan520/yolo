//! Per-surface glass tokens and their 180–420 ms transitions.
//!
//! Each `GlassScene` keeps its own material; a material change is interpolated
//! from the currently rendered tokens instead of jumping. Backgrounds in this
//! native app are static, so analysis only reruns when the material parameters
//! change, not every frame.

use std::cell::RefCell;
use std::time::Instant;

use super::*;
use super::glass::{GlassMaterial, GlassParams, GlassScene};
use super::glass_compute::compute;

pub(super) struct GlassSlot {
    current: GlassMaterial,
    from: GlassMaterial,
    target: GlassMaterial,
    started: Instant,
    active: bool,
}

impl GlassSlot {
    fn new() -> Self {
        let material = GlassMaterial::placeholder();
        Self {
            current: material,
            from: material,
            target: material,
            started: Instant::now(),
            active: false,
        }
    }
}

pub(super) struct GlassEngine {
    slots: [GlassSlot; 3],
    ready: bool,
    last: Option<GlassParams>,
}

impl Default for GlassEngine {
    fn default() -> Self {
        Self {
            slots: [GlassSlot::new(), GlassSlot::new(), GlassSlot::new()],
            ready: false,
            last: None,
        }
    }
}

impl GlassEngine {
    pub(super) fn material(&self, scene: GlassScene) -> GlassMaterial {
        self.slots[scene.index()].current
    }

    /// Returns true while a transition still needs another frame.
    pub(super) fn sync(&mut self, params: &GlassParams, now: Instant, animate: bool) -> bool {
        let changed = self.last.as_ref() != Some(params);
        let mut animating = false;
        for scene in GlassScene::ALL {
            let index = scene.index();
            if changed || !self.ready {
                let target = compute(scene, params);
                let slot = &mut self.slots[index];
                if !self.ready {
                    slot.current = target;
                    slot.from = target;
                    slot.target = target;
                    slot.active = false;
                } else if slot.target != target {
                    slot.from = slot.current;
                    slot.target = target;
                    slot.started = now;
                    slot.active = true;
                }
            }
            let slot = &mut self.slots[index];
            if slot.active {
                if !animate {
                    slot.current = slot.target;
                    slot.active = false;
                } else {
                    let seconds = now.saturating_duration_since(slot.started).as_secs_f32();
                    let duration = (params.transition_ms / 1000.0).max(0.001);
                    let t = (seconds / duration).clamp(0.0, 1.0);
                    if t >= 1.0 {
                        slot.current = slot.target;
                        slot.active = false;
                    } else {
                        let eased = t * t * (3.0 - 2.0 * t);
                        slot.current = GlassMaterial::lerp(slot.from, slot.target, eased);
                    }
                }
            }
            animating |= slot.active;
        }
        self.ready = true;
        self.last = Some(*params);
        animating
    }
}

impl IveApp {
    pub(super) fn glass_material(&self, scene: GlassScene) -> GlassMaterial {
        self.glass.borrow().material(scene)
    }

    /// Recompute targets once per render and keep animating only while a
    /// transition is in flight.
    pub(super) fn sync_glass(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let params = GlassParams::from_config(&self.cfg);
        let animate = motion::on();
        let animating = self.glass.borrow_mut().sync(&params, Instant::now(), animate);
        if animating {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
    }
}

/// Kept here so `IveApp::new` can build the field without importing `glass`.
pub(super) fn engine() -> RefCell<GlassEngine> {
    RefCell::new(GlassEngine::default())
}
