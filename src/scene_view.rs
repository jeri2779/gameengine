use bevy::camera::visibility::RenderLayers;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;
use bevy_egui::{EguiGlobalSettings, PrimaryEguiContext};
use transform_gizmo_bevy::GizmoCamera;

use crate::editor_ui::{EditTool, EditorState};

const GRID_EXTENT: i32 = 20;
const GRID_COLOR: Color = Color::srgb(0.25, 0.27, 0.29);
const ORBIT_SPEED: f32 = 0.008;
const PAN_SPEED: f32 = 0.002;
const ZOOM_SPEED: f32 = 0.12;
const MIN_DISTANCE: f32 = 0.2;
const MAX_DISTANCE: f32 = 200.0;
const PITCH_LIMIT: f32 = 1.5;
const START_DISTANCE: f32 = 10.0;
const START_YAW: f32 = 0.65;
const START_PITCH: f32 = 0.45;
const MOVE_SPEED: f32 = 5.0;
const FAST_FACTOR: f32 = 3.0;
const GAME_EYE: Vec3 = Vec3::new(0.0, 2.0, 8.0);

#[derive(Resource)]
pub struct OrbitView {
    focus_point: Vec3,
    distance: f32,
    yaw_angle: f32,
    pitch_angle: f32,
}

impl Default for OrbitView {
    fn default() -> Self {
        Self {
            focus_point: Vec3::ZERO,
            distance: START_DISTANCE,
            yaw_angle: START_YAW,
            pitch_angle: START_PITCH,
        }
    }
}

#[derive(Resource)]
pub struct GameView {
    transform: Transform,
}

impl Default for GameView {
    fn default() -> Self {
        let transform = Transform::from_translation(GAME_EYE);
        let transform = transform.looking_at(Vec3::ZERO, Vec3::Y);
        Self { transform }
    }
}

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

pub fn move_camera(
    state: Res<EditorState>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut orbit: ResMut<OrbitView>,
    mut camera: Single<&mut Transform, With<SceneCamera>>,
) {
    update_orbit(&state, &mouse, motion.delta, scroll.delta.y, &mut orbit);
    let elapsed = time.delta_secs();
    let shift = read_movement(&state, &keys, &mouse, &orbit, elapsed);
    orbit.focus_point += shift;
    let transform = make_camera(&orbit);
    **camera = transform;
}

pub fn move_game(
    state: Res<EditorState>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut game: ResMut<GameView>,
    mut camera: Single<&mut Transform, With<SceneCamera>>,
) {
    let elapsed = time.delta_secs();
    let shift = read_game_move(&state, &keys, &game.transform, elapsed);
    game.transform.translation += shift;
    **camera = game.transform;
}

fn read_game_move(
    state: &EditorState,
    keys: &ButtonInput<KeyCode>,
    view: &Transform,
    elapsed: f32,
) -> Vec3 {
    if state.keyboard_busy {
        return Vec3::ZERO;
    }
    let forward = view.forward();
    let right = view.right();
    let mut direction = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        direction += *forward;
    }
    if keys.pressed(KeyCode::KeyS) {
        direction -= *forward;
    }
    if keys.pressed(KeyCode::KeyA) {
        direction -= *right;
    }
    if keys.pressed(KeyCode::KeyD) {
        direction += *right;
    }
    if keys.pressed(KeyCode::KeyQ) {
        direction.y -= 1.0;
    }
    if keys.pressed(KeyCode::KeyE) {
        direction.y += 1.0;
    }
    let direction = direction.normalize_or_zero();
    direction * MOVE_SPEED * elapsed
}

fn read_movement(
    state: &EditorState,
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    orbit: &OrbitView,
    elapsed: f32,
) -> Vec3 {
    if !state.scene_hovered || state.keyboard_busy {
        return Vec3::ZERO;
    }
    if !mouse.pressed(MouseButton::Right) {
        return Vec3::ZERO;
    }
    let mut direction = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        direction.z -= 1.0;
    }
    if keys.pressed(KeyCode::KeyS) {
        direction.z += 1.0;
    }
    if keys.pressed(KeyCode::KeyA) {
        direction.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) {
        direction.x += 1.0;
    }
    let rotation = Quat::from_euler(EulerRot::YXZ, orbit.yaw_angle, -orbit.pitch_angle, 0.0);
    let mut direction = rotation * direction;
    if keys.pressed(KeyCode::KeyQ) {
        direction.y -= 1.0;
    }
    if keys.pressed(KeyCode::KeyE) {
        direction.y += 1.0;
    }
    let direction = direction.normalize_or_zero();
    let mut speed = MOVE_SPEED;
    let fast_keys = [
        KeyCode::AltLeft,
        KeyCode::AltRight,
        KeyCode::ShiftLeft,
        KeyCode::ShiftRight,
    ];
    if keys.any_pressed(fast_keys) {
        speed *= FAST_FACTOR;
    }
    direction * speed * elapsed
}

fn update_orbit(
    state: &EditorState,
    mouse: &ButtonInput<MouseButton>,
    delta: Vec2,
    scroll: f32,
    orbit: &mut OrbitView,
) {
    if !state.scene_hovered {
        return;
    }
    let left_drag = mouse.pressed(MouseButton::Left);
    let view_drag = mouse.pressed(MouseButton::Right);
    let orbit_drag = left_drag && state.edit_tool == EditTool::Orbit;
    let pan_drag =
        mouse.pressed(MouseButton::Middle) || (left_drag && state.edit_tool == EditTool::Pan);
    if view_drag || orbit_drag {
        let position = make_camera(orbit).translation;
        orbit.yaw_angle -= delta.x * ORBIT_SPEED;
        let next_pitch = orbit.pitch_angle + delta.y * ORBIT_SPEED;
        orbit.pitch_angle = next_pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
        if view_drag {
            let rotation =
                Quat::from_euler(EulerRot::YXZ, orbit.yaw_angle, -orbit.pitch_angle, 0.0);
            let offset = rotation * Vec3::Z * orbit.distance;
            orbit.focus_point = position - offset;
        }
    }
    if pan_drag {
        let rotation = Quat::from_euler(EulerRot::YXZ, orbit.yaw_angle, -orbit.pitch_angle, 0.0);
        let right_axis = rotation * Vec3::X;
        let up_axis = rotation * Vec3::Y;
        let shift = -right_axis * delta.x + up_axis * delta.y;
        let distance = orbit.distance;
        orbit.focus_point += shift * distance * PAN_SPEED;
    }
    let zoom_factor = 1.0 - scroll * ZOOM_SPEED;
    let distance = orbit.distance * zoom_factor;
    orbit.distance = distance.clamp(MIN_DISTANCE, MAX_DISTANCE);
}

fn make_camera(orbit: &OrbitView) -> Transform {
    let rotation = Quat::from_euler(EulerRot::YXZ, orbit.yaw_angle, -orbit.pitch_angle, 0.0);
    let offset = Vec3::Z * orbit.distance;
    let offset = rotation * offset;
    let position = orbit.focus_point + offset;
    let transform = Transform::from_translation(position);
    transform.looking_at(orbit.focus_point, Vec3::Y)
}
