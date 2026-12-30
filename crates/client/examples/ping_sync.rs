use std::collections::BTreeMap;
use std::error::Error;
use std::fs::File;
use std::io::{self, Write};
use std::net::{SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use glam::Vec2;
use serde_json::json;
use sf_characters::puppet::SWORD;
use sf_characters::{KILLING_BLOW, Limb, MAP};
use sf_client::keys::Key;
use sf_client::match_view::MapTurn;
use sf_client::net::Role;
use sf_client::online::Online;
use sf_maps::draw::Art;
use sf_physics::math::vec3;
use sf_server::{Config, Server};
use sf_world::GameFiles;
use winit::keyboard::KeyCode;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn boxed(message: &str) -> Box<dyn Error> {
    io::Error::other(message).into()
}

struct ProxyHandle {
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl ProxyHandle {
    fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn proxy(
    server: SocketAddr,
    delay_ms: u64,
    jitter_ms: u64,
    loss_percent: f32,
    seed: u64,
) -> Result<(SocketAddr, ProxyHandle)> {
    let socket = Arc::new(UdpSocket::bind("127.0.0.1:0")?);
    socket.set_read_timeout(Some(Duration::from_millis(20)))?;
    let address = socket.local_addr()?;
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = stop.clone();
    let thread_socket = socket.clone();
    let handle = thread::spawn(move || {
        let mut random = fastrand::Rng::with_seed(seed);
        let mut client = None;
        let mut buffer = vec![0; 65_536];
        while !thread_stop.load(Ordering::Relaxed) {
            let (count, from) = match thread_socket.recv_from(&mut buffer) {
                Ok(received) => received,
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                Err(_) => break,
            };
            let to_server = from != server;
            if to_server {
                client = Some(from);
            }
            let destination = if to_server { Some(server) } else { client };
            let Some(destination) = destination else { continue };
            if random.f32() * 100.0 < loss_percent {
                continue;
            }
            let jitter = if jitter_ms == 0 { 0 } else { (random.f32() * jitter_ms as f32) as u64 };
            let data = buffer[..count].to_vec();
            let socket = thread_socket.clone();
            let stop = thread_stop.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(delay_ms + jitter));
                if !stop.load(Ordering::Relaxed) {
                    let _ = socket.send_to(&data, destination);
                }
            });
        }
    });
    Ok((address, ProxyHandle { stop, thread: Some(handle) }))
}

struct Client {
    online: Online,
    level: u32,
    last_tick: Option<u32>,
    winner: Option<u8>,
    deaths: u32,
    hits: u32,
    map_changes: u32,
    map_loads: u32,
    map_round_id: Option<u32>,
    fight_starts: u32,
    shots: u32,
    object_updates: u32,
    snapshots: u32,
    objects: BTreeMap<u16, ([f32; 2], [f32; 2])>,
}

impl Client {
    fn new(game_data: &Path, server: SocketAddr, steam_id: u64) -> Result<Self> {
        let mut art = Art::open(game_data)?;
        let online = Online::open(&mut art, game_data, (server, "MAIN"), steam_id, Role::Plays)?;
        Ok(Self {
            online,
            level: 0,
            last_tick: None,
            winner: None,
            deaths: 0,
            hits: 0,
            map_changes: 0,
            map_loads: 0,
            map_round_id: None,
            fight_starts: 0,
            shots: 0,
            object_updates: 0,
            snapshots: 0,
            objects: BTreeMap::new(),
        })
    }

