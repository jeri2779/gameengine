use bevy::camera::Viewport;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{EguiContexts, egui};

use crate::scene_view::SceneCamera;

const PANEL_WIDTH: f32 = 240.0;

#[derive(Resource, Default)]
pub struct EditorState {
    pub scene_rect: Option<egui::Rect>,
}

pub fn show_editor(
    mut contexts: EguiContexts,
    mut state: ResMut<EditorState>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut camera: Single<&mut Camera, With<SceneCamera>>,
) -> Result {
    let context = contexts.ctx_mut()?;
    let mut ui = make_root(context);
    show_menu(&mut ui);
    show_hierarchy(&mut ui);
    show_inspector(&mut ui);
    show_help(&mut ui);
    let scene_rect = ui.available_rect_before_wrap();
    state.scene_rect = Some(scene_rect);
    let scale = context.pixels_per_point();
    let viewport = make_viewport(scene_rect, scale, &window);
    camera.viewport = Some(viewport);
    Ok(())
}

fn make_root(context: &egui::Context) -> egui::Ui {
    let context_copy = context.clone();
    let layer = egui::LayerId::background();
    let rect = context.viewport_rect();
    let builder = egui::UiBuilder::new();
    let builder = builder.layer_id(layer);
    let builder = builder.max_rect(rect);
    let id = egui::Id::new("editor");
    egui::Ui::new(context_copy, id, builder)
}

fn show_menu(ui: &mut egui::Ui) {
    let panel = egui::Panel::top("menu");
    panel.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label("GameEngine");
            ui.separator();
            ui.menu_button("GameObject", |ui| {
                ui.label("Create objects");
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Scene");
        });
    });
}

fn show_hierarchy(ui: &mut egui::Ui) {
    let panel = egui::Panel::left("hierarchy");
    let panel = panel.default_size(PANEL_WIDTH);
    let panel = panel.resizable(true);
    panel.show(ui, |ui| {
        ui.heading("Hierarchy");
        ui.separator();
        ui.label("Untitled Scene");
    });
}

fn show_inspector(ui: &mut egui::Ui) {
    let panel = egui::Panel::right("inspector");
    let panel = panel.default_size(PANEL_WIDTH);
    let panel = panel.resizable(true);
    panel.show(ui, |ui| {
        ui.heading("Inspector");
        ui.separator();
        ui.label("Select an object to edit its Transform.");
    });
}

fn show_help(ui: &mut egui::Ui) {
    let panel = egui::Panel::bottom("help");
    panel.show(ui, |ui| {
        ui.label("Scene | Right drag: orbit | Middle drag: pan | Wheel: zoom");
    });
}

fn make_viewport(rect: egui::Rect, scale: f32, window: &Window) -> Viewport {
    let position = Vec2::new(rect.min.x, rect.min.y);
    let position = position * scale;
    let position = position.as_uvec2();
    let extent = Vec2::new(rect.width(), rect.height());
    let extent = extent * scale;
    let extent = extent.as_uvec2();
    let window_size = UVec2::new(window.physical_width(), window.physical_height());
    let remaining = window_size.saturating_sub(position);
    let extent = extent.min(remaining);
    let extent = extent.max(UVec2::ONE);
    Viewport {
        physical_position: position,
        physical_size: extent,
        ..default()
    }
}
