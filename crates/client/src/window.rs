use std::error::Error;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::Vec2;
use sf_maps::draw::Art;
use sf_maps::editor::CustomLevel;
use sf_stage::Frame;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowAttributes, WindowId};

use crate::board::Board;
use crate::keys::Key;
use crate::local::{
    JoinEvent, Joins, KEYBOARD_JOIN_KEYS, LOBBY, Local, LocalDevice, MAX_PLAYERS, presses_of, settings_for,
};
use crate::net::Role;
use crate::online::{MapTurn, Online};
use crate::online_room::OnlineRoom;
use crate::options::{Options, Setting};
use crate::painter::{Loose, Painter, Shown, Weaponry};
use crate::pause_manager::{PauseManager, Request};
use crate::render::{Gpu, Player, view_of};
use crate::replay::Replay;
use crate::speaker::Speaker;
use crate::view::View;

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
    others: Vec<Online>,
    local: Option<Local>,
    devices: Vec<LocalDevice>,
    joins: Option<Joins>,
    game_data: std::path::PathBuf,
    local_ids: u64,
    custom: Option<CustomLevel>,
    custom_name: String,
    replay: Option<Replay>,
    replay_sink: Option<std::net::UdpSocket>,
    pause_manager: Option<PauseManager>,
    online_room: Option<OnlineRoom>,
    speaker: Option<Speaker>,
    options: Options,
    open: Option<Open>,
    dragging: bool,
    cursor: Vec2,
    error: Option<Box<dyn Error>>,
}

impl Viewer {
    fn new(game_data: &Path, art: Art, level: u32, online: Option<Online>, speaker: Option<Speaker>) -> Self {
        Self {
            art,
            level,
            online,
            others: Vec::new(),
            local: None,
            devices: Vec::new(),
            joins: None,
            game_data: game_data.to_path_buf(),
            local_ids: 1_000_000,
            custom: None,
            custom_name: String::new(),
            replay: None,
            replay_sink: None,
            pause_manager: None,
            online_room: None,
            speaker,
            options: Options::default(),
            open: None,
            dragging: false,
            cursor: Vec2::ZERO,
            error: None,
        }
    }
}

pub fn run(game_data: &Path, level: u32, speaker: Option<Speaker>) -> Result<(), Box<dyn Error>> {
    let mut viewer = Viewer::new(game_data, Art::open(game_data)?, level, None, speaker);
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
    let mut viewer = Viewer::new(game_data, art, 0, Some(online), speaker);
    EventLoop::new()?.run_app(&mut viewer)?;
    viewer.error.map_or(Ok(()), Err)
}

pub fn go_replay(game_data: &Path, path: &Path, speaker: Option<Speaker>) -> Result<(), Box<dyn Error>> {
    let mut art = Art::open(game_data)?;
    let sink = std::net::UdpSocket::bind("127.0.0.1:0")?;
    let server = sink.local_addr()?;
    let online = Online::open(&mut art, game_data, (server, "REPLAY"), 0, Role::OnlyWatches)?;
    let replay = Replay::open(path)?;
    let mut viewer = Viewer::new(game_data, art, 0, Some(online), speaker);
    viewer.replay = Some(replay);
    viewer.replay_sink = Some(sink);
    EventLoop::new()?.run_app(&mut viewer)?;
    viewer.error.map_or(Ok(()), Err)
}

pub fn go_local(game_data: &Path, speaker: Option<Speaker>) -> Result<(), Box<dyn Error>> {
    let (local, _) = Local::start(game_data)?;
    let art = Art::open(game_data)?;
    let joins = Joins::new().inspect_err(|error| eprintln!("no gamepads: {error}")).ok();
    let mut viewer = Viewer::new(game_data, art, 0, None, speaker);
    viewer.joins = joins;
    viewer.local = Some(local);
    EventLoop::new()?.run_app(&mut viewer)?;
    viewer.error.map_or(Ok(()), Err)
}

