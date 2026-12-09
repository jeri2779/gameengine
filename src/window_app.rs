use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

const WINDOW_TITLE: &str = "GameEngine";

struct EngineApp {
    window: Option<Window>,
}

pub fn run_editor() {
    let loop_result = EventLoop::new();
    let event_loop = loop_result.expect("Failed to create the event loop.");
    let mut engine_app = EngineApp { window: None };
    let run_result = event_loop.run_app(&mut engine_app);
    run_result.expect("Failed to run the editor.");
}

fn create_window(event_loop: &ActiveEventLoop) -> Window {
    let attributes = Window::default_attributes();
    let attributes = attributes.with_title(WINDOW_TITLE);
    let window_result = event_loop.create_window(attributes);
    let window = window_result.expect("Failed to create the editor window.");
    window
}

impl ApplicationHandler for EngineApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let has_window = self.window.is_some();
        if has_window {
            return;
        }

        let window = create_window(event_loop);
        self.window = Some(window);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if let WindowEvent::CloseRequested = event {
            event_loop.exit();
        }
    }
}
