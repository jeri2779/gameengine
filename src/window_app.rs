use bevy::prelude::*;
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use transform_gizmo_bevy::TransformGizmoPlugin;

use crate::{editor_ui, scene_data, scene_file, scene_view};

pub fn run_editor() {
    let mut app = App::new();
    let window = Window {
        title: "GameEngine".to_owned(),
        resolution: (1280, 800).into(),
        ..default()
    };
    let window_plugin = WindowPlugin {
        primary_window: Some(window),
        close_when_requested: false,
        ..default()
    };
    let plugins = DefaultPlugins.set(window_plugin);
    app.add_plugins(plugins);
    let egui_plugin = EguiPlugin::default();
    app.add_plugins(egui_plugin);
    app.add_plugins(TransformGizmoPlugin);
    app.add_plugins(MeshPickingPlugin);
    app.init_resource::<editor_ui::EditorState>();
    app.init_resource::<scene_view::OrbitView>();
    app.init_resource::<scene_data::ObjectDrag>();
    app.init_resource::<scene_file::SceneFiles>();
    app.add_systems(Startup, scene_view::setup_scene);
    let file_systems = (
        editor_ui::show_editor,
        scene_file::update_files,
        scene_file::update_title,
    );
    let file_systems = file_systems.chain();
    app.add_systems(EguiPrimaryContextPass, file_systems);
    app.add_systems(Update, scene_file::read_close);
    app.add_systems(Update, scene_view::draw_grid);
    app.add_systems(Update, scene_data::create_object);
    app.add_systems(Update, scene_data::draw_selection);
    app.add_systems(Update, scene_data::sync_targets);
    app.add_systems(Update, scene_data::send_gizmo);
    app.add_systems(Update, scene_data::drag_object);
    app.add_systems(Update, scene_view::move_camera);
    app.run();
}
