mod window_app;

const START_MESSAGE: &str = "Game editor started.";

fn print_start() {
    println!("{START_MESSAGE}");
}

fn main() {
    print_start();
    window_app::run_editor();
}
