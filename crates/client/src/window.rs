use std::error::Error;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::Vec2;
use sf_maps::draw::Art;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::keys::{Bindings, Key};
use crate::local::{LOBBY, Local};
use crate::menus::{MenuPage, Menus, with_menu};
use crate::net::Role;
use crate::online::{MapTurn, Online};
use crate::options::{Options, Setting};
use crate::own::OwnSettings;
use crate::painter::{Loose, Painter, Weaponry};
use crate::render::{Gpu, Player, view_of};
use crate::speaker::Speaker;

const LEVELS: u32 = 124;
const ZOOM_PER_LINE: f32 = 1.1;
const PIXELS_PER_LINE: f64 = 40.0;
const LONGEST_FRAME: f32 = 0.1;

struct Open {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    adapter: wgpu::Adapter,
    config: wgpu::SurfaceConfiguration,
    painter: Painter,
    last_frame: Instant,
}

struct Viewer {
    art: Art,
    level: u32,
    online: Option<Online>,
    second: Option<Online>,
    local: Option<Local>,
    menus: Option<Menus>,
    menu_visible: bool,
    speaker: Option<Speaker>,
    options: Options,
    open: Option<Open>,
    dragging: bool,
    cursor: Vec2,
    error: Option<Box<dyn Error>>,
}

impl Viewer {
    fn new(art: Art, level: u32, online: Option<Online>, speaker: Option<Speaker>) -> Self {
        Self {
            art,
            level,
            online,
            second: None,
            local: None,
            menus: None,
            menu_visible: true,
            speaker,
            options: Options::default(),
            open: None,
            dragging: false,
            cursor: Vec2::ZERO,
            error: None,
        }
    }
}

pub fn run(art: Art, level: u32, speaker: Option<Speaker>) -> Result<(), Box<dyn Error>> {
    let mut viewer = Viewer::new(art, level, None, speaker);
    EventLoop::new()?.run_app(&mut viewer)?;
    viewer.error.map_or(Ok(()), Err)
}

pub fn go_online(
    game_data: &Path,
    lobby: (SocketAddr, &str),
    steam_id: u64,
    role: Role,
    speaker: Option<Speaker>,
) -> Result<(), Box<dyn Error>> {
    let mut art = Art::open(game_data)?;
    let online = Online::open(&mut art, game_data, lobby, steam_id, role)?;
    let mut viewer = Viewer::new(art, 0, Some(online), speaker);
    EventLoop::new()?.run_app(&mut viewer)?;
    viewer.error.map_or(Ok(()), Err)
}

