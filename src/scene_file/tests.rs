use super::*;
use transform_gizmo_bevy::GizmoTarget;

const TEST_KINDS: [ObjectKind; 4] = [
    ObjectKind::Cube,
    ObjectKind::Sphere,
    ObjectKind::Plane,
    ObjectKind::Empty,
];
const TEST_POSITION: [f32; 3] = [-17.123456, 0.000123456, 2345.678];
const TEST_SCALE: [f32; 3] = [-0.25, 2.75, 0.0];

fn make_world() -> World {
    let mut world = World::new();
    world.init_resource::<Assets<Mesh>>();
    world.init_resource::<Assets<StandardMaterial>>();
    world.init_resource::<EditorState>();
    world.init_resource::<ObjectDrag>();
    world.init_resource::<SceneFiles>();
    world.init_resource::<Messages<AppExit>>();
    world
}

fn make_scene() -> SceneFile {
    let mut scene = SceneFile::default();
    let rotation = Quat::from_euler(EulerRot::XYZ, 0.371, -1.245, 2.018);
    let rotation = rotation.to_array();
    let kinds = TEST_KINDS.into_iter();
    let kinds = kinds.enumerate();
    // Each supported kind must survive the same save and restore path.
    for (index, kind) in kinds {
        let name = format!("물체 {index} \"이름\"\n다음 줄");
        let object = SceneObject {
            name,
            kind,
            position: TEST_POSITION,
            rotation,
            scale: TEST_SCALE,
        };
        scene.objects.push(object);
    }
    scene
}

fn make_path(label: &str) -> PathBuf {
    let process = std::process::id();
    let name = format!("gameengine-{process}-{label}.scene.json");
    let directory = std::env::temp_dir();
    directory.join(name)
}

fn set_request(world: &mut World, action: FileAction) {
    let mut files = world.resource_mut::<SceneFiles>();
    files.request = Some(action);
}

fn set_choice(world: &mut World, choice: SaveChoice) {
    let mut files = world.resource_mut::<SceneFiles>();
    files.choice = Some(choice);
}

#[test]
fn restore_file() -> FileResult<()> {
    let mut world = make_world();
    let camera = world.spawn_empty();
    let camera = camera.id();
    let scene = make_scene();
    replace_scene(&mut world, &scene);
    let expected = read_scene(&mut world);
    let path = make_path("roundtrip");
    let saved_path = path.clone();
    let mut files = SceneFiles {
        path: Some(saved_path),
        ..default()
    };
    let saved = save_scene(&mut files, &expected, false)?;
    assert!(saved);
    let empty = SceneFile::default();
    replace_scene(&mut world, &empty);
    let open_file = path.clone();
    open_path(&mut world, &mut files, open_file)?;
    let mut actual = read_scene(&mut world);
    let mut expected = expected;
    actual
        .objects
        .sort_by(|left, right| left.name.cmp(&right.name));
    expected
        .objects
        .sort_by(|left, right| left.name.cmp(&right.name));
    assert_eq!(actual, expected);
    assert!(!files.dirty);
    let saved_path = path.clone();
    assert_eq!(files.path, Some(saved_path));
    let state = world.resource::<EditorState>();
    assert_eq!(state.selected, None);
    let camera = world.get_entity(camera);
    let kept_camera = camera.is_ok();
    assert!(kept_camera);
    let mut query = world.query::<(&ObjectKind, &Mesh3d, &MeshMaterial3d<StandardMaterial>)>();
    let restored = query.iter(&world);
    let count = restored.count();
    let expected_count = TEST_KINDS.len();
    assert_eq!(count, expected_count);
    fs::remove_file(path)?;
    Ok(())
}

#[test]
fn track_changes() {
    let mut world = make_world();
    let scene = make_scene();
    replace_scene(&mut world, &scene);
    let saved = read_scene(&mut world);
    let mut files = world.resource_mut::<SceneFiles>();
    files.saved_scene = saved;
    let mut query = world.query_filtered::<Entity, With<ObjectKind>>();
    let mut objects = query.iter(&world);
    let entity = objects.next();
    let entity = entity.unwrap();
    let target = GizmoTarget::default();
    let mut object = world.entity_mut(entity);
    object.insert(target);
    update_files(&mut world);
    let files = world.resource::<SceneFiles>();
    assert!(!files.dirty);
    let old_name = world.get::<Name>(entity);
    let old_name = old_name.unwrap();
    let old_name = old_name.clone();
    let new_name = Name::new("Changed name");
    let mut object = world.entity_mut(entity);
    object.insert(new_name);
    update_files(&mut world);
    let files = world.resource::<SceneFiles>();
    assert!(files.dirty);
    let mut object = world.entity_mut(entity);
    object.insert(old_name);
    update_files(&mut world);
    let files = world.resource::<SceneFiles>();
    assert!(!files.dirty);
    let transform = world.get_mut::<Transform>(entity);
    let mut transform = transform.unwrap();
    transform.translation.x += 1.0;
    transform.rotation = Quat::IDENTITY;
    transform.scale = Vec3::ONE;
    update_files(&mut world);
    let files = world.resource::<SceneFiles>();
    assert!(files.dirty);
}

