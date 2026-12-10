use bevy::camera::Viewport;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{EguiContexts, egui};
use transform_gizmo_bevy::{GizmoMode, GizmoOptions, config::GizmoModeKind};

use crate::scene_data::ObjectKind;
use crate::scene_file::{SceneFiles, show_file_menu, show_file_ui};
use crate::scene_view::SceneCamera;

const PANEL_WIDTH: f32 = 240.0;
const NUMBER_SPEED: f32 = 0.1;
const MENU_DISTANCE: f32 = 5.0;

#[derive(Default, PartialEq, Clone, Copy)]
pub enum EditTool {
    #[default]
    Move,
    Rotate,
    Scale,
    Orbit,
    Pan,
}

#[derive(Resource, Default)]
pub struct EditorState {
    pub scene_rect: Option<egui::Rect>,
    pub selected: Option<Entity>,
    pub create_kind: Option<ObjectKind>,
    pub scene_hovered: bool,
    pub keyboard_busy: bool,
    pub edit_tool: EditTool,
    menu_origin: Option<egui::Pos2>,
    menu_moved: bool,
}

pub fn show_editor(
    mut contexts: EguiContexts,
    mut state: ResMut<EditorState>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut camera: Single<&mut Camera, With<SceneCamera>>,
    mut objects: Query<(Entity, &mut Name, &mut Transform, &ObjectKind)>,
    mut commands: Commands,
    mut options: ResMut<GizmoOptions>,
    mut files: ResMut<SceneFiles>,
) -> Result {
    let context = contexts.ctx_mut()?;
    let mut ui = make_root(context);
    show_menu(&mut ui, &mut state, &mut files);
    show_objects(&mut ui, &mut state, &objects, &files);
    show_properties(&mut ui, &state, &mut objects);
    show_help(&mut ui);
    show_file_ui(context, &mut files);
    let blocked = files.is_blocked();
    read_shortcuts(context, &mut state, &mut commands, blocked);
    state.keyboard_busy = context.egui_wants_keyboard_input();
    set_gizmo(&state, &mut options);
    let scene_rect = ui.available_rect_before_wrap();
    state.scene_rect = Some(scene_rect);
    let pointer = context.pointer_hover_pos();
    let over_scene = pointer.is_some_and(|position| scene_rect.contains(position));
    let popup_open = egui::Popup::is_any_open(context);
    state.scene_hovered =
        over_scene && !context.egui_wants_pointer_input() && !popup_open && !blocked;
    show_context(context, &mut state, &mut commands);
    let popup_open = egui::Popup::is_any_open(context);
    state.scene_hovered &= !popup_open;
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

fn show_menu(ui: &mut egui::Ui, state: &mut EditorState, files: &mut SceneFiles) {
    let panel = egui::Panel::top("menu");
    panel.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label("GameEngine");
            ui.separator();
            show_file_menu(ui, files);
            ui.menu_button("Create", |ui| {
                show_create(ui, state, ObjectKind::Cube);
                show_create(ui, state, ObjectKind::Sphere);
                show_create(ui, state, ObjectKind::Plane);
                show_create(ui, state, ObjectKind::Empty);
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Scene");
            ui.separator();
            ui.selectable_value(&mut state.edit_tool, EditTool::Move, "Move [1/W]");
            ui.selectable_value(&mut state.edit_tool, EditTool::Rotate, "Rotate [2/E]");
            ui.selectable_value(&mut state.edit_tool, EditTool::Scale, "Scale [3/R]");
            ui.separator();
            ui.selectable_value(&mut state.edit_tool, EditTool::Orbit, "Orbit");
            ui.selectable_value(&mut state.edit_tool, EditTool::Pan, "Pan");
        });
    });
}

fn show_create(ui: &mut egui::Ui, state: &mut EditorState, kind: ObjectKind) {
    let label = kind.read_label();
    let response = ui.button(label);
    if response.clicked() {
        state.create_kind = Some(kind);
        ui.close();
    }
}

