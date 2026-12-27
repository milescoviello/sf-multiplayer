use std::error::Error;
use std::sync::Arc;

use glam::Vec2;
use sf_maps::draw::Art;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::painter::Painter;
use crate::render::{Gpu, view_of};

const LEVELS: u32 = 124;
const ZOOM_PER_LINE: f32 = 1.1;
const PIXELS_PER_LINE: f64 = 40.0;

struct Open {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    painter: Painter,
}

struct Viewer {
    art: Art,
    level: u32,
    open: Option<Open>,
    dragging: bool,
    cursor: Vec2,
    error: Option<Box<dyn Error>>,
}

pub fn run(art: Art, level: u32) -> Result<(), Box<dyn Error>> {
    let mut viewer = Viewer { art, level, open: None, dragging: false, cursor: Vec2::ZERO, error: None };
    EventLoop::new()?.run_app(&mut viewer)?;
    viewer.error.map_or(Ok(()), Err)
}

impl Open {
    fn new(events: &ActiveEventLoop) -> Result<Self, Box<dyn Error>> {
        let window = Arc::new(events.create_window(Window::default_attributes().with_title("Stick Fight"))?);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let surface = instance.create_surface(window.clone())?;
        let (gpu, adapter) = Gpu::open(&instance, Some(&surface))?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("this graphics card cannot draw to the window")?;
        let formats = surface.get_capabilities(&adapter).formats;
        config.format =
            formats.into_iter().find(|format| format.remove_srgb_suffix() == *format).unwrap_or(config.format);
        surface.configure(&gpu.device, &config);
        Ok(Self { window, surface, painter: Painter::new(gpu, config.format), config })
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.surface.configure(&self.painter.gpu.device, &self.config);
        self.window.request_redraw();
    }

    fn paint(&mut self) {
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                self.painter.paint(&view_of(&frame.texture), [self.config.width, self.config.height]);
                self.painter.gpu.queue.present(frame);
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.painter.gpu.device, &self.config);
                self.window.request_redraw();
            }
            _ => {}
        }
    }

    fn units_per_pixel(&self) -> f32 {
        let height = self.config.height as f32;
        2.0 * self.painter.view.half_height(self.config.width as f32 / height) / height
    }
}

impl Viewer {
    fn load(&mut self) -> Result<(), Box<dyn Error>> {
        let Some(open) = &mut self.open else { return Ok(()) };
        let scene = self.art.scene(self.level)?;
        open.painter.show(&self.art, &scene);
        open.window.set_title(&format!("Stick Fight, level {}", self.level));
        open.window.request_redraw();
        Ok(())
    }

    fn press(&mut self, key: KeyCode, events: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        let Some(open) = &mut self.open else { return Ok(()) };
        match key {
            KeyCode::Escape => events.exit(),
            KeyCode::ArrowRight | KeyCode::ArrowLeft => {
                let step = if key == KeyCode::ArrowRight { 0 } else { LEVELS - 2 };
                self.level = (self.level + step) % LEVELS + 1;
                self.load()?;
            }
            KeyCode::KeyE => open.painter.with_effects = !open.painter.with_effects,
            KeyCode::KeyR => open.painter.view = crate::view::View::new(),
            KeyCode::F11 => {
                let full = open.window.fullscreen().is_none().then_some(Fullscreen::Borderless(None));
                open.window.set_fullscreen(full);
            }
            _ => {}
        }
        if let Some(open) = &self.open {
            open.window.request_redraw();
        }
        Ok(())
    }

    fn stop_on(&mut self, result: Result<(), Box<dyn Error>>, events: &ActiveEventLoop) {
        if let Err(error) = result {
            self.error = Some(error);
            events.exit();
        }
    }
}

impl ApplicationHandler for Viewer {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        let opened = Open::new(events).and_then(|open| {
            self.open = Some(open);
            self.load()
        });
        self.stop_on(opened, events);
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.open else { return };
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) => open.resize(size.width, size.height),
            WindowEvent::RedrawRequested => open.paint(),
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                self.dragging = state == ElementState::Pressed;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let cursor = Vec2::new(position.x as f32, position.y as f32);
                if self.dragging {
                    open.painter.view.center += (cursor - self.cursor) * open.units_per_pixel();
                    open.window.request_redraw();
                }
                self.cursor = cursor;
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, lines) => lines,
                    MouseScrollDelta::PixelDelta(moved) => (moved.y / PIXELS_PER_LINE) as f32,
                };
                open.painter.view.zoom *= ZOOM_PER_LINE.powf(lines);
                open.window.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    let result = self.press(key, events);
                    self.stop_on(result, events);
                }
            }
            _ => {}
        }
    }
}
