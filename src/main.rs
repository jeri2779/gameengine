#![windows_subsystem = "windows"]

mod editor_ui;
mod play_mode;
mod scene_data;
mod scene_file;
mod scene_view;
mod window_app;

fn main() {
    window_app::run_editor();
}
