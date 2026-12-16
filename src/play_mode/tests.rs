use super::*;

const OBJECT_NAMES: [&str; 3] = ["First", "Second", "Third"];
const MOVED_POSITION: Vec3 = Vec3::new(4.0, 5.0, 6.0);

fn make_world() -> World {
    let mut world = World::new();
    world.init_resource::<EditorState>();
    world.init_resource::<SceneFiles>();
    world.init_resource::<PlaySnapshot>();
    world.init_resource::<Time<Virtual>>();
    // The names give each test object a distinct, checkable order.
    for name in OBJECT_NAMES {
        let name = Name::new(name);
        let transform = Transform::default();
        world.spawn((name, ObjectKind::Cube, transform));
    }
    world
}

fn press_play(world: &mut World) {
    let mut state = world.resource_mut::<EditorState>();
    state.play_pressed = true;
    update_play(world);
}

fn press_pause(world: &mut World) {
    let mut state = world.resource_mut::<EditorState>();
    state.pause_pressed = true;
    update_play(world);
}

fn move_objects(world: &mut World) {
    let mut query = world.query::<&mut Transform>();
    // Every object moves so that any missed restore shows up.
    for mut transform in query.iter_mut(world) {
        transform.translation = MOVED_POSITION;
    }
}

fn read_objects(world: &mut World) -> Vec<(Entity, Name, Transform)> {
    let mut query = world.query::<(Entity, &Name, &Transform)>();
    let mut objects = Vec::new();
    // The test world contains only the objects made by make_world.
    for (entity, name, transform) in query.iter(world) {
        let name = name.clone();
        objects.push((entity, name, *transform));
    }
    objects
}

fn check_editing(world: &World) -> bool {
    let state = world.resource::<EditorState>();
    state.play_state == PlayState::Editing
}

#[test]
fn restore_play() {
    let mut world = make_world();
    let before = read_objects(&mut world);
    press_play(&mut world);
    move_objects(&mut world);
    let moved = read_objects(&mut world);
    assert_ne!(before, moved);
    press_play(&mut world);
    let after = read_objects(&mut world);
    assert_eq!(before, after);
    let editing = check_editing(&world);
    assert!(editing);
}

#[test]
fn pause_resume() {
    let mut world = make_world();
    press_play(&mut world);
    press_pause(&mut world);
    let time = world.resource::<Time<Virtual>>();
    assert!(time.is_paused());
    let state = world.resource::<EditorState>();
    assert!(state.play_state == PlayState::Paused);
    press_pause(&mut world);
    let time = world.resource::<Time<Virtual>>();
    assert!(!time.is_paused());
    press_pause(&mut world);
    press_play(&mut world);
    let time = world.resource::<Time<Virtual>>();
    assert!(!time.is_paused());
    let editing = check_editing(&world);
    assert!(editing);
}

#[test]
fn ignore_pause() {
    let mut world = make_world();
    press_pause(&mut world);
    let time = world.resource::<Time<Virtual>>();
    assert!(!time.is_paused());
    let editing = check_editing(&world);
    assert!(editing);
}
