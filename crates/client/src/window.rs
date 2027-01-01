use std::error::Error;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::Vec2;
use sf_game::aspect_fix::USUAL_MAP_SIZE;
use sf_game::chat_manager::KeysDown;
use sf_game::tmp_input_field::{EventModifiers, KeyEvent};
use sf_game::{Game, NonStaticOptions, OnScreen, Passed, Preferences, Resolution, Script, WeaponSelectionHandler};
use sf_incontrol::{CharacterActions, Input};
use sf_maps::UnityRandom;
use sf_maps::draw::{Art, Scene, Songs};
use sf_maps::editor::CustomLevel;
use sf_protocol::SteamId;
use sf_stage::Frame;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowAttributes, WindowId};

use crate::board::{Board, Sheet};
use crate::bombs::Bombs;
use crate::boss_bars::BossBars;
use crate::bots::{Bots, Guest};
use crate::count_downs::CountDowns;
use crate::event_system::{InputButton, Mouse};
use crate::fight::Fight;
use crate::inputs::Inputs;
use crate::keybinding_button_handler::ActivePlayers;
use crate::link::Role;
use crate::loading_screen::LoadingScreen;
use crate::loading_screen_manager::LoadingRequest;
use crate::local_match::LocalMatch;
use crate::match_view::{MapTurn, MatchView};
use crate::music_handler::Seconds;
use crate::online::Online;
use crate::online_room::OnlineRoom;
use crate::options::Options;
use crate::painter::{Loose, Painter, Shown, Weaponry};
use crate::particles::Obstacles;
use crate::pause_manager::{ActiveDevice, PauseManager, Presses, Request};
use crate::picture;
use crate::pictures::{NOISE_SEED, recorded_numbers};
use crate::render::{Gpu, Player};
use crate::replay::Replay;
use crate::select_me::Pad;
use crate::shields::Shields;
use crate::soundtrack::Soundtrack;
use crate::speaker::Speaker;
use crate::stat_level::StatLevel;
use crate::stopwatch::Stopwatch;
use crate::talk::Talk;
use crate::unity_input::{Key, key_code};
use crate::view::View;
use crate::weapon_choices::WeaponChoices;

const LEVELS: u32 = 124;
const ZOOM_PER_LINE: f32 = 1.1;
const PIXELS_PER_LINE: f64 = 40.0;
const LONGEST_FRAME: f32 = 0.1;
const FRAME_OF_A_RECORDING: f32 = 1.0 / 60.0;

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
    local_match: Option<LocalMatch>,
    game_data: PathBuf,
    custom: Option<CustomLevel>,
    custom_name: String,
    album: Option<Album>,
    stopwatch: Option<Stopwatch>,
    frames_drawn: usize,
    unscaled_seconds: f32,
    replay: Option<Replay>,
    pause_manager: Option<PauseManager>,
    inputs: Inputs,
    mouse: Mouse,
    modifiers: ModifiersState,
    escape_was_pressed: bool,
    online_room: Option<OnlineRoom>,
    loading_screen: Option<LoadingScreen>,
    stat_level: Option<StatLevel>,
    speaker: Option<Speaker>,
    soundtrack: Option<Soundtrack>,
    random: UnityRandom,
    songs: Songs,
    options: Options,
    weapon_choices: WeaponChoices,
    open: Option<Open>,
    dragging: bool,
    cursor: Vec2,
    cursor_is_over_the_window: bool,
    error: Option<Box<dyn Error>>,
}

