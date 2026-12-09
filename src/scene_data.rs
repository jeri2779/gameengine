use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use transform_gizmo_bevy::{GizmoDragStarted, GizmoDragging, GizmoTarget};

use crate::editor_ui::{EditTool, EditorState};

const OBJECT_COLOR: Color = Color::srgb(0.65, 0.69, 0.74);
const EMPTY_RADIUS: f32 = 0.12;
const SELECT_COLOR: Color = Color::srgb(1.0, 0.55, 0.1);

#[derive(Component, Clone, Copy)]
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
    let mesh = make_mesh(kind);
    let mesh_handle = meshes.add(mesh);
    let material = StandardMaterial {
        base_color: OBJECT_COLOR,
        ..default()
    };
    let material_handle = materials.add(material);
    let label = kind.read_label();
    let name = Name::new(label);
    let mut object = commands.spawn((
        name,
        kind,
        Mesh3d(mesh_handle),
        MeshMaterial3d(material_handle),
        Transform::default(),
    ));
    object.observe(select_object);
    let entity = object.id();
    state.selected = Some(entity);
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
        let selected = state.selected == Some(entity) && !navigating;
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
    mouse: Res<ButtonInput<MouseButton>>,
    mut started: MessageWriter<GizmoDragStarted>,
    mut dragging: MessageWriter<GizmoDragging>,
) {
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
