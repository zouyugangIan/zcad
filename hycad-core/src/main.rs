use hycad_core::{CadRenderer, RenderError, *};
use winit::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
};

fn main() {
    env_logger::init();

    println!("Hy-CAD Core Renderer - DirectX 12 Mode");

    // Create event loop and window
    let event_loop = EventLoop::new().unwrap();
    let window = std::sync::Arc::new(
        #[allow(deprecated)]
        event_loop
            .create_window(
                winit::window::Window::default_attributes()
                    .with_title("Hy-CAD Renderer (DX12)")
                    .with_inner_size(winit::dpi::LogicalSize::new(800, 600)),
            )
            .unwrap(),
    );

    // Initialize renderer with window (uses new_with_window which handles everything)
    let mut renderer = pollster::block_on(async {
        let mut renderer = CadRenderer::new_with_window(window.clone())
            .await
            .expect("Failed to create renderer");

        // Create some test geometry
        let mut geometry = GeometryData::new();

        // Add a test line
        geometry.add_entity(Entity::Line {
            id: uuid::Uuid::new_v4(),
            start: Point2D::new(-50.0, -25.0),
            end: Point2D::new(50.0, 25.0),
            style: LineStyle {
                color: Color::Index(1), // Red (ACI 1)
                width: 2.0,
                lineweight: Lineweight::Millimeters(0.50),
                line_type: LineType::Solid,
                linetype_name: None,
            },
            layer: "default".to_string(),
        });

        // Add a test circle
        geometry.add_entity(Entity::Circle {
            id: uuid::Uuid::new_v4(),
            center: Point2D::new(0.0, 0.0),
            radius: 30.0,
            style: LineStyle {
                color: Color::Rgb(0, 255, 0), // Green
                width: 1.0,
                lineweight: Lineweight::Millimeters(0.25),
                line_type: LineType::Solid,
                linetype_name: None,
            },
            layer: "default".to_string(),
        });

        renderer.set_geometry(geometry);
        renderer
    });

    // Run event loop
    let window_clone = window.clone();
    #[allow(deprecated)]
    event_loop
        .run(move |event, target| {
            target.set_control_flow(ControlFlow::Wait);

            match event {
                Event::WindowEvent {
                    ref event,
                    window_id,
                } if window_id == window_clone.id() => match event {
                    WindowEvent::CloseRequested => target.exit(),
                    WindowEvent::Resized(physical_size) => {
                        renderer.set_viewport(physical_size.width, physical_size.height);
                    }
                    WindowEvent::RedrawRequested => match renderer.render() {
                        Ok(_) => {}
                        Err(RenderError::Wgpu(hycad_core::SurfaceAcquireError::Lost)) => {
                            let size = window_clone.inner_size();
                            renderer.set_viewport(size.width, size.height);
                        }
                        Err(RenderError::Wgpu(hycad_core::SurfaceAcquireError::OutOfMemory)) => {
                            target.exit()
                        }
                        Err(e) => eprintln!("Render error: {:?}", e),
                    },
                    _ => {}
                },
                Event::AboutToWait => {
                    window_clone.request_redraw();
                }
                _ => {}
            }
        })
        .unwrap();
}
