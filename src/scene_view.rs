use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy_egui::{EguiGlobalSettings, PrimaryEguiContext};
use transform_gizmo_bevy::GizmoCamera;

const GRID_EXTENT: i32 = 20;
const GRID_COLOR: Color = Color::srgb(0.25, 0.27, 0.29);

#[derive(Component)]
pub struct SceneCamera;

pub fn setup_scene(mut commands: Commands, mut settings: ResMut<EguiGlobalSettings>) {
    settings.auto_create_primary_context = false;
    let eye = Vec3::new(6.0, 5.0, 8.0);
    let transform = Transform::from_translation(eye);
    let transform = transform.looking_at(Vec3::ZERO, Vec3::Y);
    let camera = Camera {
        clear_color: ClearColorConfig::Custom(Color::srgb(0.12, 0.14, 0.17)),
        ..default()
    };
    commands.spawn((
        Camera3d::default(),
        camera,
        transform,
        SceneCamera,
        GizmoCamera,
    ));
    let ui_camera = Camera {
        order: 1,
        clear_color: ClearColorConfig::None,
        ..default()
    };
    let layers = RenderLayers::none();
    commands.spawn((Camera2d, ui_camera, layers, PrimaryEguiContext));
    let light = DirectionalLight {
        illuminance: 10000.0,
        ..default()
    };
    let rotation = Quat::from_euler(EulerRot::XYZ, -0.8, -0.6, 0.0);
    let transform = Transform::from_rotation(rotation);
    commands.spawn((light, transform));
}

pub fn draw_grid(mut gizmos: Gizmos) {
    // The number of visible grid lines follows the configured scene extent.
    for index in -GRID_EXTENT..=GRID_EXTENT {
        let offset = index as f32;
        let edge = GRID_EXTENT as f32;
        let start = Vec3::new(offset, 0.0, -edge);
        let end = Vec3::new(offset, 0.0, edge);
        gizmos.line(start, end, GRID_COLOR);
        let start = Vec3::new(-edge, 0.0, offset);
        let end = Vec3::new(edge, 0.0, offset);
        gizmos.line(start, end, GRID_COLOR);
    }
    let axis_end = Vec3::X * GRID_EXTENT as f32;
    gizmos.line(Vec3::ZERO, axis_end, Color::srgb(0.65, 0.25, 0.25));
    let axis_end = Vec3::Z * GRID_EXTENT as f32;
    gizmos.line(Vec3::ZERO, axis_end, Color::srgb(0.25, 0.4, 0.65));
}