    fn receive(&mut self) -> Result<()> {
        for event in self.online.receive_with_events()? {
            match event {
                sf_client::net::Event::ObjectsMoved { tick, .. } => {
                    self.last_tick = Some(tick);
                    self.snapshots += 1;
                }
                sf_client::net::Event::ObjectUpdated(object) => {
                    self.object_updates += 1;
                    self.objects.insert(object.index, (object.position, object.up));
                }
                sf_client::net::Event::MapChanged { winner, round_id, .. } => {
                    self.winner = winner;
                    self.map_round_id = round_id;
                    self.map_changes += 1;
                }
                sf_client::net::Event::FightStarts => self.fight_starts += 1,
                sf_client::net::Event::PlayerFired { .. } => self.shots += 1,
                sf_client::net::Event::PlayerHurt { damage, .. } => {
                    self.hits += 1;
                    if damage == KILLING_BLOW {
                        self.deaths += 1;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn step(&mut self) -> Result<()> {
        if let Some(turn) = self.online.step(1.0 / 60.0)? {
            match turn {
                MapTurn::Load(level) => {
                    self.level = level;
                    self.map_loads += 1;
                }
                MapTurn::Leave | MapTurn::Show | MapTurn::GoOnline | MapTurn::Fail => {}
            }
        }
        Ok(())
    }

    fn record(&mut self) -> serde_json::Value {
        let players = (0..2)
            .map(|slot| {
                self.online.arena.fight().limbs(slot).map(|limbs| limbs[Limb::Hip as usize].translation.to_array())
            })
            .collect::<Vec<_>>();
        let moved = self
            .online
            .arena
            .fight()
            .places_on(MAP, Some)
            .into_iter()
            .map(|(node, place)| (node, place.translation.to_array(), place.y_axis.to_array()))
            .collect::<Vec<_>>();
        let weapons =
            self.online.arena.fight().lying().map(|(_, _, place)| place.translation.to_array()).collect::<Vec<_>>();
        let deaths = (0..2)
            .filter(|slot| self.online.arena.fight().fighter(*slot).is_some_and(|fighter| fighter.info.is_dead))
            .collect::<Vec<_>>();
        json!({
            "tick": self.last_tick,
            "level": self.level,
            "pace": self.online.pace(),
            "fight_on": self.online.is_fight_on(),
            "players": players,
            "moved": moved,
            "objects": self.objects.iter().map(|(index, (position, up))| (index, position, up)).collect::<Vec<_>>(),
            "weapons": weapons,
            "deaths": deaths,
            "winner": self.winner,
            "death_notes": self.deaths,
            "hits": self.hits,
            "map_changes": self.map_changes,
            "map_loads": self.map_loads,
            "round_id": self.map_round_id,
            "fight_starts": self.fight_starts,
            "shots": self.shots,
            "object_updates": self.object_updates,
            "snapshots": self.snapshots,
        })
    }
}

fn say(online: &mut Online, text: &str) -> Result<()> {
    online.press(KeyCode::Enter, None)?;
    for letter in text.chars() {
        online.press(KeyCode::KeyA, Some(&letter.to_string()))?;
    }
    online.press(KeyCode::Enter, None)?;
    Ok(())
}

fn drive(clients: &mut [Client]) -> Result<()> {
    for client in clients {
        client.receive()?;
        client.step()?;
    }
    Ok(())
}

fn combat_step(clients: &mut [Client], step: usize) {
    if step == 120 {
        for (slot, along) in [(0, 0.0), (1, 1.0)] {
            for client in clients.iter_mut() {
                let is_own = client.online.own.as_ref().is_some_and(|own| own.slot == slot);
                let game = &mut client.online.arena.game;
                game.spawn_player(usize::from(slot), is_own, false);
                if let Some(player) = game.controller_handler.player_with_id(usize::from(slot)) {
                    game.brawl.fighters[player.fighter].carry_by(
                        &game.brawl.anatomy,
                        &mut game.stage,
                        vec3(0.0, 0.0, along),
                    );
                }
            }
        }
        let first_target = clients[1].online.arena.fight().neck(1).unwrap_or(Vec2::ZERO);
        let second_target = clients[0].online.arena.fight().neck(0).unwrap_or(Vec2::ZERO);
        clients[0].online.look_at(first_target);
        clients[1].online.look_at(second_target);
        for client in clients.iter_mut() {
            let slot = client.online.own.as_ref().map_or(0, |own| own.slot);
            client.online.arena.arm(slot, 0);
            client.online.change_key(Key::Board(KeyCode::KeyC), true);
        }
        clients[0].online.change_key(Key::Board(KeyCode::KeyD), true);
        clients[1].online.change_key(Key::Board(KeyCode::KeyA), true);
    }
    if step == 121 {
        for client in clients.iter_mut() {
            client.online.change_key(Key::Board(KeyCode::KeyC), false);
        }
    }
    if matches!(step, 180 | 240 | 300 | 360 | 420 | 480 | 540) {
        let first_target = clients[1].online.arena.fight().neck(1).unwrap_or(Vec2::ZERO);
        let second_target = clients[0].online.arena.fight().neck(0).unwrap_or(Vec2::ZERO);
        clients[0].online.look_at(first_target);
        clients[1].online.look_at(second_target);
        for client in clients.iter_mut() {
            client.online.change_key(Key::Board(KeyCode::KeyD), false);
            client.online.change_key(Key::Board(KeyCode::KeyA), false);
            let slot = client.online.own.as_ref().map_or(0, |own| own.slot);
            client.online.arena.arm(slot, SWORD as u8);
            client.online.change_key(Key::Board(KeyCode::KeyC), true);
        }
    }
    if step == 200 {
        for client in clients.iter_mut() {
            client.online.change_key(Key::Board(KeyCode::KeyC), false);
        }
    }
    if matches!(step, 181 | 241 | 301 | 361 | 421 | 481 | 541) {
        for client in clients.iter_mut() {
            client.online.change_key(Key::Board(KeyCode::KeyC), false);
        }
    }
    if step == 600 {
        clients[0].online.arena.game.sync_client_health(0, KILLING_BLOW, 0);
    }
}

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [data, output, rest @ ..] = &arguments[..] else {
        return Err("usage: ping_sync GAME_DATA OUTPUT [SECONDS] [DELAY_MS] [JITTER_MS] [LOSS_PERCENT]".into());
    };
    let seconds = rest.first().map_or(12.0, |value| value.parse().unwrap_or(12.0));
    let delay = rest.get(1).map_or(150, |value| value.parse().unwrap_or(150));
    let jitter = rest.get(2).map_or(20, |value| value.parse().unwrap_or(20));
    let loss = rest.get(3).map_or(2.0, |value| value.parse().unwrap_or(2.0));
    let game_data = PathBuf::from(data);
    let mut output = File::create(output)?;
    let maps = game_data.display().to_string();
    let config: Config = toml::from_str(&format!(
        "listen = '127.0.0.1:0'\nmaps = '{maps}'\ndefault_lobby = 'MAIN'\n\n[[lobby]]\ncode = 'MAIN'\nplayers = 2\nspectators = 1\nrecord = false\n"
    ))?;
    let files = GameFiles::read(&game_data).map_err(|error| boxed(&error))?;
    let server = Server::start(&config, files).map_err(|error| boxed(&error))?;
    let server_address = server.address()?;
    let runner = server.clone();
    let server_thread = thread::spawn(move || runner.run());
    let (first_proxy, first_handle) = proxy(server_address, 10, jitter, loss, 11)?;
    let (second_proxy, second_handle) = proxy(server_address, delay, jitter, loss, 22)?;
    let mut clients = vec![Client::new(&game_data, first_proxy, 1001)?, Client::new(&game_data, second_proxy, 1002)?];
    let joined = Instant::now();
    while clients.iter().any(|client| client.online.own.is_none()) && joined.elapsed() < Duration::from_secs(10) {
        drive(&mut clients)?;
        thread::sleep(Duration::from_millis(5));
    }
    say(&mut clients[0].online, "/start")?;
    for _ in 0..60 {
        drive(&mut clients)?;
        thread::sleep(Duration::from_millis(16));
    }
    say(&mut clients[0].online, "/map 12")?;
    let steps = (seconds * 60.0) as usize;
    for step in 0..steps {
        combat_step(&mut clients, step);
        drive(&mut clients)?;
        if step % 30 == 0 {
            for (index, client) in clients.iter_mut().enumerate() {
                let record = json!({
                    "server_step": step,
                    "server_seconds": server.uptime().as_secs_f64(),
                    "client": index,
                    "state": client.record(),
                });
                writeln!(output, "{}", serde_json::to_string(&record)?)?;
            }
        }
        thread::sleep(Duration::from_millis(16));
    }
    for (index, client) in clients.iter_mut().enumerate() {
        let record = json!({"server_step": steps, "server_seconds": server.uptime().as_secs_f64(), "client": index, "state": client.record()});
        writeln!(output, "{}", serde_json::to_string(&record)?)?;
    }
    output.flush()?;
    first_handle.stop();
    second_handle.stop();
    server.stop();
    server_thread.join().map_err(|_| boxed("server thread panicked"))?.map_err(|error| boxed(&error))?;
    Ok(())
}
