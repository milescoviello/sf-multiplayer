use std::error::Error;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use glam::Vec2;
use sf_client::fight::Fight;
use sf_client::inputs::Inputs;
use sf_client::link::{Role, user_with_account};
use sf_client::match_view::MapTurn;
use sf_client::online::Online;
use sf_client::unity_input::Key;
use sf_game::Preferences;
use sf_maps::draw::Art;
use sf_server::{Config, Server};
use sf_world::GameFiles;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

#[path = "../tests/play/line.rs"]
mod line;

use line::Line;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const FRAME: Duration = Duration::from_micros(16_667);

struct Player {
    online: Online,
    inputs: Inputs,
    maps: Vec<u32>,
    places: Vec<[Option<Vec2>; 2]>,
    deaths: [u32; 2],
    was_dead: [bool; 2],
}

impl Player {
    fn new(game_data: &Path, server: SocketAddr, account: u32) -> Result<Self> {
        let mut art = Art::open(game_data)?;
        let online = Online::open(&mut art, game_data, (server, "MAIN"), user_with_account(account), Role::Plays)?;
        let inputs = Inputs::without_pads();
        Ok(Self { online, inputs, maps: vec![], places: vec![], deaths: [0; 2], was_dead: [false; 2] })
    }

    fn attack(&mut self, slot: u8, frame: usize) {
        let fight = Fight::of(&self.online.game);
        let (Some(own), Some(other)) = (fight.neck(slot), fight.neck(1 - slot)) else { return };
        let away = other - own;
        let keys = [
            (Key::Board(KeyCode::KeyD), away.y < -0.7),
            (Key::Board(KeyCode::KeyA), away.y > 0.7),
            (Key::Board(KeyCode::Space), away.x > 1.0 && frame.is_multiple_of(40)),
            (Key::Mouse(MouseButton::Left), frame.is_multiple_of(20)),
        ];
        for (key, is_down) in keys {
            self.inputs.unity.change(key, is_down);
        }
        self.inputs.under_the_mouse = other;
    }

    fn step(&mut self) -> Result<()> {
        let seconds = FRAME.as_secs_f32();
        self.inputs.begin_a_frame(seconds);
        if let Some(MapTurn::Load(level)) = self.online.step(seconds, &mut self.inputs, &Preferences::new())? {
            self.maps.push(level);
        }
        let fight = Fight::of(&self.online.game);
        let is_on = self.online.is_fight_on();
        let lives = |slot: u8| fight.fighter(slot).is_some_and(|fighter| !fighter.info.is_dead);
        self.places.push([0, 1].map(|slot| fight.neck(slot).filter(|_| is_on && lives(slot))));
        for slot in [0_u8, 1] {
            let is_dead = fight.fighter(slot).is_some_and(|fighter| fighter.info.is_dead);
            let was_dead = std::mem::replace(&mut self.was_dead[usize::from(slot)], is_dead);
            self.deaths[usize::from(slot)] += u32::from(is_dead && !was_dead);
        }
        Ok(())
    }
}

fn frames_of_lag_and_distance_left(own: &[Option<Vec2>], seen: &[Option<Vec2>]) -> Option<(usize, f32)> {
    const MOST_FRAMES: usize = 60;
    let away = |frames: usize| {
        let both = own.iter().zip(seen.iter().skip(frames));
        let away: Vec<f32> = both.filter_map(|(own, seen)| Some(own.as_ref()?.distance(*seen.as_ref()?))).collect();
        (!away.is_empty()).then(|| (frames, away.iter().sum::<f32>() / away.len() as f32))
    };
    (0..MOST_FRAMES).filter_map(away).min_by(|a, b| a.1.total_cmp(&b.1))
}

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [data, numbers @ ..] = &arguments[..] else {
        return Err("usage: ping_sync GAME_DATA [SECONDS] [DELAY_MS] [JITTER_MS] [LOST_PERCENT]".into());
    };
    let number = |index: usize, default: f32| numbers.get(index).map_or(Ok(default), |text| text.parse::<f32>());
    let (seconds, lost_percent) = (number(0, 60.0)?, number(3, 2.0)?);
    let [delay, jitter] = [number(1, 75.0)?, number(2, 10.0)?].map(|ms| Duration::from_secs_f32(ms / 1000.0));
    let game_data = PathBuf::from(data);
    let config: Config = toml::from_str(
        "listen = '127.0.0.1:0'\nmaps = 'x'\nlobby = [{ code = 'MAIN', players = 2, spectators = 1, record = false }]",
    )?;
    let server = Server::start(&config, GameFiles::read(&game_data)?)?;
    let address = server.address()?;
    let listening = server.clone();
    let listening = thread::spawn(move || listening.run());
    println!("--watch {address} MAIN shows the fight");
    let far = Line { delay, jitter, lost_percent, seed: 22 };
    let near = Line { delay: Duration::from_millis(10), seed: 11, ..far };
    let mut players = Vec::new();
    for (line, account) in [(near, 1001), (far, 1002)] {
        players.push(Player::new(&game_data, line.to(address)?, account)?);
        while !players.iter().all(|player| player.online.has_a_seat()) {
            players.iter_mut().try_for_each(Player::step)?;
            thread::sleep(FRAME);
        }
    }
    for player in &mut players {
        player.places.clear();
    }
    for frame in 0..(seconds / FRAME.as_secs_f32()) as usize {
        let started = Instant::now();
        for (slot, player) in (0..).zip(&mut players) {
            player.attack(slot, frame);
            player.step()?;
        }
        thread::sleep(FRAME.saturating_sub(started.elapsed()));
    }
    for (slot, player) in players.iter().enumerate() {
        println!("player {slot}: maps {:?}, deaths seen {:?}", player.maps, player.deaths);
        let of = |player: &Player| player.places.iter().map(|places| places[slot]).collect::<Vec<_>>();
        if let Some((frames, away)) = frames_of_lag_and_distance_left(&of(player), &of(&players[1 - slot])) {
            println!("  the other sees it {frames} frames later, {away:.3} away on average");
        }
    }
    server.stop();
    listening.join().map_err(|_| "the server panicked")??;
    Ok(())
}