fn show_context(context: &egui::Context, state: &mut EditorState, commands: &mut Commands) {
    let id = egui::Id::new("scene_menu");
    let open_command = read_menu(context, state);
    let context_copy = context.clone();
    let anchor = egui::PopupAnchor::PointerFixed;
    let layer = egui::LayerId::background();
    let popup = egui::Popup::new(id, context_copy, anchor, layer);
    let popup = popup.open_memory(open_command);
    let popup = popup.kind(egui::PopupKind::Menu);
    let layout = egui::Layout::top_down_justified(egui::Align::Min);
    let popup = popup.layout(layout);
    popup.show(|ui| {
        ui.label("Create");
        show_create(ui, state, ObjectKind::Cube);
        show_create(ui, state, ObjectKind::Sphere);
        show_create(ui, state, ObjectKind::Plane);
        show_create(ui, state, ObjectKind::Empty);
        ui.separator();
        let selected = state.selected.is_some();
        let button = egui::Button::new("Delete selected");
        let response = ui.add_enabled(selected, button);
        if response.clicked() {
            delete_object(state, commands);
            ui.close();
        }
    });
}

fn read_menu(context: &egui::Context, state: &mut EditorState) -> Option<egui::SetOpenCommand> {
    let (position, pressed, released) = context.input(|input| {
        let pointer = &input.pointer;
        let position = pointer.interact_pos();
        let pressed = pointer.button_pressed(egui::PointerButton::Secondary);
        let released = pointer.button_released(egui::PointerButton::Secondary);
        (position, pressed, released)
    });
    if pressed {
        state.menu_origin = None;
        state.menu_moved = false;
        if state.scene_hovered {
            state.menu_origin = position;
        }
    }
    let Some(origin) = state.menu_origin else {
        return None;
    };
    let Some(position) = position else {
        return None;
    };
    let distance = origin.distance(position);
    state.menu_moved |= distance > MENU_DISTANCE;
    if released {
        state.menu_origin = None;
        if !state.menu_moved && state.scene_hovered {
            let command = egui::SetOpenCommand::Bool(true);
            return Some(command);
        }
    }
    None
}

fn show_objects(
    ui: &mut egui::Ui,
    state: &mut EditorState,
    objects: &Query<(Entity, &mut Name, &mut Transform, &ObjectKind)>,
    files: &SceneFiles,
) {
    let panel = egui::Panel::left("objects");
    let panel = panel.default_size(PANEL_WIDTH);
    let panel = panel.resizable(true);
    panel.show(ui, |ui| {
        ui.heading("Objects");
        ui.separator();
        let name = files.read_name();
        ui.label(name);
        // The query contains the objects currently created by the user.
        for (entity, name, _, _) in objects.iter() {
            let selected = state.selected == Some(entity);
            let label = name.as_str();
            let response = ui.selectable_label(selected, label);
            if response.clicked() {
                state.selected = Some(entity);
            }
        }
    });
}

fn show_properties(
    ui: &mut egui::Ui,
    state: &EditorState,
    objects: &mut Query<(Entity, &mut Name, &mut Transform, &ObjectKind)>,
) {
    let panel = egui::Panel::right("properties");
    let panel = panel.default_size(PANEL_WIDTH);
    let panel = panel.resizable(true);
    panel.show(ui, |ui| {
        ui.heading("Properties");
        ui.separator();
        let Some(entity) = state.selected else {
            ui.label("Select an object to edit its Transform.");
            return;
        };
        let Ok((_, mut name, mut transform, kind)) = objects.get_mut(entity) else {
            return;
        };
        let kind_label = kind.read_label();
        ui.label(kind_label);
        let label = name.as_str();
        let mut name_text = label.to_owned();
        ui.label("Name");
        let response = ui.text_edit_singleline(&mut name_text);
        if response.changed() {
            name.set(name_text);
        }
        ui.separator();
        ui.strong("Transform");
        show_transform(ui, &mut transform);
    });
}