#[test]
fn cancel_actions() -> FileResult<()> {
    let mut world = make_world();
    let scene = make_scene();
    replace_scene(&mut world, &scene);
    let original = read_scene(&mut world);
    let actions = [FileAction::New, FileAction::Open, FileAction::Close];
    // New, Open, and Close must each wait for the same explicit decision.
    for action in actions {
        set_request(&mut world, action);
        update_files(&mut world);
        let files = world.resource::<SceneFiles>();
        assert_eq!(files.pending, Some(action));
        set_choice(&mut world, SaveChoice::Cancel);
        update_files(&mut world);
        let files = world.resource::<SceneFiles>();
        assert_eq!(files.pending, None);
        assert!(files.dirty);
        let current = read_scene(&mut world);
        assert_eq!(current, original);
    }
    let exits = world.resource::<Messages<AppExit>>();
    let no_exit = exits.is_empty();
    assert!(no_exit);
    Ok(())
}

#[test]
fn discard_scene() {
    let mut world = make_world();
    let scene = make_scene();
    replace_scene(&mut world, &scene);
    set_request(&mut world, FileAction::New);
    update_files(&mut world);
    set_choice(&mut world, SaveChoice::Discard);
    update_files(&mut world);
    let current = read_scene(&mut world);
    let no_objects = current.objects.is_empty();
    assert!(no_objects);
    let files = world.resource::<SceneFiles>();
    assert!(!files.dirty);
    assert_eq!(files.path, None);
}

#[test]
fn save_before_new() -> FileResult<()> {
    let mut world = make_world();
    let scene = make_scene();
    replace_scene(&mut world, &scene);
    let original = read_scene(&mut world);
    let path = make_path("before-new");
    let saved_path = path.clone();
    let mut files = world.resource_mut::<SceneFiles>();
    files.path = Some(saved_path);
    set_request(&mut world, FileAction::New);
    update_files(&mut world);
    set_choice(&mut world, SaveChoice::Save);
    update_files(&mut world);
    let stored = load_scene(&path)?;
    assert_eq!(stored, original);
    let current = read_scene(&mut world);
    let no_objects = current.objects.is_empty();
    assert!(no_objects);
    let files = world.resource::<SceneFiles>();
    assert!(!files.dirty);
    fs::remove_file(path)?;
    Ok(())
}

#[test]
fn retain_on_error() {
    let mut world = make_world();
    let scene = make_scene();
    replace_scene(&mut world, &scene);
    let original = read_scene(&mut world);
    // Writing a file to an existing directory fails without opening a dialog.
    let path = std::env::temp_dir();
    let mut files = world.resource_mut::<SceneFiles>();
    files.path = Some(path);
    set_request(&mut world, FileAction::New);
    update_files(&mut world);
    set_choice(&mut world, SaveChoice::Save);
    update_files(&mut world);
    let current = read_scene(&mut world);
    assert_eq!(current, original);
    let files = world.resource::<SceneFiles>();
    assert!(files.dirty);
    assert_eq!(files.pending, Some(FileAction::New));
    let has_error = files.error_text.is_some();
    assert!(has_error);
}

#[test]
fn reject_bad_file() -> FileResult<()> {
    let mut world = make_world();
    let scene = make_scene();
    replace_scene(&mut world, &scene);
    let original = read_scene(&mut world);
    let path = make_path("invalid");
    fs::write(&path, "{ broken scene")?;
    let mut files = SceneFiles::default();
    let open_file = path.clone();
    let result = open_path(&mut world, &mut files, open_file);
    let failed_open = result.is_err();
    assert!(failed_open);
    let current = read_scene(&mut world);
    assert_eq!(current, original);
    fs::remove_file(path)?;
    Ok(())
}

#[test]
fn close_prompt() {
    let mut world = make_world();
    let scene = make_scene();
    replace_scene(&mut world, &scene);
    let window = Window::default();
    let window = world.spawn((window, PrimaryWindow));
    let window = window.id();
    world.init_resource::<Messages<WindowCloseRequested>>();
    let request = WindowCloseRequested { window };
    world.write_message(request);
    let result = world.run_system_cached(read_close);
    result.unwrap();
    update_files(&mut world);
    let exits = world.resource::<Messages<AppExit>>();
    let no_exit = exits.is_empty();
    assert!(no_exit);
    set_choice(&mut world, SaveChoice::Discard);
    update_files(&mut world);
    let exits = world.resource::<Messages<AppExit>>();
    let exit_count = exits.len();
    assert_eq!(exit_count, 1);
}

#[test]
fn show_file_name() {
    let path = PathBuf::from("sample.scene.json");
    let mut files = SceneFiles {
        path: Some(path),
        ..default()
    };
    let title = files.read_title();
    assert_eq!(title, "sample.scene.json - GameEngine");
    files.dirty = true;
    let title = files.read_title();
    assert_eq!(title, "sample.scene.json * - GameEngine");
}