pub fn go_local(game_data: &Path, speaker: Option<Speaker>) -> Result<(), Box<dyn Error>> {
    let (local, address) = Local::start(game_data)?;
    let mut art = Art::open(game_data)?;
    let first_id = u64::from(fastrand::u32(1..));
    let mut first = Online::open(&mut art, game_data, (address, LOBBY), first_id, Role::Plays)?;
    first.set_own_settings(OwnSettings { bindings: Bindings::local_first(), ..OwnSettings::default() });
    let mut second = Online::open(&mut art, game_data, (address, LOBBY), first_id.wrapping_add(1), Role::Plays)?;
    second.set_own_settings(OwnSettings {
        bindings: Bindings::local_second(),
        gamepad: false,
        aim_from_movement: true,
    });
    let mut viewer = Viewer::new(art, 0, Some(first), speaker);
    viewer.second = Some(second);
    viewer.local = Some(local);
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
        Ok(Self {
            window,
            surface,
            adapter,
            painter: Painter::new(gpu, config.format),
            config,
            last_frame: Instant::now(),
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.surface.configure(&self.painter.gpu.device, &self.config);
        self.window.request_redraw();
    }

    fn apply_options(&mut self, options: &Options) {
        if let Some([width, height]) = options.resolution() {
            let _ = self.window.request_inner_size(PhysicalSize::new(width, height));
            self.config.width = width;
            self.config.height = height;
        }
        let fullscreen = options.fullscreen();
        if self.window.fullscreen().is_some() != fullscreen {
            self.window.set_fullscreen(fullscreen.then_some(Fullscreen::Borderless(None)));
        }
        let capabilities = self.surface.get_capabilities(&self.adapter);
        let wanted = if options.vsync() { wgpu::PresentMode::Fifo } else { wgpu::PresentMode::Immediate };
        self.config.present_mode = capabilities
            .present_modes
            .iter()
            .copied()
            .find(|mode| *mode == wanted)
            .or_else(|| capabilities.present_modes.first().copied())
            .unwrap_or(wgpu::PresentMode::Fifo);
        self.surface.configure(&self.painter.gpu.device, &self.config);
        self.painter.with_effects = options.antialiasing();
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

    fn place_under(&self, cursor: Vec2) -> Vec2 {
        let middle = Vec2::new(self.config.width as f32, self.config.height as f32) / 2.0;
        let away = (cursor - middle) * self.units_per_pixel();
        let center = self.painter.view.center;
        Vec2::new(center.y - away.y, center.x - away.x)
    }

    fn units_per_pixel(&self) -> f32 {
        let height = self.config.height as f32;
        2.0 * self.painter.view.half_height(self.config.width as f32 / height) / height
    }
}

impl Viewer {
    fn load(&mut self) -> Result<(), Box<dyn Error>> {
        self.read_level(false)?;
        self.show_level();
        Ok(())
    }

    fn read_level(&mut self, comes_later: bool) -> Result<(), Box<dyn Error>> {
        let Some(open) = &mut self.open else { return Ok(()) };
        let mut scene = match self.level {
            0 => self.art.waiting_room()?,
            level => self.art.scene(level)?,
        };
        if let Some(online) = &mut self.online {
            online.enter(self.level, &mut scene);
        }
        if let Some(second) = &mut self.second {
            let mut other = match self.level {
                0 => self.art.waiting_room()?,
                level => self.art.scene(level)?,
            };
            second.enter(self.level, &mut other);
        }
        let gravity = self.art.gravity()?;
        if comes_later {
            open.painter.prepare(&self.art, &scene, gravity);
        } else {
            open.painter.show(&self.art, &scene, gravity);
        }
        Ok(())
    }

    fn show_level(&mut self) {
        let Some(open) = &mut self.open else { return };
        if let Some(speaker) = &self.speaker {
            speaker.enter_level(self.level);
        }
        open.window.set_title(&format!("Stick Fight, level {}", self.level));
        open.window.request_redraw();
    }

    fn draw(&mut self) -> Result<(), Box<dyn Error>> {
        let Some(open) = &mut self.open else { return Ok(()) };
        let seconds = open.last_frame.elapsed().as_secs_f32().min(LONGEST_FRAME);
        open.last_frame = Instant::now();
        open.painter.step(seconds * self.online.as_ref().map_or(1.0, Online::pace));
        let turn = self.online.as_mut().map(|online| online.step(seconds)).transpose()?.flatten();
        match turn {
            Some(MapTurn::Load(level)) => {
                self.level = level;
                self.read_level(true)?;
            }
            Some(MapTurn::Show) => {
                self.open.iter_mut().for_each(|open| open.painter.change_maps());
                self.show_level();
            }
            None => {}
        }
        if let Some(second) = &mut self.second {
            second.step(seconds)?;
            second.take_noises();
        }
        let shake = self.options.shake();
        let (Some(open), Some(online)) = (&mut self.open, &mut self.online) else {
            self.open
                .iter_mut()
                .for_each(|open| open.paint(&[], with_menu(self.menus.as_ref(), self.menu_visible, Loose::default())));
            return Ok(());
        };
        let moved = online.take_moved();
        if let Some(world) = open.painter.move_objects(&moved).filter(|_| !moved.is_empty()) {
            online.follow(&world);
        }
        for noise in online.take_noises() {
            self.speaker.iter().for_each(|speaker| speaker.make(noise));
        }
        self.speaker.iter().for_each(|speaker| speaker.hum(online.hums()));
        open.painter.slide(online.map_slid_to());
        open.painter.view.shaken_by = online.shaken_by * shake;
        let loose = with_menu(self.menus.as_ref(), self.menu_visible, online.loose());
        open.paint(&online.players_shown(), loose);
        Ok(())
    }

    fn type_or_press(
        &mut self,
        key: KeyCode,
        is_down: bool,
        letters: Option<&str>,
        is_repeated: bool,
        events: &ActiveEventLoop,
    ) -> Result<(), Box<dyn Error>> {
        if let Some(online) = self.online.as_mut().filter(|online| online.plays() && is_down)
            && !(key == KeyCode::Enter && is_repeated)
            && online.press(key, letters)?
        {
            return Ok(());
        }
        self.change_key(Key::Board(key), is_down, events)
    }

    fn change_key(&mut self, key: Key, is_down: bool, events: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        if let Some(online) = self.online.as_mut().filter(|online| online.plays()) {
            online.change_key(key, is_down);
        }
        if let Some(second) = self.second.as_mut().filter(|online| online.plays()) {
            second.change_key(key, is_down);
        }
        match key {
            Key::Board(key) if is_down => self.press(key, events),
            Key::Mouse(MouseButton::Left) => {
                self.dragging = is_down && !self.plays();
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn apply_options(&mut self) {
        let Some(open) = &mut self.open else { return };
        open.apply_options(&self.options);
        if let Some(speaker) = &self.speaker {
            speaker.set_volumes(self.options.volumes());
        }
        if let Some(menus) = &mut self.menus {
            self.options.write_labels(&mut menus.board);
        }
        open.window.request_redraw();
    }

    fn plays(&self) -> bool {
        self.online.as_ref().is_some_and(Online::plays)
    }

    fn press(&mut self, key: KeyCode, events: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        let (plays, is_online) = (self.plays(), self.online.is_some());
        if self.open.is_none() {
            return Ok(());
        }
        match key {
            KeyCode::Escape if self.menus.as_ref().is_some_and(|menus| menus.page() == MenuPage::Options) => {
                if let Some(menus) = &mut self.menus {
                    menus.show_title();
                }
                self.menu_visible = true;
            }
            KeyCode::Escape => events.exit(),
            KeyCode::ArrowRight | KeyCode::ArrowLeft
                if self.menus.as_ref().is_some_and(|menus| menus.page() == MenuPage::Options) =>
            {
                self.options.cycle_selected(key == KeyCode::ArrowRight)?;
                self.apply_options();
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown
                if self.menus.as_ref().is_some_and(|menus| menus.page() == MenuPage::Options) =>
            {
                self.options.select_next(key == KeyCode::ArrowDown);
                self.apply_options();
            }
            KeyCode::ArrowRight | KeyCode::ArrowLeft if !is_online => {
                let step = if key == KeyCode::ArrowRight { 0 } else { LEVELS - 2 };
                self.level = (self.level + step) % LEVELS + 1;
                self.load()?;
            }
            KeyCode::KeyM => self.menu_visible = !self.menu_visible,
            KeyCode::KeyO => {
                if let Some(menus) = &mut self.menus {
                    menus.toggle_options();
                    self.menu_visible = true;
                }
            }
            KeyCode::KeyE if !plays => {
                if let Some(open) = &mut self.open {
                    open.painter.with_effects = !open.painter.with_effects;
                }
            }
            KeyCode::KeyR if !plays => {
                if let Some(open) = &mut self.open {
                    open.painter.view = crate::view::View::default();
                }
            }
            KeyCode::F11 => {
                self.options.cycle(Setting::Fullscreen, true)?;
                self.apply_options();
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
            let (crown, (_, pictures)) = (self.art.crown()?, self.art.makes()?);
            let mut resolutions = open
                .window
                .current_monitor()
                .or_else(|| events.primary_monitor())
                .map(|monitor| {
                    let mut modes: Vec<[u32; 2]> = monitor
                        .video_modes()
                        .map(|mode| {
                            let size = mode.size();
                            [size.width, size.height]
                        })
                        .collect();
                    modes.sort_by_key(|mode| mode[0]);
                    modes.dedup();
                    modes
                })
                .unwrap_or_default();
            if resolutions.is_empty() {
                let size = open.window.inner_size();
                resolutions.push([size.width, size.height]);
            }
            self.menus = Some(Menus::new(&mut self.art)?);
            let painter = &mut self.open.insert(open).painter;
            painter.meet_players(&self.art, &character);
            painter.meet_weapons(&self.art, &character, Weaponry { dropped, present, crown, shots, pictures });
            let menus = self.menus.as_ref().expect("menus");
            let mut boards = vec![&menus.board];
            if let Some(announcer) = self.online.as_ref().and_then(|online| online.props.announcer.as_ref()) {
                let talk = self.online.as_ref().and_then(|online| online.props.talk.as_ref());
                if let Some(talk) = talk {
                    boards.extend(talk.boards());
                }
                boards.push(&announcer.board);
            }
            painter.meet_screens(&self.art, &boards);
            self.options =
                Options::load_default(&mut self.art, &mut self.menus.as_mut().expect("menus").board, resolutions)?;
            self.apply_options();
            self.load()
        });
        self.stop_on(opened, events);
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let result = self.online.as_mut().map_or(Ok(()), Online::receive);
        self.stop_on(result, events);
        if let Some(second) = &mut self.second {
            let result = second.receive();
            self.stop_on(result, events);
        }
        if let Some(open) = &self.open {
            let frame_rate = self.options.framerate();
            if frame_rate > 0 {
                events.set_control_flow(ControlFlow::WaitUntil(
                    open.last_frame + Duration::from_secs_f32(1.0 / frame_rate as f32),
                ));
            } else {
                events.set_control_flow(ControlFlow::Poll);
            }
            open.window.request_redraw();
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::RedrawRequested) {
            let result = self.draw();
            self.stop_on(result, events);
            return;
        }
        let plays = self.plays();
        if self.open.is_none() {
            return;
        }
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) => {
                if let Some(open) = &mut self.open {
                    open.resize(size.width, size.height);
                }
            }
            WindowEvent::Focused(false) => {
                self.online.iter_mut().for_each(Online::let_go_of_all_keys);
                self.second.iter_mut().for_each(Online::let_go_of_all_keys);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let options_click = state == ElementState::Pressed
                    && button == MouseButton::Left
                    && self.menu_visible
                    && self.menus.as_ref().is_some_and(|menus| menus.page() == MenuPage::Options);
                if options_click {
                    let hit = self.open.as_ref().and_then(|open| {
                        let clip =
                            open.painter.view.clip_from_world(open.config.width as f32 / open.config.height as f32);
                        self.menus.as_ref().and_then(|menus| {
                            menus.board.hit_test(self.cursor, clip, [open.config.width, open.config.height])
                        })
                    });
                    if let Some(element) = hit {
                        let result = self.options.cycle_element(element, true).map(|_| self.apply_options());
                        self.stop_on(result, events);
                        return;
                    }
                }
                let result = self.change_key(Key::Mouse(button), state == ElementState::Pressed, events);
                self.stop_on(result, events);
            }
            WindowEvent::CursorMoved { position, .. } => {
                let cursor = Vec2::new(position.x as f32, position.y as f32);
                if let Some(open) = &mut self.open {
                    if self.dragging {
                        open.painter.view.center += (cursor - self.cursor) * open.units_per_pixel();
                        open.window.request_redraw();
                    }
                    let place = open.place_under(cursor);
                    self.online.iter_mut().for_each(|online| online.look_at(place));
                }
                self.cursor = cursor;
            }
            WindowEvent::MouseWheel { delta, .. } if !plays => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, lines) => lines,
                    MouseScrollDelta::PixelDelta(moved) => (moved.y / PIXELS_PER_LINE) as f32,
                };
                if let Some(open) = &mut self.open {
                    open.painter.view.zoom *= ZOOM_PER_LINE.powf(lines);
                    open.window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    let is_down = event.state == ElementState::Pressed;
                    let result = self.type_or_press(key, is_down, event.text.as_deref(), event.repeat, events);
                    self.stop_on(result, events);
                }
            }
            _ => {}
        }
    }
}