pub fn run_custom(
    game_data: &Path,
    name: &str,
    level: CustomLevel,
    speaker: Option<Speaker>,
) -> Result<(), Box<dyn Error>> {
    let mut viewer = Viewer::new(game_data, Art::open(game_data)?, 0, None, speaker);
    viewer.custom = Some(level);
    name.clone_into(&mut viewer.custom_name);
    EventLoop::new()?.run_app(&mut viewer)?;
    viewer.error.map_or(Ok(()), Err)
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
    fn new(events: &ActiveEventLoop, art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let (screen, gpu) = Screen::open(events, Window::default_attributes().with_title("Stick Fight"))?;
        let Screen { window, surface, adapter, config } = screen;
        let painter = Painter::new(gpu, config.format, art, None)?;
        Ok(Self { window, surface, adapter, config, painter, last_frame: Instant::now() })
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
        self.painter.enable_antialiasing(options.antialiasing());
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
    fn join_local(&mut self, device: LocalDevice) -> Result<(), Box<dyn Error>> {
        if self.local.is_none() || self.devices.len() >= MAX_PLAYERS || self.devices.contains(&device) {
            return Ok(());
        }
        let address = self.local.as_ref().expect("local").address();
        let steam_id = self.local_ids;
        self.local_ids += 1;
        let mut online = Online::open(&mut self.art, &self.game_data, (address, LOBBY), steam_id, Role::Plays)?;
        online.set_own_settings(settings_for(device));
        let mut scene = self.art.room_or_map(self.level)?;
        online.enter(self.level, &mut scene);
        let mut boards = Vec::new();
        boards.extend(self.pause_manager.as_ref().map(|menu| &menu.board));
        boards.extend(self.online_room.as_ref().map(|room| &room.board));
        for player in self.online.iter().chain(self.others.iter()).chain(std::iter::once(&online)) {
            if let Some(announcer) = player.props.announcer.as_ref() {
                if let Some(talk) = player.props.talk.as_ref() {
                    boards.extend(talk.boards());
                }
                boards.push(&announcer.board);
            }
        }
        if let Some(open) = &mut self.open {
            open.painter.meet_screens(&self.art, &boards);
        }
        if self.online.is_none() {
            self.online = Some(online);
        } else {
            self.others.push(online);
        }
        self.devices.push(device);
        Ok(())
    }

    fn leave_local(&mut self, device: LocalDevice) {
        let Some(index) = self.devices.iter().position(|held| *held == device) else { return };
        let leaving = if index == 0 { self.online.as_ref() } else { self.others.get(index - 1) };
        let slot = leaving.and_then(|online| online.own.as_ref().map(|own| own.slot));
        self.devices.remove(index);
        if index == 0 {
            self.online = None;
            if !self.others.is_empty() {
                self.online = Some(self.others.remove(0));
            }
        } else {
            self.others.remove(index - 1);
        }
        if let Some(slot) = slot {
            for online in self.online.iter_mut().chain(self.others.iter_mut()) {
                if online.own.as_ref().is_none_or(|own| own.slot != slot) {
                    online.forget(slot);
                }
            }
        }
    }

    fn join_from_key(&mut self, key: KeyCode, is_down: bool, repeated: bool) -> Result<(), Box<dyn Error>> {
        if !is_down || repeated || self.local.is_none() {
            return Ok(());
        }
        if KEYBOARD_JOIN_KEYS.contains(&key) {
            return self.join_local(LocalDevice::Keyboard);
        }
        let arrows = matches!(key, KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::ArrowUp | KeyCode::ArrowDown);
        let no_pads = self.joins.as_ref().is_none_or(|joins| joins.connected() == 0);
        if arrows && no_pads && !self.devices.contains(&LocalDevice::KeyboardSecond) {
            return self.join_local(LocalDevice::KeyboardSecond);
        }
        Ok(())
    }

    fn for_each_keyboard(&mut self, mut each: impl FnMut(&mut Online)) {
        let keyboard: Vec<usize> = self
            .devices
            .iter()
            .enumerate()
            .filter(|(_, device)| matches!(device, LocalDevice::Keyboard | LocalDevice::KeyboardSecond))
            .map(|(index, _)| index)
            .collect();
        for index in keyboard {
            if index == 0 {
                if let Some(online) = &mut self.online {
                    each(online);
                }
            } else if let Some(online) = self.others.get_mut(index - 1) {
                each(online);
            }
        }
    }

    fn look_at_keyboard(&mut self, place: Vec2) {
        if self.local.is_none() {
            if let Some(online) = &mut self.online {
                online.look_at(place);
            }
            return;
        }
        let Some(index) = self.devices.iter().position(|device| *device == LocalDevice::Keyboard) else { return };
        if index == 0 {
            if let Some(online) = &mut self.online {
                online.look_at(place);
            }
        } else if let Some(online) = self.others.get_mut(index - 1) {
            online.look_at(place);
        }
    }

    fn load(&mut self) -> Result<(), Box<dyn Error>> {
        self.read_level(false)?;
        self.show_level();
        Ok(())
    }

    fn read_level(&mut self, comes_later: bool) -> Result<(), Box<dyn Error>> {
        let Some(open) = &mut self.open else { return Ok(()) };
        if let Some(custom) = &self.custom {
            let scene = self.art.custom_scene(custom)?;
            let gravity = self.art.gravity()?;
            if comes_later {
                open.painter.prepare(&self.art, &scene, gravity);
            } else {
                open.painter.show(&self.art, &scene, gravity);
            }
            return Ok(());
        }
        let mut scene = self.art.room_or_map(self.level)?;
        if let Some(online) = &mut self.online {
            online.enter(self.level, &mut scene);
        }
        for other in &mut self.others {
            let mut other_scene = self.art.room_or_map(self.level)?;
            other.enter(self.level, &mut other_scene);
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
        let title = if self.custom.is_some() {
            format!("Stick Fight, {}", self.custom_name)
        } else {
            format!("Stick Fight, level {}", self.level)
        };
        open.window.set_title(&title);
        open.window.request_redraw();
    }

    fn draw(&mut self) -> Result<(), Box<dyn Error>> {
        let in_menu = self.level == 0 && self.custom.is_none();
        let paused = self.is_paused();
        let pace = self.online.as_ref().map_or(1.0, Online::pace);
        let Some(open) = &mut self.open else { return Ok(()) };
        let seconds = open.last_frame.elapsed().as_secs_f32().min(LONGEST_FRAME);
        open.last_frame = Instant::now();
        self.speaker.iter().for_each(|speaker| speaker.music_state(in_menu, paused, pace));
        if let Some(replay) = &mut self.replay {
            for datagram in replay.step() {
                if let Some(online) = &mut self.online {
                    online.replay_datagram(&datagram)?;
                }
            }
        }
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
        for other in &mut self.others {
            other.step(seconds)?;
            other.take_noises();
        }
        let shake = self.options.shake();
        let mut menu = Vec::new();
        if let (Some(open), Some(own)) = (&mut self.open, &mut self.pause_manager) {
            own.board.fill_the_view(open.config.width as f32 / open.config.height as f32);
            own.update(Frame { seconds: seconds * own.pause_time, unscaled_seconds: seconds });
            menu = own.board.sheets();
            open.painter.is_blurred = own.is_blurred;
        }
        let mut room = Vec::new();
        if let (0, Some(_), Some(own)) = (self.level, &self.local, &mut self.online_room) {
            let torsos = self.online.as_ref().map_or_else(Vec::new, Online::torsos);
            own.update(Frame::of(seconds), &torsos);
            room = own.board.sheets();
        }
        let (Some(open), Some(online)) = (&mut self.open, &mut self.online) else {
            if let Some(open) = &mut self.open {
                open.paint(&[], Loose { menu, sheets: room, ..Loose::default() });
            }
            return Ok(());
        };
        let moved = online.places_on_the_map();
        if let Some(world) = open.painter.move_objects(&moved).filter(|_| !moved.is_empty()) {
            online.follow(&world);
        }
        for noise in online.take_noises() {
            self.speaker.iter().for_each(|speaker| speaker.make(noise));
        }
        self.speaker.iter().for_each(|speaker| speaker.hum(online.hums()));
        open.painter.slide(online.map_slid_to());
        open.painter.view.shaken_by = online.shaken_by * shake;
        let mut loose = Loose { menu, ..online.loose() };
        loose.sheets.extend(room);
        open.paint(&online.players_shown(), loose);
        Ok(())
    }

    fn type_or_press(
        &mut self,
        key: KeyCode,
        is_down: bool,
        letters: Option<&str>,
        is_repeated: bool,
    ) -> Result<(), Box<dyn Error>> {
        if let Some(online) = self.online.as_mut().filter(|online| online.plays() && is_down)
            && !(key == KeyCode::Enter && is_repeated)
            && online.press(key, letters)?
        {
            return Ok(());
        }
        self.change_key(Key::Board(key), is_down)
    }

    fn change_key(&mut self, key: Key, is_down: bool) -> Result<(), Box<dyn Error>> {
        if self.local.is_some() {
            self.for_each_keyboard(|online| online.change_key(key, is_down));
        } else if let Some(online) = self.online.as_mut().filter(|online| online.plays()) {
            online.change_key(key, is_down);
        }
        match key {
            Key::Board(key) if is_down => self.press(key),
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
        if let Some(menu) = &mut self.pause_manager {
            self.options.write_labels(&mut menu.board);
        }
        open.window.request_redraw();
    }

    fn plays(&self) -> bool {
        self.online.as_ref().is_some_and(Online::plays)
    }

    fn press(&mut self, key: KeyCode) -> Result<(), Box<dyn Error>> {
        let is_online = self.online.is_some() || self.local.is_some();
        if self.open.is_none() {
            return Ok(());
        }
        match key {
            KeyCode::Escape => self.pause_manager.iter_mut().for_each(PauseManager::check_keyboard_input),
            KeyCode::ArrowRight | KeyCode::ArrowLeft if !is_online && self.custom.is_none() => {
                let step = if key == KeyCode::ArrowRight { 0 } else { LEVELS - 2 };
                self.level = (self.level + step) % LEVELS + 1;
                self.load()?;
            }
            KeyCode::KeyE if !is_online => {
                if let Some(open) = &mut self.open {
                    open.painter.shown = if open.painter.shown == Shown::Screen { Shown::Scene } else { Shown::Screen };
                }
            }
            KeyCode::KeyR if !is_online => {
                if let Some(open) = &mut self.open {
                    open.painter.view = View::default();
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

    fn is_paused(&self) -> bool {
        self.pause_manager.as_ref().is_some_and(|menu| menu.is_paused)
    }

    fn point_at_the_menu(&mut self) {
        let (Some(open), Some(menu)) = (&self.open, &mut self.pause_manager) else { return };
        let size = [open.config.width, open.config.height];
        let clip_from_menu = View::clip_from_menu(size[0] as f32 / size[1] as f32);
        menu.event_system.point_at(&mut menu.board, self.cursor, clip_from_menu, size);
    }

    fn click_in_the_menu(&mut self, is_down: bool, events: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        self.point_at_the_menu();
        let Some(menu) = &mut self.pause_manager else { return Ok(()) };
        if is_down {
            menu.event_system.press(&mut menu.board);
            return Ok(());
        }
        let clicked = menu.event_system.release(&mut menu.board);
        let request = clicked.and_then(|element| menu.click(element));
        self.do_what_the_menu_asks(request, events)
    }

    fn do_what_the_menu_asks(
        &mut self,
        request: Option<Request>,
        events: &ActiveEventLoop,
    ) -> Result<(), Box<dyn Error>> {
        match request {
            Some(Request::Quit) => events.exit(),
            Some(Request::Restart) => self.restart()?,
            Some(Request::ChangeOption(element)) => {
                self.options.cycle_element(element, true)?;
                self.apply_options();
            }
            None => {}
        }
        Ok(())
    }

    fn restart(&mut self) -> Result<(), Box<dyn Error>> {
        (self.online, self.level) = (None, 0);
        self.others.clear();
        self.devices.clear();
        self.local = Some(Local::start(&self.game_data)?.0);
        let menu = self.art.pause_menu()?;
        let mut pause_manager = PauseManager::new(Board::new(&self.art, menu.screen.clone()), &menu);
        self.options.write_labels(&mut pause_manager.board);
        self.pause_manager = Some(pause_manager);
        self.load()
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
        let opened = Open::new(events, &mut self.art).and_then(|open| {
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
            let menu = self.art.pause_menu()?;
            let mut pause_manager = PauseManager::new(Board::new(&self.art, menu.screen.clone()), &menu);
            pause_manager.is_network_match = self.online.is_some();
            let menu = &mut self.pause_manager.insert(pause_manager).board;
            let painter = &mut self.open.insert(open).painter;
            painter.meet_players(&self.art, &character);
            painter.meet_weapons(&self.art, &character, Weaponry { dropped, present, crown, shots, pictures });
            let online_room = self.online_room.insert(OnlineRoom::new(&mut self.art)?);
            let mut boards = vec![&*menu, &online_room.board];
            if let Some(announcer) = self.online.as_ref().and_then(|online| online.props.announcer.as_ref()) {
                let talk = self.online.as_ref().and_then(|online| online.props.talk.as_ref());
                if let Some(talk) = talk {
                    boards.extend(talk.boards());
                }
                boards.push(&announcer.board);
            }
            painter.meet_screens(&self.art, &boards);
            self.options = Options::load_default(&mut self.art, menu, resolutions)?;
            self.apply_options();
            self.load()
        });
        self.stop_on(opened, events);
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let result = self.online.as_mut().map_or(Ok(()), Online::receive);
        self.stop_on(result, events);
        for index in 0..self.others.len() {
            let result = self.others[index].receive();
            self.stop_on(result, events);
        }
        let pad_events = self.joins.as_mut().map_or(Vec::new(), Joins::events);
        for event in pad_events {
            match event {
                JoinEvent::Pressed(id, button) => {
                    let result = self.join_local(LocalDevice::Pad(id));
                    self.stop_on(result, events);
                    let request =
                        self.pause_manager.as_mut().and_then(|menu| menu.check_controller_input(presses_of(button)));
                    let result = self.do_what_the_menu_asks(request, events);
                    self.stop_on(result, events);
                }
                JoinEvent::Disconnected(id) => self.leave_local(LocalDevice::Pad(id)),
            }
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
                self.others.iter_mut().for_each(Online::let_go_of_all_keys);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if self.is_paused() {
                    if button == MouseButton::Left {
                        let result = self.click_in_the_menu(state == ElementState::Pressed, events);
                        self.stop_on(result, events);
                    }
                    return;
                }
                let result = self.change_key(Key::Mouse(button), state == ElementState::Pressed);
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
                    self.look_at_keyboard(place);
                }
                self.cursor = cursor;
                self.point_at_the_menu();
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
                    let result = self
                        .join_from_key(key, is_down, event.repeat)
                        .and_then(|()| self.type_or_press(key, is_down, event.text.as_deref(), event.repeat));
                    self.stop_on(result, events);
                }
            }
            _ => {}
        }
    }
}
