use std::error::Error;
use std::sync::Arc;
use std::time::Instant;

use glam::Vec2;
use sf_game::{NonStaticOptions, Resolution};
use sf_maps::draw::Art;
use winit::dpi::PhysicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Fullscreen, Window, WindowAttributes};

use super::Album;
use crate::painter::{Loose, Painter};
use crate::picture;
use crate::render::{Gpu, Player, Recording};

pub(super) struct Open {
    pub window: Arc<Window>,
    pub surface: wgpu::Surface<'static>,
    pub adapter: wgpu::Adapter,
    pub config: wgpu::SurfaceConfiguration,
    pub painter: Painter,
    pub last_frame: Instant,
}

pub(crate) struct Screen {
    pub window: Arc<Window>,
    pub surface: wgpu::Surface<'static>,
    pub adapter: wgpu::Adapter,
    pub config: wgpu::SurfaceConfiguration,
}

impl Screen {
    pub fn open(events: &ActiveEventLoop, look: WindowAttributes) -> Result<(Self, Gpu), Box<dyn Error>> {
        let window = Arc::new(events.create_window(look)?);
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
        Ok((Self { window, surface, adapter, config }, gpu))
    }
}

impl Open {
    pub fn new(events: &ActiveEventLoop, art: &mut Art, noise_seed: Option<i32>) -> Result<Self, Box<dyn Error>> {
        let (screen, gpu) = Screen::open(events, Window::default_attributes().with_title("Stick Fight"))?;
        let Screen { window, surface, adapter, config } = screen;
        let painter = Painter::new(gpu, config.format, art, noise_seed)?;
        Ok(Self { window, surface, adapter, config, painter, last_frame: Instant::now() })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.painter.wait();
        self.surface.configure(&self.painter.gpu.device, &self.config);
        self.window.request_redraw();
    }

    pub fn fill_the_screen(&self, does: bool) {
        if self.window.fullscreen().is_some() != does {
            self.window.set_fullscreen(does.then_some(Fullscreen::Borderless(None)));
        }
    }

    pub fn apply_options(&mut self, options: &NonStaticOptions) {
        let Resolution { width, height, .. } = options.resolution;
        if self.window.inner_size() != PhysicalSize::new(width, height) {
            let _ = self.window.request_inner_size(PhysicalSize::new(width, height));
        }
        self.fill_the_screen(options.fullscreen);
        self.painter.enable_antialiasing(options.antialiasing);
        let modes = self.surface.get_capabilities(&self.adapter).present_modes;
        let wanted = if options.vsync_count > 0 { wgpu::PresentMode::Fifo } else { wgpu::PresentMode::Immediate };
        let present_mode =
            modes.iter().find(|mode| **mode == wanted).or(modes.first()).copied().unwrap_or(wgpu::PresentMode::Fifo);
        let config = wgpu::SurfaceConfiguration { width, height, present_mode, ..self.config.clone() };
        if self.config != config {
            self.config = config;
            self.painter.wait();
            self.surface.configure(&self.painter.gpu.device, &self.config);
        }
        self.window.request_redraw();
    }

    pub fn save(
        &mut self,
        album: &Album,
        number: usize,
        players: &[Player],
        mut loose: Loose<'_>,
    ) -> Result<(), Box<dyn Error>> {
        album.order_what_is_in_hands(number, &mut loose.models)?;
        self.painter.draw_in_the_order_of_picture(number);
        let size = [self.config.width, self.config.height];
        let target = self.painter.gpu.target(size, self.config.format);
        let recording = self.painter.paint(size, players, &loose);
        self.painter.keep_in(&target, recording);
        picture::save(
            &album.folder.join(format!("{number}.png")),
            size,
            &picture::pixels(&self.painter.gpu, &target)?,
        )?;
        Ok(())
    }

    pub fn paint(&mut self, players: &[Player], loose: &Loose<'_>) {
        let recording = self.painter.paint([self.config.width, self.config.height], players, loose);
        self.present(recording);
    }

    pub fn present(&mut self, recording: Recording) {
        self.painter.wait();
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => Some(frame),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.painter.gpu.device, &self.config);
                self.window.request_redraw();
                None
            }
            _ => None,
        };
        self.painter.show_in(frame, recording);
    }

    pub fn in_the_picture(&self, cursor: Vec2) -> Vec2 {
        let window = self.window.inner_size();
        let picture = Vec2::new(self.config.width as f32, self.config.height as f32);
        cursor * picture / Vec2::new(window.width.max(1) as f32, window.height.max(1) as f32)
    }

    pub fn place_under(&self, cursor: Vec2) -> Vec2 {
        let middle = Vec2::new(self.config.width as f32, self.config.height as f32) / 2.0;
        let away = (self.in_the_picture(cursor) - middle) * self.units_per_pixel();
        let center = self.painter.view.looks_at();
        Vec2::new(center.y - away.y, center.x - away.x)
    }

    pub fn units_per_pixel(&self) -> f32 {
        let height = self.config.height as f32;
        2.0 * self.painter.view.half_height(self.config.width as f32 / height) / height
    }
}