impl Viewer {
    fn new(game_data: &Path, art: Art, level: u32, online: Option<Online>, speaker: Option<Speaker>) -> Self {
        Self {
            art,
            level,
            online,
            local_match: None,
            game_data: game_data.to_path_buf(),
            custom: None,
            custom_name: String::new(),
            album: None,
            stopwatch: None,
            frames_drawn: 0,
            unscaled_seconds: 0.0,
            replay: None,
            pause_manager: None,
            inputs: Inputs::without_pads(),
            mouse: Mouse::default(),
            modifiers: ModifiersState::empty(),
            escape_was_pressed: false,
            online_room: None,
            loading_screen: None,
            stat_level: None,
            speaker,
            soundtrack: None,
            random: UnityRandom::new(fastrand::i32(..)),
            songs: Songs::default(),
            options: Options::default(),
            weapon_choices: WeaponChoices::default(),
            open: None,
            dragging: false,
            cursor: Vec2::ZERO,
            cursor_is_over_the_window: false,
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
    own: SteamId,
    (role, bot): (Role, Option<Guest>),
    speaker: Option<Speaker>,
) -> Result<(), Box<dyn Error>> {
    let mut art = Art::open(game_data)?;
    let mut online = Online::open(&mut art, game_data, lobby, own, role)?;
    if let Some(bot) = bot {
        online.let_a_bot_play(bot);
    }
    let mut viewer = Viewer::new(game_data, art, 0, Some(online), speaker);
    EventLoop::new()?.run_app(&mut viewer)?;
    viewer.error.map_or(Ok(()), Err)
}

pub fn go_replay(game_data: &Path, path: &Path, speaker: Option<Speaker>) -> Result<(), Box<dyn Error>> {
    let mut art = Art::open(game_data)?;
    let replay = Replay::open(path)?;
    let online = Online::of_a_replay(&mut art, game_data, &replay)?;
    let mut viewer = Viewer::new(game_data, art, 0, Some(online), speaker);
    viewer.replay = Some(replay);
    EventLoop::new()?.run_app(&mut viewer)?;
    viewer.error.map_or(Ok(()), Err)
}

pub fn go_local(game_data: &Path, speaker: Option<Speaker>, bots: Option<Bots>) -> Result<(), Box<dyn Error>> {
    let mut art = Art::open(game_data)?;
    let mut local_match = LocalMatch::open(&mut art, game_data)?;
    local_match.game.stage.has_played = bots.is_some();
    if let Some(bots) = bots {
        local_match.let_bots_play(bots);
    }
    let mut viewer = Viewer::new(game_data, art, 0, None, speaker);
    viewer.inputs = Inputs::with_pads();
    viewer.local_match = Some(local_match);
    viewer.load_weapon_choices()?;
    EventLoop::new()?.run_app(&mut viewer)?;
    viewer.error.map_or(Ok(()), Err)
}

pub struct Album {
    pub recording: PathBuf,
    pub folder: PathBuf,
    pub frames: Vec<usize>,
    pub shows_particles: bool,
    pub menu: Vec<(usize, String)>,
}

fn viewer_of_a_script(game_data: &Path, script: Script) -> Result<Viewer, Box<dyn Error>> {
    const SEED: i32 = 1;
    let mut art = Art::open(game_data)?;
    let mut local_match = LocalMatch::open(&mut art, game_data)?;
    local_match.game.stage.random = UnityRandom::new(SEED);
    local_match.follow_a_script(script);
    let mut viewer = Viewer::new(game_data, art, 0, None, None);
    viewer.local_match = Some(local_match);
    viewer.load_weapon_choices()?;
    Ok(viewer)
}

pub fn go_through_a_match(game_data: &Path, script: Script, album: Album) -> Result<(), Box<dyn Error>> {
    let mut viewer = viewer_of_a_script(game_data, script)?;
    viewer.album = Some(album);
    EventLoop::new()?.run_app(&mut viewer)?;
    viewer.error.map_or(Ok(()), Err)
}

pub fn race_through_a_match(game_data: &Path, script: Script) -> Result<(), Box<dyn Error>> {
    let mut viewer = viewer_of_a_script(game_data, script)?;
    viewer.stopwatch = Some(Stopwatch::default());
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
    fn new(events: &ActiveEventLoop, art: &mut Art, noise_seed: Option<i32>) -> Result<Self, Box<dyn Error>> {
        let (screen, gpu) = Screen::open(events, Window::default_attributes().with_title("Stick Fight"))?;
        let Screen { window, surface, adapter, config } = screen;
        let painter = Painter::new(gpu, config.format, art, noise_seed)?;
        Ok(Self { window, surface, adapter, config, painter, last_frame: Instant::now() })
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.painter.wait();
        self.surface.configure(&self.painter.gpu.device, &self.config);
        self.window.request_redraw();
    }

    fn fill_the_screen(&self, does: bool) {
        if self.window.fullscreen().is_some() != does {
            self.window.set_fullscreen(does.then_some(Fullscreen::Borderless(None)));
        }
    }

    fn apply_options(&mut self, options: &NonStaticOptions) {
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

    fn save(&mut self, path: &Path, players: &[Player], loose: &Loose<'_>) -> Result<(), Box<dyn Error>> {
        let size = [self.config.width, self.config.height];
        let target = self.painter.gpu.target(size, self.config.format);
        let recording = self.painter.paint(size, players, loose);
        self.painter.keep_in(&target, recording);
        picture::save(path, size, &picture::pixels(&self.painter.gpu, &target)?)?;
        Ok(())
    }

    fn paint(&mut self, players: &[Player], loose: &Loose<'_>) {
        let recording = self.painter.paint([self.config.width, self.config.height], players, loose);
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

    fn in_the_picture(&self, cursor: Vec2) -> Vec2 {
        let window = self.window.inner_size();
        let picture = Vec2::new(self.config.width as f32, self.config.height as f32);
        cursor * picture / Vec2::new(window.width.max(1) as f32, window.height.max(1) as f32)
    }

    fn place_under(&self, cursor: Vec2) -> Vec2 {
        let middle = Vec2::new(self.config.width as f32, self.config.height as f32) / 2.0;
        let away = (self.in_the_picture(cursor) - middle) * self.units_per_pixel();
        let center = self.painter.view.looks_at();
        Vec2::new(center.y - away.y, center.x - away.x)
    }

    fn units_per_pixel(&self) -> f32 {
        let height = self.config.height as f32;
        2.0 * self.painter.view.half_height(self.config.width as f32 / height) / height
    }
}

fn played<'a>(
    online: &'a mut Option<Online>,
    local_match: &'a mut Option<LocalMatch>,
) -> Option<(&'a mut MatchView, &'a Game)> {
    match (online, local_match) {
        (Some(online), _) => Some((&mut online.view, &online.game)),
        (None, Some(local_match)) => Some((&mut local_match.view, &local_match.game)),
        (None, None) => None,
    }
}

impl Viewer {
    fn note_where_the_mouse_is(&mut self) {
        let is_over_the_window = self.cursor_is_over_the_window;
        self.online.iter_mut().for_each(|online| online.note_where_the_mouse_is(is_over_the_window));
        self.local_match.iter_mut().for_each(|playing| playing.note_where_the_mouse_is(is_over_the_window));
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
            let scale = custom.map_size_unless_missing().map_or(1.0, |size| size / USUAL_MAP_SIZE);
            open.painter.change_map_size(scale);
            open.painter.view.zoom_of_the_map = scale;
            if comes_later {
                open.painter.prepare(&self.art, &scene, gravity);
            } else {
                open.painter.show(&self.art, &scene, gravity);
            }
            return Ok(());
        }
        let scene = self.art.room_or_map(self.level)?;
        if let Some(album) = &self.album {
            let name = album.recording.file_stem().unwrap_or_default().to_string_lossy();
            let numbers = album.recording.with_file_name(format!("{name}-{}-numbers.tsv", self.level));
            if numbers.exists() {
                let numbers = std::fs::read_to_string(numbers)?;
                open.painter.recorded_numbers = Some(recorded_numbers(&numbers, &self.art, &scene)?);
            }
        }
        if let Some((view, game)) = played(&mut self.online, &mut self.local_match) {
            view.enter(&scene, game);
            let sounds = view.map_sounds.sounds();
            self.speaker.iter().for_each(|speaker| speaker.prepare(sounds.clone()));
        }
        self.songs = scene.songs.clone();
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
        if let Some(soundtrack) = &mut self.soundtrack {
            soundtrack.enter_a_map(&self.songs);
        }
        let title = if self.custom.is_some() {
            format!("Stick Fight, {}", self.custom_name)
        } else {
            format!("Stick Fight, level {}", self.level)
        };
        open.window.set_title(&title);
        open.window.request_redraw();
    }

    fn update_the_music(&mut self, times: &Passed, is_quieted: bool) {
        let Some(speaker) = &self.speaker else { return };
        let view = played(&mut self.online, &mut self.local_match).map(|(view, _)| view);
        let starts = view.is_none_or(|view| view.starts_the_music);
        let random = match (&mut self.online, &mut self.local_match) {
            (Some(online), _) => &mut online.game.stage.random,
            (None, Some(local_match)) => &mut local_match.game.stage.random,
            (None, None) => &mut self.random,
        };
        if self.soundtrack.is_none() {
            self.soundtrack = speaker.take_the_music().map(|(music, curve)| Soundtrack::new(music, curve, random));
            self.soundtrack.iter_mut().for_each(|own| own.set_volumes(self.options.volumes()));
        }
        if let Some(own) = self.soundtrack.as_mut().filter(|own| starts && !own.music.has_started()) {
            own.music.start_music();
        }
        let seconds = Seconds { delta: times.seconds, unscaled: times.unscaled_seconds };
        self.soundtrack.iter_mut().for_each(|own| own.update(speaker, seconds, is_quieted, random));
    }

    fn draw(&mut self) -> Result<(), Box<dyn Error>> {
        let in_menu = self.level == 0 && self.custom.is_none();
        let paused = self.is_paused();
        let pace = self.online.as_ref().map(Online::pace).or(self.local_match.as_ref().map(LocalMatch::pace));
        let pace = pace.unwrap_or(1.0);
        let Some(open) = &mut self.open else { return Ok(()) };
        let since_the_last = open.last_frame.elapsed().as_secs_f32().min(LONGEST_FRAME);
        let seconds = if self.album.is_some() { FRAME_OF_A_RECORDING } else { since_the_last };
        open.last_frame = Instant::now();
        self.unscaled_seconds = seconds;
        if let (Some(replay), Some(online)) = (&mut self.replay, &mut self.online)
            && online.has_a_seat()
        {
            replay.step().iter().for_each(|datagram| online.hear(datagram));
        }
        self.inputs.under_the_mouse = open.place_under(self.cursor);
        self.inputs.begin_a_frame(seconds);
        self.note_where_the_mouse_is();
        let keys_down = KeysDown {
            return_key: self.inputs.unity.key_down(sf_incontrol::KeyCode::Return),
            escape: self.inputs.unity.key_down(sf_incontrol::KeyCode::Escape),
            any: self.inputs.unity.any_key_down(),
        };
        self.online.iter_mut().for_each(|online| online.note_the_keys(keys_down));
        let (inputs, nothing) = (&mut self.inputs, Preferences::new());
        let preferences = self.pause_manager.as_ref().map_or(&nothing, |own| &own.preferences);
        let online = self.online.as_mut().map(|online| online.step(seconds, inputs, preferences));
        let online_turn = online.transpose()?.flatten();
        let turn = online_turn.or_else(|| self.local_match.as_mut()?.step(seconds, inputs, preferences));
        self.look_at_the_whole_map();
        match turn {
            Some(MapTurn::Load(level)) => {
                self.level = level;
                self.read_level(true)?;
            }
            Some(MapTurn::Leave) => self.open.iter_mut().for_each(|open| open.painter.let_the_map_leave()),
            Some(MapTurn::Show) => {
                self.open.iter_mut().for_each(|open| open.painter.change_maps());
                self.show_level();
            }
            None => {}
        }
        let online =
            Passed { seconds: seconds * pace, unscaled_seconds: seconds, realtime_seconds: seconds, pause_time: 1.0 };
        let times = self.local_match.as_ref().map_or(online, LocalMatch::passed);
        self.open.iter_mut().for_each(|open| open.painter.step(times.seconds));
        let asked = self.move_the_camera_rig(&times);
        self.update_the_music(&times, in_menu || paused);
        let shake = self.options.shake();
        let menu = self.update_the_menu(seconds);
        let mut room = Vec::new();
        if let (Some((_, game)), Some(own)) = (played(&mut self.online, &mut self.local_match), &mut self.online_room) {
            own.update(Frame::of(seconds), game);
            room.extend(own.boards().map(|board| board.sheets(None)));
        }
        let mut statistics = None;
        if let (Some((_, game)), Some(own)) = (played(&mut self.online, &mut self.local_match), &mut self.stat_level)
            && let Some(level) = &game.stat_level
        {
            own.update(Frame::of(seconds), level);
            statistics = Some(own.board.sheets(None));
        }
        let (Some(open), Some((view, game))) = (&mut self.open, played(&mut self.online, &mut self.local_match)) else {
            if let Some(open) = &mut self.open {
                open.painter.move_the_particles(times.seconds, None);
                open.paint(&[], &Loose { menu, sheets: room, ..Loose::default() });
            }
            self.end_of_frame();
            return Ok(());
        };
        open.painter.move_maps(&view.maps(game));
        for noise in view.take_noises() {
            self.speaker.iter().for_each(|speaker| speaker.make(noise));
        }
        for level in view.take_lost_boss_weapons() {
            let songs = self.art.songs_of(level)?;
            self.soundtrack.iter_mut().for_each(|soundtrack| soundtrack.boss_weapon_is_gone(songs.clone()));
        }
        let one_shots = view.take_one_shots();
        if let Some(speaker) = &self.speaker {
            speaker.play(one_shots);
            speaker.hum(view.hums());
        }
        open.painter.slide(view.map_slid_to(game));
        open.painter.move_the_particles(times.seconds, Some(&Obstacles::of(&game.stage.scene)));
        open.painter.view.shaken_by = Fight::of(game).shaken_by() * shake;
        let loading = self.loading_screen.as_ref().map(|own| own.board.sheets(None));
        let loose = || {
            let mut loose = Loose { menu: menu.clone(), noise: Some(game.picture_noise), ..view.loose(game) };
            loose.sheets.extend(room.clone().into_iter().chain(statistics.clone()).chain(loading.clone()));
            loose.emitters.extend(self.loading_screen.iter().flat_map(LoadingScreen::emitters));
            loose
        };
        self.frames_drawn += 1;
        if let Some(album) = self.album.as_ref().filter(|album| album.frames.contains(&self.frames_drawn)) {
            let picture = album.folder.join(format!("{}.png", self.frames_drawn));
            open.save(&picture, &view.players_shown(game), &loose())?;
        }
        open.paint(&view.players_shown(game), &loose());
        self.end_of_frame();
        self.do_what_the_loading_screen_asks(&asked)
    }

    fn look_at_the_whole_map(&mut self) {
        if let (Some(open), Some((_, game))) = (&mut self.open, played(&mut self.online, &mut self.local_match)) {
            open.painter.change_map_size(game.manager.last_applied_scale);
            // The recorder of matches holds the camera at the size of a usual map.
            let is_compared = self.album.is_some();
            open.painter.view.zoom_of_the_map = if is_compared { 1.0 } else { game.camera.zoom() };
        }
    }

    fn update_the_menu(&mut self, seconds: f32) -> Arc<[Sheet]> {
        let (Some(open), Some(own)) = (&mut self.open, &mut self.pause_manager) else { return Arc::default() };
        let size = [open.config.width, open.config.height];
        let aspect = size[0] as f32 / size[1] as f32;
        own.board.fill_the_view(aspect);
        own.look_through(View::clip_from_menu(aspect), size);
        own.rights.is_network_match = self.online.is_some();
        let Inputs { manager, unity, .. } = &mut self.inputs;
        self.mouse.position =
            if self.cursor_is_over_the_window { open.in_the_picture(self.cursor) } else { Vec2::splat(-1.0) };
        let devices: Vec<Pad> = manager.devices().map(Pad::from).collect();
        let now = self.frames_drawn + 1;
        let done = self.album.iter().flat_map(|album| &album.menu).filter(|(frame, _)| *frame == now);
        for (_, action) in done {
            if action == "Escape" { self.escape_was_pressed = true } else { own.call_by_name(action) }
        }
        let module = &mut own.event_system.module;
        let submit_and_cancel = module.read_the_actions(manager);
        let direction = module.device(manager).map_or_else(Default::default, |device| device.direction().clone());
        let presses = Presses {
            escape: std::mem::take(&mut self.escape_was_pressed),
            left_mouse_button: unity.mouse_button(0),
            is_typing: self.online.as_ref().is_some_and(Online::is_typing),
            devices: &devices,
            mouse: &std::mem::take(&mut self.mouse),
            active: ActiveDevice { direction: &direction, submit_and_cancel, tick: manager.tick(unity) },
        };
        let pause_time = own.pause_time;
        let frame = Frame { seconds: seconds * pause_time, unscaled_seconds: seconds, pause_time };
        own.begin_a_frame(frame);
        let all: Vec<&mut CharacterActions> = match (&mut self.local_match, &mut self.online) {
            (Some(playing), _) => playing.controller_handler.active_players(),
            (None, Some(online)) => online.hands.iter_mut().map(|hands| &mut hands.actions).collect(),
            (None, None) => vec![],
        };
        own.update(frame, presses, unity, &mut ActivePlayers { manager, all });
        open.painter.is_blurred = own.is_blurred;
        self.local_match.iter_mut().for_each(|playing| playing.pause(own.pause_time, own.is_paused));
        self.online.iter_mut().for_each(|online| online.game.is_paused = own.is_paused);
        own.board.sheets(Some(View::clip_from_menu(aspect)))
    }

    fn move_the_camera_rig(&mut self, passed: &Passed) -> Vec<LoadingRequest> {
        let mut played = played(&mut self.online, &mut self.local_match);
        let is_local = played.as_ref().is_none_or(|(_, game)| game.online_room.shows_the_local_side());
        let scale = played.as_ref().map_or(1.0, |(_, game)| game.manager.last_applied_scale);
        let on_the_screen = played.as_mut().map_or(vec![], |(view, _)| view.take_what_loads());
        let (Some(open), Some(own)) = (&mut self.open, &mut self.loading_screen) else { return vec![] };
        let mut asked = own.update(passed, self.inputs.unity.key_down(sf_incontrol::KeyCode::Return));
        own.look_at_the_local_side(is_local);
        own.stretch_the_bars(scale);
        for what in &on_the_screen {
            own.show(what);
        }
        asked.extend(on_the_screen.contains(&OnScreen::Restarts).then_some(LoadingRequest::RestartGame));
        open.painter.view.slid = own.camera();
        asked
    }

    fn do_what_the_loading_screen_asks(&mut self, asked: &[LoadingRequest]) -> Result<(), Box<dyn Error>> {
        for request in asked {
            match request {
                LoadingRequest::RestartGame => self.restart()?,
                LoadingRequest::ActivateGameOverlayToWebPage(page) => println!("help is at {page}"),
                LoadingRequest::Disconnect => self.online.iter_mut().try_for_each(Online::leave)?,
                LoadingRequest::PlayPart | LoadingRequest::StopPart | LoadingRequest::PlayCrossPart => {}
            }
        }
        Ok(())
    }

    fn end_of_frame(&mut self) {
        self.inputs.unity.end_of_frame();
        self.pause_manager.iter_mut().for_each(PauseManager::end_of_frame);
        self.online_room.iter_mut().for_each(OnlineRoom::end_of_frame);
        self.loading_screen.iter_mut().for_each(|own| own.board.end_of_frame());
        self.stat_level.iter_mut().for_each(|own| own.board.end_of_frame());
    }

    fn type_or_press(&mut self, key: KeyCode, is_down: bool, letters: Option<&str>) -> Result<(), Box<dyn Error>> {
        if let Some(online) = self.online.as_mut().filter(|online| online.plays() && is_down) {
            let held = self.modifiers;
            let modifiers =
                EventModifiers { shift: held.shift_key(), control: held.control_key(), alt: held.alt_key() };
            online.type_a_key(KeyEvent { key_code: key_code(key), character: None, modifiers });
            for letter in letters.unwrap_or_default().chars() {
                online.type_a_key(KeyEvent { key_code: None, character: Some(letter), modifiers });
            }
            if online.is_typing() {
                return Ok(());
            }
        }
        self.change_key(Key::Board(key), is_down)
    }

    fn change_key(&mut self, key: Key, is_down: bool) -> Result<(), Box<dyn Error>> {
        match key {
            Key::Board(key) if is_down => self.press(key),
            Key::Mouse(MouseButton::Left) => {
                self.dragging = is_down && !self.plays();
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn load_weapon_choices(&mut self) -> Result<(), Box<dyn Error>> {
        let text = self.weapon_choices.load()?;
        if let Some(playing) = &mut self.local_match {
            let game = &mut playing.game;
            game.weapon_selection_handler = WeaponSelectionHandler::of_the_game(&game.files.pack, &text)?;
        }
        self.save_the_choices()
    }

    fn save_the_choices(&mut self) -> Result<(), Box<dyn Error>> {
        let handler = self.local_match.as_mut().map(|playing| &mut playing.game.weapon_selection_handler);
        handler.and_then(|handler| handler.saves.take()).map_or(Ok(()), |saves| self.weapon_choices.save(&saves))
    }

    fn update_weapon_choice(&mut self, element: usize, is_on: bool, category: bool) -> Result<(), Box<dyn Error>> {
        let text = self.pause_manager.as_ref().and_then(|menu| menu.board.text_below(element));
        let Some((text, playing)) = text.zip(self.local_match.as_mut()) else { return Ok(()) };
        let handler = &mut playing.game.weapon_selection_handler;
        let own = handler.categories.iter().position(|own| own.category.eq_ignore_ascii_case(&text));
        if let Some(own) = own.filter(|_| category) {
            handler.on_weapon_category_toggle(own, &text, is_on);
        } else {
            handler.on_single_weapon_toggle(&text, is_on);
        }
        self.save_the_choices()
    }

    fn select_weapon(&mut self, element: usize, selected: bool) {
        let geometry = self.pause_manager.as_ref().and_then(|menu| menu.board.selection_geometry(element));
        let Some(((position, width), playing)) = geometry.zip(self.local_match.as_mut()) else { return };
        let handler = &mut playing.game.weapon_selection_handler;
        if selected { handler.on_select(position, width) } else { handler.on_deselect(position) }
    }

    fn check_options(&mut self) {
        let Some(menu) = &mut self.pause_manager else { return };
        let played_with = match (&mut self.online, &mut self.local_match) {
            (Some(online), _) => Some(&mut online.game.options),
            (None, Some(local_match)) => Some(&mut local_match.game.options),
            (None, None) => None,
        };
        self.options.check(&mut menu.preferences, played_with);
        if self.stopwatch.is_some() {
            self.options.lift_the_limits();
        }
        if let Some(soundtrack) = &mut self.soundtrack {
            soundtrack.set_volumes(self.options.volumes());
        }
        let Some(applied) = self.options.applied else { return };
        if let Some((view, game)) = played(&mut self.online, &mut self.local_match) {
            let wins = view.win_counts(game);
            if let Some(announcer) = &mut view.show.props.announcer {
                announcer.toggle_win_counter_visibility(applied.show_wins, &wins);
            }
        }
        self.open.iter_mut().for_each(|open| open.apply_options(&applied));
    }

    fn plays(&self) -> bool {
        self.local_match.is_some() || self.online.as_ref().is_some_and(Online::plays)
    }

    fn press(&mut self, key: KeyCode) -> Result<(), Box<dyn Error>> {
        let is_online = self.online.is_some() || self.local_match.is_some();
        if self.open.is_none() {
            return Ok(());
        }
        match key {
            KeyCode::Escape => self.escape_was_pressed = true,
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
                    let zoom_of_the_map = open.painter.view.zoom_of_the_map;
                    open.painter.view = View { zoom_of_the_map, ..View::default() };
                }
            }
            KeyCode::Enter if self.modifiers.alt_key() => {
                self.open.iter().for_each(|open| open.fill_the_screen(open.window.fullscreen().is_none()));
            }
            _ => {}
        }
        if let Some(open) = &self.open {
            open.window.request_redraw();
        }
        Ok(())
    }

    fn note_the_click(&mut self, button: MouseButton, is_down: bool) {
        let button = match button {
            MouseButton::Left => InputButton::Left,
            MouseButton::Right => InputButton::Right,
            MouseButton::Middle => InputButton::Middle,
            _ => return,
        };
        let went = if is_down { &mut self.mouse.went_down } else { &mut self.mouse.went_up };
        went[button as usize] = true;
    }

    fn is_paused(&self) -> bool {
        self.pause_manager.as_ref().is_some_and(|menu| menu.is_paused)
    }

    fn do_what_the_menu_asks(&mut self, events: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        let mut begins_to_leave = false;
        let requests = self.pause_manager.as_mut().map_or(vec![], PauseManager::take_requests);
        for request in requests {
            match request {
                Request::Quit => events.exit(),
                Request::Restart => self.restart()?,
                Request::CheckOptions => self.check_options(),
                Request::Select(element) => self.select_weapon(element, true),
                Request::Deselect(element) => self.select_weapon(element, false),
                Request::ToggleWeapon { element, on } => self.update_weapon_choice(element, on, false)?,
                Request::ToggleWeaponCategory { element, on } => self.update_weapon_choice(element, on, true)?,
                Request::GoToLevelEditor => {
                    self.online.iter_mut().try_for_each(Online::leave)?;
                    begins_to_leave = true;
                }
                Request::OpenMapSelect | Request::CloseMapSelect => {}
            }
        }
        self.lower_the_sound(begins_to_leave)?;
        let menu = self.pause_manager.as_ref().filter(|_| self.stopwatch.is_none());
        menu.map_or(Ok(()), |menu| self.options.save(&menu.preferences))
    }

    fn lower_the_sound(&mut self, begins: bool) -> Result<(), Box<dyn Error>> {
        let Some(own) = &mut self.pause_manager else { return Ok(()) };
        let music = &mut self.soundtrack;
        let fade_out = || music.as_mut().is_none_or(|own| own.music.fade_out_volume(self.unscaled_seconds));
        if own.lower_sound_then(begins, fade_out) > 0 {
            eprintln!("the level editor has no screen here yet");
            self.soundtrack.iter_mut().for_each(|own| own.music.start_music());
            self.restart()?;
        }
        Ok(())
    }

    fn restart(&mut self) -> Result<(), Box<dyn Error>> {
        (self.online, self.level) = (None, 0);
        self.local_match = Some(LocalMatch::open(&mut self.art, &self.game_data)?);
        self.load_weapon_choices()?;
        self.hang_the_menu()?;
        let camera_rig = self.art.camera_rig()?;
        self.hang_the_loading_screen(&camera_rig)?;
        self.load()?;
        self.check_options();
        Ok(())
    }

    fn hang_the_menu(&mut self) -> Result<(), Box<dyn Error>> {
        let preferences = self.pause_manager.take().map_or_else(|| self.options.load(), |old| Ok(old.preferences))?;
        let menu = self.art.pause_menu()?;
        let mut own = PauseManager::new(Board::new(&self.art, menu.screen.clone()), &menu, preferences);
        own.set_resolutions(self.options.resolutions());
        self.pause_manager = Some(own);
        Ok(())
    }

    fn hang_the_loading_screen(&mut self, camera_rig: &Scene) -> Result<(), Box<dyn Error>> {
        let first_spark = played(&mut self.online, &mut self.local_match).map_or(0, |(view, _)| view.show.sparks());
        self.loading_screen = Some(LoadingScreen::new(&mut self.art, camera_rig, first_spark)?);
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
        let opened = Open::new(events, &mut self.art, self.album.as_ref().map(|_| NOISE_SEED)).and_then(|open| {
            let character = self.art.character()?;
            let (dropped, presents, shots) = (self.art.dropped_weapons()?, self.art.presents()?, self.art.shots()?);
            let (crown, (_, pictures), wings) = (self.art.crown()?, self.art.makes()?, self.art.wings()?);
            let camera_rig = self.art.camera_rig()?;
            let monitor = open.window.current_monitor().or_else(|| events.available_monitors().next());
            let mut resolutions: Vec<Resolution> = monitor.map_or(vec![], |monitor| {
                let modes = monitor.video_modes().map(|mode| Resolution {
                    width: mode.size().width,
                    height: mode.size().height,
                    refresh_rate: (mode.refresh_rate_millihertz() + 500) / 1000,
                });
                modes.collect()
            });
            if resolutions.is_empty() {
                let PhysicalSize { width, height } = open.window.inner_size();
                resolutions.push(Resolution { width, height, refresh_rate: 0 });
            }
            self.options = Options::of_the_monitor(resolutions);
            self.hang_the_loading_screen(&camera_rig)?;
            self.hang_the_menu()?;
            let painter = &mut self.open.insert(open).painter;
            painter.draws_particles |= self.album.as_ref().is_some_and(|album| album.shows_particles);
            painter.meet_players(&self.art, &character);
            let weaponry = Weaponry { dropped, presents, crown, shots, pictures, wings, camera_rig };
            painter.meet_weapons(&self.art, &character, weaponry);
            let online_room = self.online_room.insert(OnlineRoom::new(&mut self.art)?);
            let stat_level = self.stat_level.insert(StatLevel::new(&mut self.art)?);
            let mut boards = vec![&stat_level.board];
            boards.extend(self.pause_manager.iter().map(|own| &own.board));
            boards.extend(online_room.boards().chain(self.loading_screen.iter().map(|own| &own.board)));
            if let Some((view, _)) = played(&mut self.online, &mut self.local_match) {
                let show = &view.show;
                boards.extend(show.props.talk.iter().flat_map(Talk::boards));
                boards.extend(show.props.bombs.iter().flat_map(Bombs::boards));
                boards.extend(show.props.count_downs.iter().flat_map(CountDowns::boards));
                boards.extend(show.props.boss_bars.iter().flat_map(BossBars::boards));
                boards.extend(show.props.shields.iter().flat_map(Shields::boards));
                boards.extend(show.props.announcer.iter().map(|announcer| &announcer.board));
            }
            painter.meet_screens(&self.art, &boards);
            self.check_options();
            self.load()
        });
        self.stop_on(opened, events);
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if let Some(open) = &self.open {
            let frame_rate = self.options.target_frame_rate;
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
            let result = self.draw().and_then(|()| self.do_what_the_menu_asks(events));
            self.stop_on(result, events);
            if let Some(stopwatch) = &mut self.stopwatch {
                stopwatch.picture_is_done(self.level);
                if self.local_match.as_ref().is_none_or(LocalMatch::script_has_ended) {
                    print!("{stopwatch}");
                    events.exit();
                    return;
                }
            }
            if self.album.as_ref().is_some_and(|album| album.frames.iter().all(|frame| *frame <= self.frames_drawn)) {
                events.exit();
            }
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
                self.inputs.unity.let_go();
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::MouseInput { state, button, .. } => {
                self.inputs.unity.change(Key::Mouse(button), state == ElementState::Pressed);
                self.note_the_click(button, state == ElementState::Pressed);
                if self.is_paused() {
                    return;
                }
                let result = self.change_key(Key::Mouse(button), state == ElementState::Pressed);
                self.stop_on(result, events);
            }
            WindowEvent::CursorMoved { position, .. } => {
                let cursor = Vec2::new(position.x as f32, position.y as f32);
                if let Some(open) = self.open.as_mut().filter(|_| self.dragging) {
                    open.painter.view.center += (cursor - self.cursor) * open.units_per_pixel();
                    open.window.request_redraw();
                }
                self.inputs.unity.move_the_mouse(cursor - self.cursor);
                self.cursor = cursor;
                self.cursor_is_over_the_window = true;
            }
            WindowEvent::CursorLeft { .. } => self.cursor_is_over_the_window = false,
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
                    self.inputs.unity.change(Key::Board(key), is_down);
                    let result = self.type_or_press(key, is_down, event.text.as_deref());
                    self.stop_on(result, events);
                }
            }
            _ => {}
        }
    }
}
