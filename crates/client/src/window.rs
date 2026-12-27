use std::collections::HashMap;
use std::error::Error;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use glam::Vec2;
use sf_characters::Anatomy;
use sf_maps::draw::Art;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::arena::Arena;
use crate::net::{Connection, Event, PlayerState, Role};
use crate::noises::Noise;
use crate::painter::{Loose, Painter, Weaponry};
use crate::place::Placed;
use crate::render::{Gpu, Player, view_of};
use crate::shots::Shots;
use crate::speaker::Speaker;
use crate::walls::Walls;
use crate::weapons::{Appears, Weapons};

const LEVELS: u32 = 124;
const ZOOM_PER_LINE: f32 = 1.1;
const PIXELS_PER_LINE: f64 = 40.0;
const LONGEST_FRAME: f32 = 0.1;

struct Open {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    painter: Painter,
    last_frame: Instant,
}

struct Watching {
    connection: Connection,
    players: HashMap<u8, PlayerState>,
    colors: Vec<[f32; 4]>,
    weapons: Weapons,
    shots: Shots,
    walls: Walls,
    arena: Arena,
}

struct Viewer {
    art: Art,
    level: u32,
    watching: Option<Watching>,
    speaker: Option<Speaker>,
    open: Option<Open>,
    dragging: bool,
    cursor: Vec2,
    error: Option<Box<dyn Error>>,
}

impl Viewer {
    fn new(art: Art, level: u32, watching: Option<Watching>, speaker: Option<Speaker>) -> Self {
        Self { art, level, watching, speaker, open: None, dragging: false, cursor: Vec2::ZERO, error: None }
    }
}

pub fn run(art: Art, level: u32, speaker: Option<Speaker>) -> Result<(), Box<dyn Error>> {
    let mut viewer = Viewer::new(art, level, None, speaker);
    EventLoop::new()?.run_app(&mut viewer)?;
    viewer.error.map_or(Ok(()), Err)
}

