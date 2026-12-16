use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use bevy::app::AppExit;
use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowCloseRequested};
use bevy_egui::egui;
use serde::{Deserialize, Serialize};

use crate::editor_ui::EditorState;
use crate::scene_data::{ObjectDrag, ObjectKind, spawn_object};

const DEFAULT_NAME: &str = "Untitled.scene.json";
const FILE_EXT: &str = "json";

type FileResult<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Clone, Copy, Debug, PartialEq)]
enum FileAction {
    New,
    Open,
    Save,
    SaveAs,
    Close,
}

#[derive(Clone, Copy)]
enum SaveChoice {
    Save,
    Discard,
    Cancel,
}

#[derive(Resource, Default)]
pub struct SceneFiles {
    path: Option<PathBuf>,
    saved_scene: SceneFile,
    dirty: bool,
    request: Option<FileAction>,
    pending: Option<FileAction>,
    choice: Option<SaveChoice>,
    error_text: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct SceneFile {
    objects: Vec<SceneObject>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SceneObject {
    name: String,
    kind: ObjectKind,
    position: [f32; 3],
    rotation: [f32; 4],
    scale: [f32; 3],
}

impl SceneFiles {
    pub fn read_name(&self) -> String {
        let Some(path) = &self.path else {
            return DEFAULT_NAME.to_owned();
        };
        let name = path.file_name();
        let name = name.unwrap_or_default();
        let name = name.to_string_lossy();
        name.into_owned()
    }

    pub fn is_blocked(&self) -> bool {
        self.pending.is_some() || self.error_text.is_some()
    }

    pub fn is_closing(&self) -> bool {
        self.request == Some(FileAction::Close)
    }

    fn read_title(&self) -> String {
        let name = self.read_name();
        let marker = match self.dirty {
            true => " *",
            false => "",
        };
        format!("{name}{marker} - GameEngine")
    }

    fn queue_action(&mut self, action: FileAction) {
        let replace_scene = matches!(
            action,
            FileAction::New | FileAction::Open | FileAction::Close
        );
        if self.dirty && replace_scene {
            self.pending = Some(action);
            return;
        }
        self.request = Some(action);
    }

    fn mark_saved(&mut self, path: PathBuf, scene: SceneFile) {
        self.path = Some(path);
        self.saved_scene = scene;
        self.dirty = false;
    }
}

pub fn show_file_menu(ui: &mut egui::Ui, files: &mut SceneFiles, playing: bool) {
    ui.menu_button("File", |ui| {
        let blocked = files.is_blocked() || playing;
        ui.add_enabled_ui(!blocked, |ui| {
            show_file_item(ui, files, "New", "Ctrl+N", FileAction::New);
            show_file_item(ui, files, "Open...", "Ctrl+O", FileAction::Open);
            ui.separator();
            show_file_item(ui, files, "Save", "Ctrl+S", FileAction::Save);
            show_file_item(ui, files, "Save As...", "Ctrl+Shift+S", FileAction::SaveAs);
        });
    });
}

fn show_file_item(
    ui: &mut egui::Ui,
    files: &mut SceneFiles,
    label: &str,
    shortcut: &str,
    action: FileAction,
) {
    let button = egui::Button::new(label);
    let button = button.shortcut_text(shortcut);
    let response = ui.add(button);
    if response.clicked() {
        files.request = Some(action);
        ui.close();
    }
}

pub fn show_file_ui(context: &egui::Context, files: &mut SceneFiles, playing: bool) {
    read_file_keys(context, files, playing);
    show_file_error(context, files);
    show_save_query(context, files);
}

fn read_file_keys(context: &egui::Context, files: &mut SceneFiles, playing: bool) {
    if files.is_blocked() || playing {
        return;
    }
    let action = context.input_mut(|input| {
        let save_as = egui::Modifiers::CTRL | egui::Modifiers::SHIFT;
        if input.consume_key(save_as, egui::Key::S) {
            return Some(FileAction::SaveAs);
        }
        if input.consume_key(egui::Modifiers::CTRL, egui::Key::S) {
            return Some(FileAction::Save);
        }
        if input.consume_key(egui::Modifiers::CTRL, egui::Key::N) {
            return Some(FileAction::New);
        }
        if input.consume_key(egui::Modifiers::CTRL, egui::Key::O) {
            return Some(FileAction::Open);
        }
        None
    });
    if action.is_some() {
        files.request = action;
    }
}

fn show_save_query(context: &egui::Context, files: &mut SceneFiles) {
    if files.pending.is_none() || files.error_text.is_some() {
        return;
    }
    let id = egui::Id::new("save_scene_query");
    let modal = egui::Modal::new(id);
    modal.show(context, |ui| {
        ui.heading("Save changes?");
        let name = files.read_name();
        let message = format!("Save changes to {name} before continuing?");
        ui.label(message);
        ui.horizontal(|ui| {
            let save = ui.button("Save");
            if save.clicked() {
                files.choice = Some(SaveChoice::Save);
            }
            let discard = ui.button("Don't Save");
            if discard.clicked() {
                files.choice = Some(SaveChoice::Discard);
            }
            let cancel = ui.button("Cancel");
            if cancel.clicked() {
                files.choice = Some(SaveChoice::Cancel);
            }
        });
    });
}

fn show_file_error(context: &egui::Context, files: &mut SceneFiles) {
    let Some(message) = &files.error_text else {
        return;
    };
    let mut dismissed = false;
    let id = egui::Id::new("scene_file_error");
    let modal = egui::Modal::new(id);
    modal.show(context, |ui| {
        ui.heading("Scene file error");
        ui.label(message);
        let response = ui.button("OK");
        dismissed = response.clicked();
    });
    if dismissed {
        files.error_text = None;
    }
}

pub fn read_close(
    mut requests: MessageReader<WindowCloseRequested>,
    window: Single<Entity, With<PrimaryWindow>>,
    mut files: ResMut<SceneFiles>,
) {
    // The collection contains the close requests received during this frame.
    for request in requests.read() {
        let blocked = files.is_blocked();
        if request.window == *window && !blocked {
            files.request = Some(FileAction::Close);
        }
    }
}

pub fn update_files(world: &mut World) {
    let scene = read_scene(world);
    world.resource_scope(|world, mut files: Mut<SceneFiles>| {
        files.dirty = scene != files.saved_scene;
        let result = process_files(world, &mut files, &scene);
        if let Err(error) = result {
            let message = error.to_string();
            files.error_text = Some(message);
        }
    });
}

fn process_files(world: &mut World, files: &mut SceneFiles, scene: &SceneFile) -> FileResult<()> {
    let action = match files.choice.take() {
        Some(choice) => resolve_choice(files, scene, choice)?,
        None => {
            let request = files.request.take();
            if let Some(action) = request {
                files.queue_action(action);
            }
            files.request.take()
        }
    };
    let Some(action) = action else {
        return Ok(());
    };
    match action {
        FileAction::New => {
            let empty = SceneFile::default();
            replace_scene(world, &empty);
            files.path = None;
            files.saved_scene = empty;
            files.dirty = false;
        }
        FileAction::Open => open_scene(world, files)?,
        FileAction::Save => {
            save_scene(files, scene, false)?;
        }
        FileAction::SaveAs => {
            save_scene(files, scene, true)?;
        }
        FileAction::Close => {
            world.write_message(AppExit::Success);
        }
    }
    Ok(())
}

fn resolve_choice(
    files: &mut SceneFiles,
    scene: &SceneFile,
    choice: SaveChoice,
) -> FileResult<Option<FileAction>> {
    match choice {
        SaveChoice::Save => {
            let saved = save_scene(files, scene, false)?;
            if !saved {
                return Ok(None);
            }
            let action = files.pending.take();
            Ok(action)
        }
        SaveChoice::Discard => {
            let action = files.pending.take();
            Ok(action)
        }
        SaveChoice::Cancel => {
            files.pending = None;
            Ok(None)
        }
    }
}

fn save_scene(files: &mut SceneFiles, scene: &SceneFile, choose_path: bool) -> FileResult<bool> {
    let path = match (&files.path, choose_path) {
        (Some(path), false) => {
            let path = path.clone();
            Some(path)
        }
        _ => choose_save(files),
    };
    let Some(path) = path else {
        return Ok(false);
    };
    write_scene(&path, scene)?;
    let saved = scene.clone();
    files.mark_saved(path, saved);
    Ok(true)
}

fn choose_save(files: &SceneFiles) -> Option<PathBuf> {
    let name = files.read_name();
    let dialog = rfd::FileDialog::new();
    let dialog = dialog.set_title("Save Scene As");
    let dialog = dialog.add_filter("Scene JSON", &[FILE_EXT]);
    let dialog = dialog.set_file_name(name);
    let mut dialog = dialog;
    if let Some(path) = &files.path {
        let parent = path.parent();
        if let Some(directory) = parent {
            dialog = dialog.set_directory(directory);
        }
    }
    dialog.save_file()
}

fn open_scene(world: &mut World, files: &mut SceneFiles) -> FileResult<()> {
    let dialog = rfd::FileDialog::new();
    let dialog = dialog.set_title("Open Scene");
    let dialog = dialog.add_filter("Scene JSON", &[FILE_EXT]);
    let Some(path) = dialog.pick_file() else {
        return Ok(());
    };
    open_path(world, files, path)
}

fn open_path(world: &mut World, files: &mut SceneFiles, path: PathBuf) -> FileResult<()> {
    let scene = load_scene(&path)?;
    replace_scene(world, &scene);
    let saved = read_scene(world);
    files.mark_saved(path, saved);
    Ok(())
}

fn write_scene(path: &Path, scene: &SceneFile) -> FileResult<()> {
    let text = serde_json::to_string_pretty(scene)?;
    fs::write(path, text)?;
    Ok(())
}

fn load_scene(path: &Path) -> FileResult<SceneFile> {
    let text = fs::read_to_string(path)?;
    let scene = serde_json::from_str(&text)?;
    Ok(scene)
}

fn read_scene(world: &mut World) -> SceneFile {
    let mut query = world.query::<(Entity, &Name, &ObjectKind, &Transform)>();
    let mut records = Vec::new();
    // Scene objects change as the user creates, deletes, and edits them.
    for (entity, name, kind, transform) in query.iter(world) {
        let name = name.as_str();
        let object = SceneObject {
            name: name.to_owned(),
            kind: *kind,
            position: transform.translation.to_array(),
            rotation: transform.rotation.to_array(),
            scale: transform.scale.to_array(),
        };
        records.push((entity, object));
    }
    // Selection changes archetype order, so compare records in entity order.
    records.sort_by_key(|(entity, _)| *entity);
    let mut scene = SceneFile::default();
    // These records contain the current scene, ordered above.
    for (_, object) in records {
        scene.objects.push(object);
    }
    scene
}

fn replace_scene(world: &mut World, scene: &SceneFile) {
    clear_scene(world);
    restore_scene(world, scene);
    let mut state = world.resource_mut::<EditorState>();
    state.selected = None;
    state.create_kind = None;
    let drag = ObjectDrag::default();
    world.insert_resource(drag);
}

fn clear_scene(world: &mut World) {
    let mut query = world.query_filtered::<Entity, With<ObjectKind>>();
    let objects = query.iter(world);
    let entities: Vec<Entity> = objects.collect();
    // Only the editable objects present in the current scene are removed.
    for entity in entities {
        world.despawn(entity);
    }
}

fn restore_scene(world: &mut World, scene: &SceneFile) {
    let mut system = SystemState::<(
        Commands,
        ResMut<Assets<Mesh>>,
        ResMut<Assets<StandardMaterial>>,
    )>::new(world);
    let parameters = system.get_mut(world);
    let (mut commands, mut meshes, mut materials) =
        parameters.expect("Scene assets are initialized");
    // The file determines how many objects and which kinds are restored.
    for object in &scene.objects {
        let name = object.name.clone();
        let name = Name::new(name);
        let transform = Transform {
            translation: Vec3::from_array(object.position),
            rotation: Quat::from_array(object.rotation),
            scale: Vec3::from_array(object.scale),
        };
        spawn_object(
            &mut commands,
            &mut meshes,
            &mut materials,
            name,
            object.kind,
            transform,
        );
    }
    system.apply(world);
}

pub fn update_title(files: Res<SceneFiles>, mut window: Single<&mut Window, With<PrimaryWindow>>) {
    window.title = files.read_title();
}

#[cfg(test)]
mod tests;
