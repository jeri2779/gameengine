use bevy::prelude::*;

use crate::editor_ui::{EditorState, PlayState};
use crate::scene_data::ObjectKind;
use crate::scene_file::SceneFiles;
use crate::scene_view::GameView;

#[derive(PartialEq)]
enum PlayRequest {
    Start,
    Stop,
    Pause,
}

#[derive(Resource, Default)]
pub struct PlaySnapshot {
    saved_objects: Vec<(Entity, Name, Transform)>,
}

pub fn update_play(world: &mut World) {
    let request = read_request(world);
    clear_pressed(world);
    start_play(world, &request);
    stop_play(world, &request);
    switch_pause(world, &request);
}

fn read_request(world: &World) -> Option<PlayRequest> {
    let files = world.resource::<SceneFiles>();
    let closing = files.is_closing();
    let state = world.resource::<EditorState>();
    let editing = state.play_state == PlayState::Editing;
    if editing && state.play_pressed {
        return Some(PlayRequest::Start);
    }
    if editing {
        return None;
    }
    if state.play_pressed || closing {
        return Some(PlayRequest::Stop);
    }
    if state.pause_pressed {
        return Some(PlayRequest::Pause);
    }
    None
}

fn clear_pressed(world: &mut World) {
    let mut state = world.resource_mut::<EditorState>();
    state.play_pressed = false;
    state.pause_pressed = false;
}

fn start_play(world: &mut World, request: &Option<PlayRequest>) {
    if *request != Some(PlayRequest::Start) {
        return;
    }
    let mut query = world.query_filtered::<(Entity, &Name, &Transform), With<ObjectKind>>();
    let mut objects = Vec::new();
    // Play mode copies every object that exists when the user presses Play.
    for (entity, name, transform) in query.iter(world) {
        let name = name.clone();
        objects.push((entity, name, *transform));
    }
    let mut snapshot = world.resource_mut::<PlaySnapshot>();
    snapshot.saved_objects = objects;
    let game_view = GameView::default();
    world.insert_resource(game_view);
    let mut state = world.resource_mut::<EditorState>();
    state.play_state = PlayState::Playing;
}

fn stop_play(world: &mut World, request: &Option<PlayRequest>) {
    if *request != Some(PlayRequest::Stop) {
        return;
    }
    let mut snapshot = world.resource_mut::<PlaySnapshot>();
    let objects = std::mem::take(&mut snapshot.saved_objects);
    // These copies were taken when the user pressed Play.
    for (entity, name, transform) in objects {
        let mut object = world.entity_mut(entity);
        object.insert((name, transform));
    }
    let mut time = world.resource_mut::<Time<Virtual>>();
    time.unpause();
    let mut state = world.resource_mut::<EditorState>();
    state.play_state = PlayState::Editing;
}

fn switch_pause(world: &mut World, request: &Option<PlayRequest>) {
    if *request != Some(PlayRequest::Pause) {
        return;
    }
    let mut time = world.resource_mut::<Time<Virtual>>();
    time.toggle();
    let paused = time.is_paused();
    let next_state = match paused {
        true => PlayState::Paused,
        false => PlayState::Playing,
    };
    let mut state = world.resource_mut::<EditorState>();
    state.play_state = next_state;
}

#[cfg(test)]
mod tests;
