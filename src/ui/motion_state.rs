//! Window-scoped animation state. Work is requested only while motion is active.
use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{FocusHandle, Pixels, Point};

use super::motion_spring::{Spring, SpringSpec};
use super::motion_trace::FrameTrace;
use super::*;

struct Channel {
    spring: Spring,
    seen: u64,
}

pub(super) struct ModelRow {
    pub bounds: Bounds<Pixels>,
    pub revision: u64,
    pub seen: u64,
    pub visible: bool,
    pub delay_until: Option<Instant>,
}

pub(super) struct MotionState {
    channels: HashMap<(SharedString, u8), Channel>,
    presses: HashMap<SharedString, (u64, Option<Instant>)>,
    pub frame: u64,
    pub now: Instant,
    epoch: Instant,
    pub enabled: bool,
    requested: bool,
    seconds: f32,
    trace: FrameTrace,
    pub nav_bounds: [Option<Bounds<Pixels>>; 8],
    pub modal_bounds: Option<Bounds<Pixels>>,
    pub modal_origin: Option<Point<Pixels>>,
    pub modal_return: Option<FocusHandle>,
    pub mouse_hover: bool,
    pointer_pending: bool,
    pointer_zone: bool,
    pub primary_bounds: Option<Bounds<Pixels>>,
    pub spotlight_target: Option<Point<Pixels>>,
    pub row_ids: Vec<String>,
    pub list_revision: u64,
    pub list_changed_at: Option<Instant>,
    pub rows: HashMap<String, ModelRow>,
    pub removed_rows: Vec<(Bounds<Pixels>, Instant)>,
    pub success_at: Option<Instant>,
    pub page_index: usize,
    pub page_dir: f32,
}

impl Default for MotionState {
    fn default() -> Self {
        Self {
            channels: HashMap::new(),
            presses: HashMap::new(),
            frame: 0,
            now: Instant::now(),
            epoch: Instant::now(),
            enabled: false,
            requested: false,
            seconds: 0.0,
            trace: FrameTrace::from_env(),
            nav_bounds: [None; 8],
            modal_bounds: None,
            modal_origin: None,
            modal_return: None,
            mouse_hover: false,
            pointer_pending: false,
            pointer_zone: false,
            primary_bounds: None,
            spotlight_target: None,
            row_ids: Vec::new(),
            list_revision: 0,
            list_changed_at: None,
            rows: HashMap::new(),
            removed_rows: Vec::new(),
            success_at: None,
            page_index: 0,
            page_dir: 1.0,
        }
    }
}

impl MotionState {
    pub fn begin(&mut self, window: &Window) {
        let now = Instant::now();
        self.trace.begin(now, self.requested);
        self.seconds = now.duration_since(self.now).as_secs_f32();
        self.now = now;
        self.enabled = motion::on() && window.is_window_active();
        if !window.is_window_active() {
            self.presses.clear();
            self.mouse_hover = false;
        }
        self.requested = false;
        self.pointer_pending = false;
        self.frame += 1;
        self.nav_bounds.fill(None);
        self.primary_bounds = None;
        let frame = self.frame;
        self.channels.retain(|_, channel| frame - channel.seen <= 3);
        self.presses.retain(|_, entry| frame - entry.0 <= 3);
        self.rows.retain(|_, entry| frame - entry.seen <= 3);
        self.removed_rows
            .retain(|(_, at)| now.duration_since(*at).as_millis() < u128::from(motion::REVEAL_MS));
    }

    pub fn advance(
        &mut self,
        id: SharedString,
        channel: u8,
        initial: f32,
        target: f32,
        spec: &SpringSpec,
    ) -> (f32, f32) {
        let entry = self.channels.entry((id, channel)).or_insert(Channel {
            spring: Spring::at(initial),
            seen: 0,
        });
        if entry.seen == self.frame {
            return (entry.spring.value, entry.spring.speed);
        }
        let seconds = if self.seconds > 0.25 {
            1.0 / 60.0
        } else {
            self.seconds
        };
        entry.seen = self.frame;
        let active = entry.spring.advance(target, seconds, spec, self.enabled);
        let value = (entry.spring.value, entry.spring.speed);
        if active {
            self.request();
        }
        value
    }

    pub fn pointer(&mut self, capable: bool, position: Point<Pixels>) -> bool {
        let in_zone = capable
            && (position.y <= px(74.0)
                || self
                    .primary_bounds
                    .is_some_and(|bounds| bounds.contains(&position)));
        let need_frame = in_zone || self.pointer_zone;
        self.pointer_zone = in_zone;
        self.mouse_hover = capable;
        if !self.enabled || self.pointer_pending || !need_frame {
            return false;
        }
        self.pointer_pending = true;
        true
    }

    pub fn request(&mut self) {
        self.requested |= self.enabled;
    }

    pub fn finish_paint(&mut self, window: &Window) {
        self.trace.paint(Instant::now(), self.requested);
        if self.requested {
            window.request_animation_frame();
        }
    }

    pub fn snap(&mut self, id: SharedString, channel: u8, value: f32) {
        self.channels.insert(
            (id, channel),
            Channel {
                spring: Spring::at(value),
                seen: self.frame,
            },
        );
    }

    pub fn shift(&mut self, id: SharedString, channel: u8, offset: f32) {
        let entry = self.channels.entry((id, channel)).or_insert(Channel {
            spring: Spring::at(0.0),
            seen: 0,
        });
        entry.spring.value += offset;
    }

    pub fn press(&mut self, id: SharedString, until: Option<Instant>) {
        self.presses.insert(id, (self.frame, until));
    }

    pub fn release(&mut self, id: &SharedString) {
        if let Some(entry) = self.presses.get_mut(id) {
            entry.1 = Some(Instant::now() + Duration::from_millis(motion::PRESS_MS / 3));
        }
    }

    pub fn pressed(&mut self, id: &SharedString) -> bool {
        if let Some((frame, until)) = self.presses.get_mut(id) {
            *frame = self.frame;
            return self.enabled && until.is_none_or(|until| self.now < until);
        }
        false
    }

    pub fn presence(&mut self, id: SharedString, open: bool, spec: &SpringSpec) -> f32 {
        let target = if open { 1.0 } else { 0.0 };
        let p = self.advance(id, 0, 0.0, target, spec).0.clamp(0.0, 1.0);
        if open {
            p.max(0.02)
        } else {
            p
        }
    }

    pub fn animation_phase(&self, period_ms: f32) -> f32 {
        (self.now.duration_since(self.epoch).as_secs_f32() * 1000.0 / period_ms).fract()
    }

    pub fn success(&mut self) {
        self.success_at = Some(Instant::now());
    }

    pub fn success_mix(&mut self) -> f32 {
        let Some(start) = self.success_at else {
            return 0.0;
        };
        let duration = Duration::from_millis(motion::REVEAL_MS);
        let elapsed = self.now.saturating_duration_since(start);
        if !self.enabled || elapsed >= duration {
            return 0.0;
        }
        self.request();
        1.0 - elapsed.as_secs_f32() / duration.as_secs_f32()
    }

    pub fn switch_page(&mut self, next_index: usize) {
        let dir = if next_index >= self.page_index { 1.0 } else { -1.0 };
        self.page_index = next_index;
        self.page_dir = dir;
        if self.enabled {
            self.snap("page-slide".into(), 0, dir * 22.0);
            self.snap("header-slide".into(), 0, dir * 10.0);
            self.snap("page-reveal".into(), 0, 1.0);
            self.request();
        }
    }
}
