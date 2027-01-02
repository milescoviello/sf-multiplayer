use std::collections::HashMap;
use std::error::Error;
use std::path::{Path, PathBuf};

use glam::Affine3A;
use sf_maps::draw::{Art, Look, Scene, SpriteLook};
use sf_maps::editor::read_custom_level;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::custom_map;
use crate::painter::{Loose, Painter, Shown};
use crate::picture;
use crate::render::{PictureOfAMap, Recording, RuntimeNumbers, sprite_properties_hash, view_of};
use crate::weapons::{Model, Thing};
use crate::window::{Album, Screen};

pub const SIZE: [u32; 2] = [1920, 1080];
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const NOISE_SEED: i32 = 1234;
const STAGES: [(&str, Shown); 2] = [("plain", Shown::Scene), ("screen", Shown::Screen)];

pub struct PictureWindow {
    screen: Screen,
    pub painter: Painter,
    target: wgpu::Texture,
    to_screen: wgpu::util::TextureBlitter,
}

struct Pictures {
    art: Art,
    folder: PathBuf,
    levels: std::vec::IntoIter<String>,
    open: Option<PictureWindow>,
    result: Result<(), Box<dyn Error>>,
}

pub fn save(art: Art, folder: PathBuf, levels: Vec<String>) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(&folder)?;
    let mut pictures = Pictures { art, folder, levels: levels.into_iter(), open: None, result: Ok(()) };
    EventLoop::new()?.run_app(&mut pictures)?;
    pictures.result
}

fn scene_of(art: &mut Art, level: &str) -> Result<(String, Scene), Box<dyn Error>> {
    if let Ok(number) = level.parse() {
        return Ok((level.to_owned(), art.room_or_map(number)?));
    }
    let folder = Path::new(level);
    let map = read_custom_level(&std::fs::read(folder.join("Level.bin"))?)?;
    Ok((folder.file_name().unwrap_or_default().to_string_lossy().into_owned(), custom_map::scene(art, &map)?))
}

fn recorded_numbers(table: &str, art: &Art, scene: &Scene) -> Result<RuntimeNumbers, Box<dyn Error>> {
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

impl Album {
    pub fn numbers(&self, level: u32, art: &Art, scene: &Scene) -> Result<Option<RuntimeNumbers>, Box<dyn Error>> {
        let name = self.recording.file_stem().unwrap_or_default().to_string_lossy();
        let recorded = |what: String| self.recording.with_file_name(format!("{name}-{level}-{what}.tsv"));
        let numbers = recorded("numbers".into());
        if !numbers.exists() {
            return Ok(None);
        }
        let mut numbers = recorded_numbers(&std::fs::read_to_string(numbers)?, art, scene)?;
        for (picture, is_next) in self.frames.iter().flat_map(|frame| [(*frame, false), (*frame, true)]) {
            let of = PictureOfAMap { picture, is_next };
            if let Some(places) = file_with_the_places(&self.recording, level, of) {
                let places = recorded_places(&std::fs::read_to_string(places)?, scene)?;
                numbers.places_by_picture.insert(of, places);
            }
        }
        Ok(Some(numbers))
    }
}

impl Album {
    pub fn order_what_is_in_hands(&self, frame: usize, models: &mut [(Model, Affine3A)]) -> Result<(), Box<dyn Error>> {
        let name = self.recording.file_stem().unwrap_or_default().to_string_lossy();
        let places = self.recording.with_file_name(format!("{name}-hands-places-{frame}.tsv"));
        if places.exists() {
            put_in_the_order_of(&recorded_places_in_hands(&std::fs::read_to_string(places)?)?, models);
        }
        Ok(())
    }
}

fn file_with_the_places(recording: &Path, level: u32, of: PictureOfAMap) -> Option<PathBuf> {
    let name = recording.file_stem()?.to_string_lossy();
    let file = |copy: &str| recording.with_file_name(format!("{name}-{level}-places-{}{copy}.tsv", of.picture));
    let copies: &[&str] = if of.is_next { &["-next", ""] } else { &[""] };
    copies.iter().map(|copy| file(copy)).find(|file| file.exists())
}

fn recorded_places_in_hands(table: &str) -> Result<HashMap<Model, i32>, Box<dyn Error>> {
    let places = table.lines().map(|line| {
        let words: Vec<&str> = line.split('\t').collect();
        let [weapon, node, place] = words[..] else { return Err(format!("no weapon, part and place: {line}").into()) };
        Ok((Model::Part { of: Thing::InHand(weapon.parse()?), node: node.parse()? }, place.parse()?))
    });
    places.collect()
}

fn put_in_the_order_of(places: &HashMap<Model, i32>, models: &mut [(Model, Affine3A)]) {
    let weapon = |model: &Model| match model {
        Model::Part { of: Thing::InHand(weapon), .. } => Some(*weapon),
        _ => None,
    };
    for pieces in models.chunk_by_mut(|(a, _), (b, _)| weapon(a).is_some() && weapon(a) == weapon(b)) {
        pieces.sort_by_key(|(model, _)| places.get(model).copied());
    }
}

fn recorded_places(table: &str, scene: &Scene) -> Result<HashMap<usize, i32>, Box<dyn Error>> {
    let places: Vec<i32> = table.lines().map(str::parse).collect::<Result<_, _>>()?;
    if places.len() != scene.drawables.len() {
        return Err(format!("{} places in the recording, {} in the level", places.len(), scene.drawables.len()).into());
    }
    Ok(scene.drawables.iter().map(|drawable| drawable.node).zip(places).collect())
}

impl PictureWindow {
    pub fn open(events: &ActiveEventLoop, art: &mut Art, [width, height]: [u32; 2]) -> Result<Self, Box<dyn Error>> {
        let size = PhysicalSize::new(width, height);
        let look = Window::default_attributes().with_title("Stick Fight, pictures").with_inner_size(size);
        let (mut screen, gpu) = Screen::open(events, look)?;
        screen.config.present_mode = wgpu::PresentMode::AutoNoVsync;
        screen.surface.configure(&gpu.device, &screen.config);
        let to_screen = wgpu::util::TextureBlitter::new(&gpu.device, screen.config.format);
        let painter = Painter::new(gpu, FORMAT, art, Some(NOISE_SEED))?;
        Ok(Self { screen, target: painter.gpu.target([width, height], FORMAT), painter, to_screen })
    }

    pub fn keep(&mut self, recording: Recording) -> Result<Vec<u8>, Box<dyn Error>> {
        self.painter.keep_in(&self.target, recording);
        picture::pixels(&self.painter.gpu, &self.target)
    }

    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        let Self { screen, painter, .. } = self;
        (screen.config.width, screen.config.height) = (size.width.max(1), size.height.max(1));
        screen.surface.configure(&painter.gpu.device, &screen.config);
    }

    pub fn show(&self) {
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
        let (name, scene) = scene_of(&mut self.art, &level)?;
        let scene = Scene { particles: Vec::new(), ..scene };
        let numbers = self.folder.join(format!("{name}-numbers.tsv"));
        if numbers.exists() {
            open.painter.recorded_numbers =
                Some(recorded_numbers(&std::fs::read_to_string(numbers)?, &self.art, &scene)?);
        }
        open.painter.show(&self.art, &scene, self.art.gravity()?);
        open.painter.step(0.0);
        for (stage, shown) in STAGES {
            open.painter.shown = shown;
            let recording = open.painter.paint(SIZE, &[], &Loose::default());
            let pixels = open.keep(recording)?;
            picture::save(&self.folder.join(format!("{name}-{stage}.png")), SIZE, &pixels)?;
        }
        open.show();
        Ok(true)
    }
}

