use std::error::Error;
use std::path::PathBuf;

use sf_maps::draw::{Art, Look, Scene, SpriteLook};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::painter::{Loose, Painter, Shown};
use crate::picture;
use crate::render::{RuntimeNumbers, sprite_properties_hash, view_of};
use crate::window::Screen;

const SIZE: [u32; 2] = [1920, 1080];
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const NOISE_SEED: i32 = 1234;
const STAGES: [(&str, Shown); 2] = [("plain", Shown::Scene), ("screen", Shown::Screen)];

struct Open {
    screen: Screen,
    painter: Painter,
    target: wgpu::Texture,
    to_screen: wgpu::util::TextureBlitter,
}

struct Pictures {
    art: Art,
    folder: PathBuf,
    levels: std::vec::IntoIter<u32>,
    open: Option<Open>,
    result: Result<(), Box<dyn Error>>,
}

pub fn save(art: Art, folder: PathBuf, levels: Vec<u32>) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(&folder)?;
    let mut pictures = Pictures { art, folder, levels: levels.into_iter(), open: None, result: Ok(()) };
    EventLoop::new()?.run_app(&mut pictures)?;
    pictures.result
}

pub fn recorded_numbers(table: &str, art: &Art, scene: &Scene) -> Result<RuntimeNumbers, Box<dyn Error>> {
    let mut numbers = RuntimeNumbers::in_our_order(art);
    let lines: Vec<Vec<&str>> = table.lines().map(|line| line.split('\t').collect()).collect();
    if lines.len() != scene.drawables.len() {
        return Err(format!("{} objects in the recording, {} in the level", lines.len(), scene.drawables.len()).into());
    }
    for (line, drawable) in lines.iter().zip(&scene.drawables) {
        let [name, _, mesh, texture, hash, ref place @ ..] = line[..] else {
            return Err("a line without its five parts".into());
        };
        if let Some(place) = place.first() {
            numbers.places_in_the_list.insert(drawable.node, place.parse()?);
        }
        if name != scene.nodes[drawable.node].name {
            return Err(format!("{name} in the recording, {} in the level", scene.nodes[drawable.node].name).into());
        }
        match &drawable.look {
            Look::Mesh(Some(own)) if mesh != "-" => {
                numbers.meshes.insert(*own, mesh.parse()?);
            }
            Look::Sprite(SpriteLook { sprite: Some(sprite), .. }) if texture != "-" => {
                let (texture, hash) = (texture.parse()?, hash.parse::<u32>()?);
                let others = scene.other_sprites.get(&drawable.node).into_iter().flatten().flatten();
                let mut images = [sprite].into_iter().chain(others).filter_map(|own| art.sprites()[*own].image);
                let size = |image: usize| [art.images()[image].width, art.images()[image].height];
                let Some(shown) = images.find(|image| sprite_properties_hash(texture, size(*image)) == hash) else {
                    return Err(format!("the engine has another hash for {name}").into());
                };
                numbers.textures.insert(shown, texture);
            }
            _ => {}
        }
    }
    Ok(numbers)
}

impl Open {
    fn new(events: &ActiveEventLoop, art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let size = PhysicalSize::new(SIZE[0], SIZE[1]);
        let look = Window::default_attributes().with_title("Stick Fight, pictures").with_inner_size(size);
        let (mut screen, gpu) = Screen::open(events, look)?;
        screen.config.present_mode = wgpu::PresentMode::AutoNoVsync;
        screen.surface.configure(&gpu.device, &screen.config);
        let to_screen = wgpu::util::TextureBlitter::new(&gpu.device, screen.config.format);
        let painter = Painter::new(gpu, FORMAT, art, Some(NOISE_SEED))?;
        Ok(Self { screen, target: painter.gpu.target(SIZE, FORMAT), painter, to_screen })
    }

    fn show(&self) {
        let gpu = &self.painter.gpu;
        let (wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame)) =
            self.screen.surface.get_current_texture()
        else {
            return;
        };
        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.to_screen.copy(&gpu.device, &mut encoder, &view_of(&self.target), &view_of(&frame.texture));
        gpu.queue.submit([encoder.finish()]);
        gpu.queue.present(frame);
    }
}

impl Pictures {
    fn next(&mut self) -> Result<bool, Box<dyn Error>> {
        let (Some(open), Some(level)) = (&mut self.open, self.levels.next()) else { return Ok(false) };
        // Particles are random even in the first frame, so the game's own pictures leave them out as well.
        let scene = Scene { particles: Vec::new(), ..self.art.room_or_map(level)? };
        let numbers = self.folder.join(format!("{level}-numbers.tsv"));
        if numbers.exists() {
            open.painter.recorded_numbers =
                Some(recorded_numbers(&std::fs::read_to_string(numbers)?, &self.art, &scene)?);
        }
        open.painter.show(&self.art, &scene, self.art.gravity()?);
        open.painter.step(0.0);
        for (name, shown) in STAGES {
            open.painter.shown = shown;
            let recording = open.painter.paint(SIZE, &[], &Loose::default());
            open.painter.keep_in(&open.target, recording);
            let pixels = picture::pixels(&open.painter.gpu, &open.target)?;
            picture::save(&self.folder.join(format!("{level}-{name}.png")), SIZE, &pixels)?;
        }
        open.show();
        Ok(true)
    }
}

impl ApplicationHandler for Pictures {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.open.is_none() {
            match Open::new(events, &mut self.art) {
                Ok(open) => self.open = Some(open),
                Err(error) => {
                    self.result = Err(error);
                    events.exit();
                }
            }
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        match self.next() {
            Ok(true) => events.set_control_flow(ControlFlow::Poll),
            Ok(false) => events.exit(),
            Err(error) => {
                self.result = Err(error);
                events.exit();
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) => {
                if let Some(Open { screen, painter, .. }) = &mut self.open {
                    (screen.config.width, screen.config.height) = (size.width.max(1), size.height.max(1));
                    screen.surface.configure(&painter.gpu.device, &screen.config);
                }
            }
            _ => {}
        }
    }
}
