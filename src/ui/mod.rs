//! GPUI front-end: model library, inference / parameter settings and live engine
//! status.
//!
//! Layout: a floating glass navigation capsule over a deep-sea scene band, then
//! solid paper cards on `#F3F2ED`. Tokens live in [`theme`]; state in [`app`].

use gpui::prelude::*;
use gpui::{
    div, px, rgb, rgba, size, App, Application, Bounds, ClickEvent, Context, Div, FontWeight,
    SharedString, Window, WindowBounds, WindowOptions,
};
use std::sync::Arc;

use crate::config::Config;
use crate::engine::{CaptureSlot, Shared};
use crate::models::{ModelEntry, ModelStore, PRESETS};

mod actions_library;
mod actions_model;
mod actions_text;
mod actions_tune;
mod app;
mod cards;
mod chrome;
mod controls;
mod dialogs;
mod dropdown;
mod dropdown_keys;
mod entry;
mod footer;
mod glass;
mod glass_compute;
mod glass_optics;
mod glass_panel;
mod glass_runtime;
mod glass_scene;
mod jobs;
mod model_modal;
mod motion;
mod motion_controls;
mod motion_layout;
mod motion_navigation;
mod motion_spring;
mod motion_state;
mod motion_trace;
mod model_modal_view;
mod page;
mod pages_aim;
mod pages_capture;
mod pages_classes;
mod pages_combat;
mod pages_home;
mod pages_inference_hero;
mod pages_input;
mod pages_logs;
mod pages_models;
mod pages_models_card;
mod pages_models_hero;
mod pages_overlay;
mod pages_hotkeys;
mod select;
mod slider;
mod slider_actions;
mod slider_spec;
mod text_field;
mod theme;
mod widgets;

pub(super) use app::IveApp;
pub(super) use jobs::{with_store, Pending};
pub(super) use page::{ClassBatch, JobResult, LogFilter, ModelFilter, Page};
use slider_spec::SliderSpec;
pub(super) use theme::*;

pub use entry::run;
