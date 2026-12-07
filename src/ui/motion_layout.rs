//! Moves a child at prepaint time, so hit testing follows its painted position.
use gpui::{
    AnyElement, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels, Point,
};

use std::time::Duration;

use super::motion_spring::{RESPONSIVE, SMOOTH};
use super::motion_state::ModelRow;
use super::*;

pub(super) struct MotionOffset<F> {
    content: AnyElement,
    offset: Option<F>,
}

impl<F> MotionOffset<F>
where
    F: FnOnce(Bounds<Pixels>, &mut Window) -> Point<Pixels> + 'static,
{
    pub fn new(content: impl IntoElement, offset: F) -> Self {
        Self {
            content: content.into_any_element(),
            offset: Some(offset),
        }
    }
}

impl<F> IntoElement for MotionOffset<F>
where
    F: FnOnce(Bounds<Pixels>, &mut Window) -> Point<Pixels> + 'static,
{
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl<F> Element for MotionOffset<F>
where
    F: FnOnce(Bounds<Pixels>, &mut Window) -> Point<Pixels> + 'static,
{
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.content.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let offset = self.offset.take().expect("offset before prepaint")(bounds, window);
        window.with_element_offset(offset, |window| self.content.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.content.paint(window, cx);
    }
}

impl IveApp {
    pub(super) fn mark_model_order(&self, ids: impl Iterator<Item = String>) {
        let mut state = self.motion.borrow_mut();
        let ids: Vec<_> = ids.collect();
        if state.row_ids == ids {
            return;
        }
        let now = state.now;
        state.list_changed_at = Some(now);
        if state.enabled {
            let retained: std::collections::HashSet<_> = ids.iter().map(String::as_str).collect();
            let removed: Vec<_> = state
                .rows
                .iter()
                .filter(|(id, row)| row.visible && !retained.contains(id.as_str()))
                .take(8)
                .map(|(_, row)| (row.bounds, now))
                .collect();
            state.removed_rows.extend(removed);
            if state.removed_rows.len() > 16 {
                let extra = state.removed_rows.len() - 16;
                state.removed_rows.drain(..extra);
            }
        }
        state.row_ids = ids;
        state.list_revision += 1;
    }

    pub(super) fn model_row_motion(&self, id: String, index: usize, row: Div) -> impl IntoElement {
        let state = self.motion.clone();
        MotionOffset::new(row, move |bounds, window| {
            let mut state = state.borrow_mut();
            let frame = state.frame;
            let revision = state.list_revision;
            let visible = super::motion_controls::visible(bounds, window);
            let previous = state.rows.remove(&id);
            let recently_changed = state
                .list_changed_at
                .filter(|t| state.now.duration_since(*t).as_millis() < 110);
            let key: SharedString = format!("model-row-{id}").into();
            let mut delay_until = previous.as_ref().and_then(|row| row.delay_until);
            if state.enabled && visible {
                if let Some(changed) = recently_changed {
                    match &previous {
                        Some(row)
                            if row.revision != revision && row.visible && frame - row.seen <= 2 =>
                        {
                            state.shift(
                                key.clone(),
                                0,
                                f32::from(row.bounds.top() - bounds.top()).clamp(-64.0, 64.0),
                            );
                        }
                        None => {
                            state.snap(key.clone(), 0, 8.0);
                            delay_until =
                                Some(changed + Duration::from_millis(index.min(4) as u64 * 24));
                        }
                        _ => {}
                    }
                }
            }
            let offset =
                if visible && state.enabled && delay_until.is_some_and(|until| state.now < until) {
                    state.request();
                    8.0
                } else if visible {
                    state.advance(key, 0, 0.0, 0.0, &RESPONSIVE).0
                } else {
                    0.0
                };
            state.rows.insert(
                id,
                ModelRow {
                    bounds,
                    revision,
                    seen: frame,
                    visible,
                    delay_until,
                },
            );
            gpui::point(px(0.0), px(offset))
        })
    }

    pub(super) fn model_rows_exit(&self) -> impl IntoElement {
        let state = self.motion.clone();
        gpui::canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                let mut state = state.borrow_mut();
                if !state.enabled || state.removed_rows.is_empty() {
                    return;
                }
                let now = state.now;
                for (bounds, started) in &state.removed_rows {
                    let progress = (now.duration_since(*started).as_secs_f32()
                        / (motion::REVEAL_MS as f32 / 1000.0))
                        .clamp(0.0, 1.0);
                    window.paint_quad(
                        gpui::fill(
                            *bounds,
                            gpui::Rgba {
                                a: (1.0 - progress) * 0.19,
                                ..rgb(ACCENT_SOFT)
                            },
                        )
                        .corner_radii(gpui::Corners::all(px(24.0))),
                    );
                }
                state.request();
            },
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn modal_offset(&self, card: impl IntoElement, phase: f32) -> impl IntoElement {
        let state = self.motion.clone();
        MotionOffset::new(card, move |bounds, _| {
            let mut state = state.borrow_mut();
            state.modal_bounds = Some(bounds);
            modal_shift(bounds, state.modal_origin, phase)
        })
    }

    pub(super) fn modal_exit_surface(&self, phase: f32) -> impl IntoElement {
        let (bounds, origin) = {
            let state = self.motion.borrow();
            (state.modal_bounds, state.modal_origin)
        };
        gpui::canvas(
            |_, _, _| (),
            move |screen, (), window, _| {
                let alpha = (phase * 0.82).clamp(0.0, 0.82);
                window.paint_quad(gpui::fill(
                    screen,
                    gpui::Rgba {
                        a: alpha,
                        ..rgb(0x05070B)
                    },
                ));
                if let Some(bounds) = bounds {
                    let translated = Bounds::new(
                        bounds.origin + modal_shift(bounds, origin, phase),
                        bounds.size,
                    );
                    let fill = gpui::Rgba {
                        a: phase * 0.72,
                        ..rgb(PANEL)
                    };
                    window.paint_quad(
                        gpui::fill(translated, fill).corner_radii(gpui::Corners::all(px(24.0))),
                    );
                }
            },
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn menu_motion(&self, key: SharedString, open: bool) -> f32 {
        self.motion.borrow_mut().presence(key, open, &SMOOTH)
    }
}

fn modal_shift(bounds: Bounds<Pixels>, origin: Option<Point<Pixels>>, phase: f32) -> Point<Pixels> {
    let delta = origin
        .map(|origin| origin - bounds.center())
        .unwrap_or(gpui::point(px(0.0), px(10.0)));
    let rest = 1.0 - phase;
    gpui::point(
        delta.x.clamp(px(-14.0), px(14.0)) * rest,
        delta.y.clamp(px(-16.0), px(16.0)) * rest,
    )
}
