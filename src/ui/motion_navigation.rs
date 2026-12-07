//! Layout-driven Liquid Glass navigation capsule, caustic spotlight, and page transitions.
use gpui::{canvas, point, BorderStyle, ContentMask, Corners, Edges, PathBuilder, Pixels, Point, Rgba};

use super::glass::GlassMaterial;
use super::motion_layout::MotionOffset;
use super::motion_spring::{RESPONSIVE, SNAPPY, SOFT};
use super::*;

impl IveApp {
    pub(super) fn nav_tab_geometry(&self, page: Page) -> impl IntoElement {
        let state = self.motion.clone();
        canvas(
            move |bounds, _, _| {
                state.borrow_mut().nav_bounds[page.index()] = Some(bounds);
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn nav_indicator(&self, mat: GlassMaterial) -> impl IntoElement {
        let state = self.motion.clone();
        let images = self.glass_images.clone();
        let index = self.page.index();
        canvas(
            |_, _, _| (),
            move |group, (), window, _| {
                let mut state = state.borrow_mut();
                let Some(target) = state.nav_bounds[index] else {
                    return;
                };
                let target_x = f32::from(target.origin.x - group.origin.x);
                let target_width = f32::from(target.size.width);

                let (x, width, speed) = if state.enabled {
                    let id: SharedString = "nav-indicator".into();
                    let (x, speed) = state.advance(id.clone(), 0, target_x, target_x, &RESPONSIVE);
                    let width = state
                        .advance(id, 1, target_width, target_width, &RESPONSIVE)
                        .0;
                    (x, width, speed)
                } else {
                    (target_x, target_width, 0.0)
                };

                let dist = (x - target_x).abs();
                let travel = (speed.abs() / 850.0).clamp(0.0, 1.0);
                let stretch = (speed.abs() * 0.013).min(11.0);
                let squeeze = (speed.abs() * 0.0026).min(2.4);
                let dark_pill = super::glass_scene::luminance(super::glass_scene::channels(mat.pill)) < 0.35;

                window.with_content_mask(Some(ContentMask { bounds: group }), |window| {
                    // Subtle destination lens pad while flying so target text remains crisp.
                    if dist > 6.0 && state.enabled {
                        let pad = Bounds::new(
                            point(target.origin.x, target.origin.y + px(1.0)),
                            size(target.size.width, (target.size.height - px(2.0)).max(px(12.0))),
                        );
                        let pad_fill = Rgba {
                            a: (0.20 * (1.0 - (dist / 240.0).min(0.6))).clamp(0.10, 0.20),
                            ..mat.pill
                        };
                        window.paint_quad(
                            gpui::fill(pad, pad_fill).corner_radii(Corners::all(pad.size.height / 2.0)),
                        );
                    }

                    let pill = Bounds::new(
                        point(
                            group.origin.x + px(x - stretch * 0.5),
                            target.origin.y + px(squeeze * 0.5),
                        ),
                        size(
                            px((width + stretch).max(16.0)),
                            (target.size.height - px(squeeze)).max(px(14.0)),
                        ),
                    );
                    let radius = pill.size.height / 2.0;

                    // Viscous liquid wake + mint caustic halo while gliding.
                    if travel > 0.02 {
                        let wake = Bounds::new(
                            pill.origin - point(px(speed.signum() * 5.0 * travel), px(1.0)),
                            pill.size + size(px(8.0 * travel), px(2.0)),
                        );
                        window.paint_quad(
                            gpui::fill(
                                wake,
                                Rgba {
                                    a: 0.16 * travel,
                                    ..mat.pill_focus
                                },
                            )
                            .corner_radii(Corners::all(wake.size.height / 2.0)),
                        );
                    }

                    // Soft refractive drop shadow.
                    let shadow = Bounds::new(pill.origin + point(px(0.0), px(2.0)), pill.size);
                    window.paint_quad(
                        gpui::fill(shadow, rgba(0x09_14_18_2E)).corner_radii(Corners::all(radius)),
                    );

                    // Translucent Liquid Glass body + Fresnel rim.
                    let fresnel = if dark_pill {
                        rgba(0xDF_F4_EF_64)
                    } else {
                        rgba(0xFF_FF_FF_99)
                    };
                    window.paint_quad(gpui::PaintQuad {
                        bounds: pill,
                        corner_radii: Corners::all(radius),
                        background: mat.pill.into(),
                        border_widths: Edges::all(px(1.0)),
                        border_color: fresnel.into(),
                        border_style: BorderStyle::Solid,
                    });

                    // Curved optical dome sheen & bottom caustic bounce.
                    let dome = images.borrow_mut().liquid_dome();
                    let _ = window.paint_image(pill, Corners::all(radius), dome, 0, false);

                    // Top crescent specular arc catching overhead light.
                    let inset_r = radius - px(1.2);
                    if inset_r > px(2.0) {
                        let cx_left = pill.origin.x + inset_r + px(1.2);
                        let cx_right = pill.right() - inset_r - px(1.2);
                        let cy = pill.center().y;
                        let pi = std::f32::consts::PI;
                        let arc = |cx: Pixels, a: f32| point(cx + inset_r * a.cos(), cy + inset_r * a.sin());
                        let mut specular = PathBuilder::stroke(px(1.25));
                        specular.move_to(arc(cx_left, 1.12 * pi));
                        for step in 1..=6 {
                            specular.line_to(arc(cx_left, (1.12 + 0.38 * step as f32 / 6.0) * pi));
                        }
                        specular.line_to(arc(cx_right, 1.50 * pi));
                        for step in 1..=6 {
                            specular.line_to(arc(cx_right, (1.50 + 0.38 * step as f32 / 6.0) * pi));
                        }
                        if let Ok(path) = specular.build() {
                            window.paint_path(
                                path,
                                if dark_pill {
                                    rgba(0xFF_FF_FF_70)
                                } else {
                                    rgba(0xFF_FF_FF_B8)
                                },
                            );
                        }
                    }

                    // Luminous liquid-mint focus indicator anchored at bottom edge.
                    let bar_w = (pill.size.width * 0.34 + px(stretch * 0.4)).clamp(px(14.0), px(34.0));
                    let glow_bar = Bounds::new(
                        point(pill.center().x - (bar_w + px(6.0)) * 0.5, pill.bottom() - px(4.5)),
                        size(bar_w + px(6.0), px(4.0)),
                    );
                    window.paint_quad(
                        gpui::fill(glow_bar, Rgba { a: 0.28, ..mat.pill_focus })
                            .corner_radii(Corners::all(px(2.0))),
                    );
                    let bar = Bounds::new(
                        point(pill.center().x - bar_w * 0.5, pill.bottom() - px(3.5)),
                        size(bar_w, px(2.0)),
                    );
                    window.paint_quad(
                        gpui::fill(bar, mat.pill_focus).corner_radii(Corners::all(px(1.0))),
                    );
                });
            },
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn header_transition(&self, content: Div) -> impl IntoElement {
        let state = self.motion.clone();
        MotionOffset::new(content, move |_, _| {
            let mut state = state.borrow_mut();
            let x = if state.enabled {
                state.advance("header-slide".into(), 0, 0.0, 0.0, &SNAPPY).0
            } else {
                0.0
            };
            point(px(x), px(0.0))
        })
    }

    pub(super) fn page_transition(&self, content: gpui::AnyElement) -> impl IntoElement {
        let state = self.motion.clone();
        MotionOffset::new(content, move |_, _| {
            let mut state = state.borrow_mut();
            let x = if state.enabled {
                state.advance("page-slide".into(), 0, 0.0, 0.0, &RESPONSIVE).0
            } else {
                0.0
            };
            point(px(x), px(0.0))
        })
    }

    pub(super) fn page_reveal_veil(&self) -> impl IntoElement {
        let state = self.motion.clone();
        let canvas_hex = self.canvas_color();
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let mut state = state.borrow_mut();
                if !state.enabled {
                    return;
                }
                let veil = state
                    .advance("page-reveal".into(), 0, 0.0, 0.0, &SOFT)
                    .0
                    .clamp(0.0, 1.0);
                if veil <= 0.004 {
                    return;
                }
                window.paint_quad(gpui::fill(
                    bounds,
                    Rgba {
                        a: veil * 0.16,
                        ..rgb(canvas_hex)
                    },
                ));
            },
        )
        .absolute()
        .inset_0()
    }
}

pub(super) fn paint_spotlight(
    bounds: Bounds<Pixels>,
    point: Point<Pixels>,
    opacity: f32,
    window: &mut Window,
) {
    if opacity <= 0.001 {
        return;
    }
    let clip = Bounds::new(
        gpui::point(bounds.left() + px(14.0), bounds.top() + px(2.0)),
        size(
            (bounds.size.width - px(28.0)).max(px(1.0)),
            bounds.size.height - px(4.0),
        ),
    );
    window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
        for (radius, color_hex, alpha_mul) in [
            (60.0, MIST, 0.032),
            (40.0, 0x9B_D0_C6, 0.042),
            (24.0, MIST, 0.048),
            (12.0, GLINT, 0.055),
        ] {
            let extent = px(radius);
            let region = Bounds::new(
                point - gpui::point(extent, extent),
                size(extent * 2.0, extent * 2.0),
            );
            window.paint_quad(
                gpui::fill(
                    region,
                    Rgba {
                        a: opacity * alpha_mul,
                        ..rgb(color_hex)
                    },
                )
                .corner_radii(Corners::all(extent)),
            );
        }
    });
}
