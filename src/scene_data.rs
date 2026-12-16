use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use serde::{Deserialize, Serialize};
use transform_gizmo_bevy::{GizmoDragStarted, GizmoDragging, GizmoTarget};

use crate::editor_ui::{EditTool, EditorState, PlayState};
use crate::scene_view::SceneCamera;

const OBJECT_COLOR: Color = Color::srgb(0.65, 0.69, 0.74);
const EMPTY_RADIUS: f32 = 0.12;
const SELECT_COLOR: Color = Color::srgb(1.0, 0.55, 0.1);

#[derive(Resource, Default)]
pub struct ObjectDrag {
    active_drag: Option<DragPlane>,
}

struct DragPlane {
    entity: Entity,
    plane_point: Vec3,
    plane_normal: Dir3,
    grab_offset: Vec3,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ObjectKind {
    Cube,
    Sphere,
    Plane,
    Empty,
}

impl ObjectKind {
    pub fn read_label(self) -> &'static str {
        match self {
            Self::Cube => "Cube",
            Self::Sphere => "Sphere",
            Self::Plane => "Plane",
            Self::Empty => "Empty Object",
        }
    }
}

pub fn create_object(
    mut commands: Commands,
    mut state: ResMut<EditorState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(kind) = state.create_kind.take() else {
        return;
    };
    let label = kind.read_label();
    let name = Name::new(label);
    let transform = Transform::default();
    let entity = spawn_object(
        &mut commands,
        &mut meshes,
        &mut materials,
        name,
        kind,
        transform,
    );
    state.selected = Some(entity);
}

pub fn spawn_object(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    name: Name,
    kind: ObjectKind,
    transform: Transform,
) -> Entity {
    let mesh = make_mesh(kind);
    let mesh_handle = meshes.add(mesh);
    let material = StandardMaterial {
        base_color: OBJECT_COLOR,
        ..default()
    };
    let material_handle = materials.add(material);
    let mut object = commands.spawn((
        name,
        kind,
        Mesh3d(mesh_handle),
        MeshMaterial3d(material_handle),
        transform,
    ));
    object.observe(select_object);
    object.observe(start_drag);
    let entity = object.id();
    entity
}

fn start_drag(
    event: On<Pointer<Press>>,
    state: Res<EditorState>,
    mut drag: ResMut<ObjectDrag>,
    objects: Query<&Transform, With<ObjectKind>>,
    camera: Single<&GlobalTransform, With<SceneCamera>>,
) {
    if event.button != PointerButton::Primary || !state.scene_hovered {
        return;
    }
    let navigating = matches!(state.edit_tool, EditTool::Orbit | EditTool::Pan);
    if navigating {
        return;
    }
    let Some(plane_point) = event.hit.position else {
        return;
    };
    let Ok(transform) = objects.get(event.entity) else {
        return;
    };
    let plane_normal = camera.forward();
    let grab_offset = transform.translation - plane_point;
    drag.active_drag = Some(DragPlane {
        entity: event.entity,
        plane_point,
        plane_normal,
        grab_offset,
    });
}

pub fn drag_object(
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<SceneCamera>>,
    mut drag: ResMut<ObjectDrag>,
    mut objects: Query<&mut Transform, With<ObjectKind>>,
) {
    update_drag(&mouse, &window, *camera, &mut drag, &mut objects);
}

fn update_drag(
    mouse: &ButtonInput<MouseButton>,
    window: &Window,
    camera: (&Camera, &GlobalTransform),
    drag: &mut ObjectDrag,
    objects: &mut Query<&mut Transform, With<ObjectKind>>,
) {
    if !mouse.pressed(MouseButton::Left) {
        drag.active_drag = None;
        return;
    }
    let Some(active) = &drag.active_drag else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let Ok(ray) = camera.0.viewport_to_world(camera.1, cursor) else {
        return;
    };
    let plane = InfinitePlane3d::new(active.plane_normal);
    let Some(distance) = ray.intersect_plane(active.plane_point, plane) else {
        return;
    };
    let Ok(mut transform) = objects.get_mut(active.entity) else {
        return;
    };
    let point = ray.get_point(distance);
    transform.translation = point + active.grab_offset;
}

fn make_mesh(kind: ObjectKind) -> Mesh {
    match kind {
        ObjectKind::Cube => {
            let cube = Cuboid::default();
            Mesh::from(cube)
        }
        ObjectKind::Sphere => {
            let sphere = Sphere::default();
            Mesh::from(sphere)
        }
        ObjectKind::Plane => {
            let plane = Plane3d::default();
            Mesh::from(plane)
        }
        ObjectKind::Empty => {
            // The small editor marker makes an empty object visible and pickable.
            let marker = Sphere::new(EMPTY_RADIUS);
            Mesh::from(marker)
        }
    }
}

fn select_object(event: On<Pointer<Press>>, mut state: ResMut<EditorState>) {
    let navigating = matches!(state.edit_tool, EditTool::Orbit | EditTool::Pan);
    if navigating {
        return;
    }
    if event.button == PointerButton::Primary && state.scene_hovered {
        state.selected = Some(event.entity);
    }
}

pub fn draw_selection(
    state: Res<EditorState>,
    objects: Query<(&Transform, &ObjectKind)>,
    mut gizmos: Gizmos,
) {
    let Some(entity) = state.selected else {
        return;
    };
    let Ok((transform, kind)) = objects.get(entity) else {
        return;
    };
    let extent = match kind {
        ObjectKind::Plane => Vec3::new(1.0, 0.02, 1.0),
        ObjectKind::Empty => Vec3::splat(EMPTY_RADIUS * 2.0),
        _ => Vec3::ONE,
    };
    let mut outline = *transform;
    outline.scale *= extent;
    gizmos.cube(outline, SELECT_COLOR);
}

pub fn sync_targets(
    mut commands: Commands,
    state: Res<EditorState>,
    objects: Query<(Entity, Has<GizmoTarget>), With<ObjectKind>>,
) {
    // This query changes whenever the user creates or deletes scene objects.
    for (entity, has_target) in &objects {
        let navigating = matches!(state.edit_tool, EditTool::Orbit | EditTool::Pan);
        let editing = state.play_state == PlayState::Editing;
        let selected = state.selected == Some(entity) && !navigating && editing;
        if selected && !has_target {
            let target = GizmoTarget::default();
            let mut object = commands.entity(entity);
            object.insert(target);
        }
        if !selected && has_target {
            let mut object = commands.entity(entity);
            object.remove::<GizmoTarget>();
        }
    }
}

pub fn send_gizmo(
    state: Res<EditorState>,
    drag: Res<ObjectDrag>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut started: MessageWriter<GizmoDragStarted>,
    mut dragging: MessageWriter<GizmoDragging>,
) {
    if drag.active_drag.is_some() {
        return;
    }
    let navigating = matches!(state.edit_tool, EditTool::Orbit | EditTool::Pan);
    if navigating {
        return;
    }
    if !state.scene_hovered {
        return;
    }
    if mouse.just_pressed(MouseButton::Left) {
        started.write_default();
    }
    if mouse.pressed(MouseButton::Left) {
        dragging.write_default();
    }
}