fn show_transform(ui: &mut egui::Ui, transform: &mut Transform) {
    let mut position = transform.translation;
    let position_changed = show_vector(ui, "Position", &mut position);
    if position_changed {
        transform.translation = position;
    }
    let (x, y, z) = transform.rotation.to_euler(EulerRot::XYZ);
    let x = x.to_degrees();
    let y = y.to_degrees();
    let z = z.to_degrees();
    let mut rotation = Vec3::new(x, y, z);
    let rotation_changed = show_vector(ui, "Rotation", &mut rotation);
    if rotation_changed {
        let x = rotation.x.to_radians();
        let y = rotation.y.to_radians();
        let z = rotation.z.to_radians();
        transform.rotation = Quat::from_euler(EulerRot::XYZ, x, y, z);
    }
    let mut scale = transform.scale;
    let scale_changed = show_vector(ui, "Scale", &mut scale);
    if scale_changed {
        transform.scale = scale;
    }
}

fn show_vector(ui: &mut egui::Ui, label: &str, value: &mut Vec3) -> bool {
    ui.label(label);
    let response = ui.horizontal(|ui| {
        let x_changed = show_axis(ui, "X ", &mut value.x);
        let y_changed = show_axis(ui, "Y ", &mut value.y);
        let z_changed = show_axis(ui, "Z ", &mut value.z);
        x_changed || y_changed || z_changed
    });
    response.inner
}

fn show_axis(ui: &mut egui::Ui, prefix: &str, value: &mut f32) -> bool {
    let number = egui::DragValue::new(value);
    let number = number.speed(NUMBER_SPEED);
    let number = number.prefix(prefix);
    let response = ui.add(number);
    response.changed()
}

fn read_shortcuts(
    context: &egui::Context,
    state: &mut EditorState,
    commands: &mut Commands,
    blocked: bool,
) {
    if blocked || context.egui_wants_keyboard_input() {
        return;
    }
    let (move_key, rotate_key, scale_key, delete_key) = context.input(|input| {
        let navigating = input.pointer.button_down(egui::PointerButton::Secondary);
        let move_key = input.key_pressed(egui::Key::Num1);
        let move_alt = input.key_pressed(egui::Key::W);
        let move_key = move_key || (!navigating && move_alt);
        let rotate_key = input.key_pressed(egui::Key::Num2);
        let rotate_alt = input.key_pressed(egui::Key::E);
        let rotate_key = rotate_key || (!navigating && rotate_alt);
        let scale_key = input.key_pressed(egui::Key::Num3);
        let scale_alt = input.key_pressed(egui::Key::R);
        let scale_key = scale_key || (!navigating && scale_alt);
        let delete_key = input.key_pressed(egui::Key::Delete);
        (move_key, rotate_key, scale_key, delete_key)
    });
    if move_key {
        state.edit_tool = EditTool::Move;
    }
    if rotate_key {
        state.edit_tool = EditTool::Rotate;
    }
    if scale_key {
        state.edit_tool = EditTool::Scale;
    }
    if delete_key {
        delete_object(state, commands);
    }
}

fn delete_object(state: &mut EditorState, commands: &mut Commands) {
    if let Some(entity) = state.selected.take() {
        let mut object = commands.entity(entity);
        object.despawn();
    }
}

fn set_gizmo(state: &EditorState, options: &mut GizmoOptions) {
    let kind = match state.edit_tool {
        EditTool::Move => GizmoModeKind::Translate,
        EditTool::Rotate => GizmoModeKind::Rotate,
        EditTool::Scale => GizmoModeKind::Scale,
        EditTool::Orbit | EditTool::Pan => GizmoModeKind::Translate,
    };
    options.gizmo_modes = GizmoMode::all_from_kind(kind);
}

fn show_help(ui: &mut egui::Ui) {
    let panel = egui::Panel::bottom("help");
    panel.show(ui, |ui| {
        ui.label(
            "Hold right + WASD: move view | Q/E: down/up | Alt or Shift: faster",
        );
        ui.label("1/2/3 or W/E/R without right: move/rotate/scale | Scale ring: uniform size");
        ui.label("Object: left drag | Orbit / Pan tool: left drag | Right click: menu | Right drag: orbit | Middle drag: pan | Wheel: zoom | Delete: remove");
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