impl ApplicationHandler for Pictures {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.open.is_none() {
            match PictureWindow::open(events, &mut self.art, SIZE) {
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
                if let Some(open) = &mut self.open {
                    open.resize(size);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::draw::{Drawable, Look, Scene};

    use glam::Affine3A;

    use super::{PictureOfAMap, file_with_the_places, put_in_the_order_of, recorded_places, recorded_places_in_hands};
    use crate::weapons::{Model, Thing};

    #[test]
    fn the_pieces_of_a_weapon_go_in_the_order_of_the_recording() {
        let part = |weapon, node| Model::Part { of: Thing::InHand(weapon), node };
        let places = recorded_places_in_hands("58\t5\t253\n58\t9\t3\n58\t10\t0\n").expect("three places");
        let mut models =
            [Model::Crown, part(58, 5), part(58, 9), part(58, 10), part(4, 1)].map(|model| (model, Affine3A::IDENTITY));
        put_in_the_order_of(&places, &mut models);
        assert_eq!(models.map(|(model, _)| model), [Model::Crown, part(58, 10), part(58, 9), part(58, 5), part(4, 1)]);
    }

    #[test]
    fn a_second_copy_of_a_map_has_places_of_its_own() {
        let folder = std::env::temp_dir().join(format!("sf-places-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let write = |name: &str| std::fs::write(folder.join(name), "").expect("a file");
        write("duel-9-places-330.tsv");
        write("duel-9-places-610.tsv");
        write("duel-9-places-610-next.tsv");
        let found = [(330, false), (330, true), (610, false), (610, true), (810, true)].map(|(picture, is_next)| {
            let of = PictureOfAMap { picture, is_next };
            file_with_the_places(&folder.join("duel.play"), 9, of)
                .map(|file| file.file_name().expect("a name").to_owned())
        });
        std::fs::remove_dir_all(&folder).expect("the folder goes");
        let [first, last] = ["duel-9-places-330.tsv", "duel-9-places-610.tsv"].map(|name| Some(name.into()));
        assert_eq!(found, [first.clone(), first, last, Some("duel-9-places-610-next.tsv".into()), None]);
    }

    #[test]
    fn every_drawn_object_gets_its_place_in_the_list_of_the_picture() {
        let drawable = |node| Drawable {
            node,
            enabled: true,
            look: Look::Mesh(None),
            materials: vec![],
            layer: 0,
            order: 0,
            place_in_file: 0,
        };
        let scene = Scene { drawables: vec![drawable(4), drawable(9)], ..Scene::default() };
        assert_eq!(recorded_places("85\n-1\n", &scene).expect("two places"), [(4, 85), (9, -1)].into());
        assert!(recorded_places("85\n", &scene).is_err());
    }
}