pub fn watch(
    game_data: &Path,
    server: SocketAddr,
    lobby: &str,
    steam_id: u64,
    speaker: Option<Speaker>,
) -> Result<(), Box<dyn Error>> {
    let mut art = Art::open(game_data)?;
    let connection = Connection::open(server, lobby, steam_id, Role::OnlyWatches)?;
    let anatomy = Anatomy::read(&sf_maps::character(game_data)?)?;
    let arena = Arena::new(anatomy, sf_maps::physics_settings(game_data)?);
    let gravity = art.gravity()?;
    let (weapons, shots) = (Weapons::new(&art.dropped_weapons()?, gravity), Shots::new(&art.shots()?, gravity));
    let (players, colors, walls) = (HashMap::new(), art.player_colors()?, Walls::default());
    let watching = Watching { connection, players, colors, weapons, shots, walls, arena };
    let mut viewer = Viewer::new(art, 1, Some(watching), speaker);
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
        Ok(Self { window, surface, painter: Painter::new(gpu, config.format), config, last_frame: Instant::now() })
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.surface.configure(&self.painter.gpu.device, &self.config);
        self.window.request_redraw();
    }

    fn paint(&mut self, players: &[Player], loose: Loose<'_>) {
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                self.painter.paint(&view_of(&frame.texture), [self.config.width, self.config.height], players, loose);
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
        let mut scene = self.art.scene(self.level)?;
        if let Some(watching) = &mut self.watching {
            watching.weapons.lie_on(&mut scene);
            watching.shots.clear();
            watching.walls = Walls::of(&scene, &Placed::of(&scene));
            watching.arena.enter(&watching.walls);
        }
        open.painter.show(&self.art, &scene, self.art.gravity()?);
        if let Some(speaker) = &self.speaker {
            speaker.enter_level(self.level);
        }
        open.window.set_title(&format!("Stick Fight, level {}", self.level));
        open.window.request_redraw();
        Ok(())
    }

    fn receive(&mut self) -> Result<(), Box<dyn Error>> {
        let Some(watching) = &mut self.watching else { return Ok(()) };
        let mut moved = Vec::new();
        let mut noises = Vec::new();
        let events = watching.connection.poll()?;
        for event in events {
            let Some(watching) = &mut self.watching else { return Ok(()) };
            match event {
                Event::Joined { slot } => println!("joined as slot {slot}"),
                Event::Refused => return Err("the server has no such lobby".into()),
                Event::NoSeat => return Err("the lobby has no free seat for spectators".into()),
                Event::MapChanged { scene } => {
                    moved.clear();
                    self.level = scene;
                    self.load()?;
                    if let Some(watching) = &self.watching {
                        watching.connection.map_is_loaded()?;
                    }
                }
                Event::ObjectsMoved { objects, .. } => moved.extend(objects),
                Event::PlayerFired { slot, shots } => {
                    let held = watching.players.get(&slot).and_then(|state| state.weapon.checked_sub(1));
                    for (weapon, shot) in
                        held.into_iter().flat_map(|weapon| shots.iter().map(move |shot| (weapon, shot)))
                    {
                        watching.shots.fire(weapon, slot, *shot);
                        noises.push(Noise::Shot { weapon });
                    }
                }
                Event::PlayerPushed { slot, push } => watching.arena.push(slot, &push),
                Event::PlayerDied { slot } => watching.arena.kill(slot),
                Event::PlayerMoved { slot, state, sent } => {
                    watching.arena.hear(slot, &state, sent);
                    let held = |state: PlayerState| state.weapon.checked_sub(1);
                    let (before, now) = (watching.players.insert(slot, state).and_then(held), held(state));
                    if before != now {
                        noises.extend(before.map(|weapon| Noise::PutAway { weapon }));
                        noises.extend(now.map(|weapon| Noise::Drawn { weapon }));
                    }
                }
                Event::ObjectUpdated(object) => {
                    if !watching.weapons.follow(&object) {
                        moved.push(object);
                    }
                }
                Event::WeaponAppeared(weapon) => {
                    noises.extend(matches!(weapon.appears, Appears::Thrown { .. }).then_some(Noise::Thrown));
                    watching.weapons.add(&weapon);
                }
                Event::WeaponTaken { weapon } => watching.weapons.take(weapon),
                Event::MapWeapons(weapons) => watching.weapons.number(&weapons),
                Event::PlayerLeft { slot } => {
                    watching.players.remove(&slot);
                    watching.arena.leave(slot);
                }
            }
        }
        if let Some(speaker) = &self.speaker {
            for noise in noises {
                speaker.make(noise);
            }
        }
        if let Some(open) = self.open.as_mut().filter(|_| !moved.is_empty())
            && let Some((world, watching)) = open.painter.move_objects(&moved).zip(self.watching.as_mut())
        {
            watching.walls.follow(&world);
            watching.arena.follow(&watching.walls);
        }
        Ok(())
    }

    fn draw(&mut self) {
        let Some(open) = &mut self.open else { return };
        let seconds = open.last_frame.elapsed().as_secs_f32().min(LONGEST_FRAME);
        open.last_frame = Instant::now();
        if let Some(watching) = &mut self.watching {
            watching.arena.step(seconds);
        }
        let players = self.players_shown();
        let Some(open) = &mut self.open else { return };
        open.painter.step(seconds);
        let mut loose = Loose::default();
        if let Some(watching) = &mut self.watching {
            watching.weapons.step(seconds);
            watching.shots.step(seconds, &watching.walls);
            let noises = watching.shots.take_noises();
            if let Some(speaker) = &self.speaker {
                for noise in noises {
                    speaker.make(noise);
                }
            }
            loose.models.extend(watching.weapons.shown().chain(watching.shots.models()));
            loose.emitters.extend(watching.shots.emitters());
            loose.ribbons.extend(watching.shots.ribbons());
        }
        open.paint(&players, loose);
    }

    fn players_shown(&self) -> Vec<Player> {
        let Some(watching) = &self.watching else { return Vec::new() };
        watching
            .players
            .iter()
            .filter_map(|(slot, state)| {
                Some(Player {
                    limbs: watching.arena.limbs(*slot)?,
                    aim: state.aim,
                    weapon: state.weapon.checked_sub(1),
                    color: watching.colors[usize::from(*slot) % watching.colors.len()],
                })
            })
            .collect()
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
            KeyCode::KeyR => open.painter.view = crate::view::View::default(),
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
            let character = self.art.character()?;
            let (dropped, present, shots) = (self.art.dropped_weapons()?, self.art.present()?, self.art.shots()?);
            let painter = &mut self.open.insert(open).painter;
            painter.meet_players(&self.art, &character);
            painter.meet_weapons(&self.art, &character, Weaponry { dropped, present, shots });
            self.load()
        });
        self.stop_on(opened, events);
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let result = self.receive();
        self.stop_on(result, events);
        if let Some(open) = &self.open {
            open.window.request_redraw();
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::RedrawRequested) {
            self.draw();
            return;
        }
        let Some(open) = &mut self.open else { return };
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) => open.resize(size.width, size.height),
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
