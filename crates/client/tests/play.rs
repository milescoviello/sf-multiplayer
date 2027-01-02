use std::error::Error;
use std::net::{SocketAddr, UdpSocket};
use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use glam::{Affine3A, Vec2, Vec3};
use sf_characters::{MAP, START};
use sf_client::bots::Guest;
use sf_client::devices::Devices;
use sf_client::fight::{Fight, drawn};
use sf_client::gestures::Gestures;
use sf_client::inputs::Inputs;
use sf_client::lines_of_weapons::LinesOfWeapons;
use sf_client::link::{Link, Role, user_with_account};
use sf_client::match_view::MapTurn;
use sf_client::noises::{Noise, Sounding};
use sf_client::online::Online;
use sf_client::shots::Shots;
use sf_client::show::Props;
use sf_client::unity_input::Key;
use sf_game::chat_manager::{ChatClip, KeysDown};
use sf_game::invented::{DOOR, ROOM, files};
use sf_game::network_player::sending::on_talked;
use sf_game::tmp_input_field::KeyEvent;
use sf_game::{Game, MapWrapper, Preferences, WeaponsSpawn};
use sf_incontrol::KeyCode;
use sf_maps::draw::{Pictures, Scene};
use sf_maps::{Part, Source, Synced};
use sf_protocol::{MsgType, Packet};
use sf_server::{Config, Server};
use sf_trainer::bot::{About, Bot, Brain, Shapes};
use sf_trainer::settings::Settings;
use sf_world::GameFiles;
use winit::event::MouseButton;
use winit::keyboard::KeyCode as Pressed;

#[path = "play/line.rs"]
mod line;

use line::Line;

const GRAVITY: f32 = -20.0;
const FRAME: f32 = 1.0 / 60.0;
const TIMES_REAL_TIME: f32 = 3.0;

/// A fighter from elsewhere waits ten metres below the middle and comes up from there, so the floor has to lie as deep as
/// in the room of the game.
fn files_with_an_open_room() -> GameFiles {
    const DEPTH_OF_THE_FLOOR: f32 = 9.0;
    let mut files = files();
    let start = files.pack.start.as_mut().expect("a start scene");
    start.tree.nodes[ROOM as usize].position[1] -= DEPTH_OF_THE_FLOOR;
    start.tree.nodes[DOOR as usize].parts.retain(|part| !matches!(part, Part::Collider(_)));
    files
}

struct Client {
    online: Online,
    inputs: Inputs,
}

impl Deref for Client {
    type Target = Online;

    fn deref(&self) -> &Online {
        &self.online
    }
}

impl DerefMut for Client {
    fn deref_mut(&mut self) -> &mut Online {
        &mut self.online
    }
}

impl Client {
    fn step(&mut self, seconds: f32) -> Result<Option<MapTurn>, Box<dyn Error>> {
        self.inputs.begin_a_frame(seconds);
        self.online.step(seconds, &mut self.inputs, &Preferences::new())
    }
}

fn props() -> Props {
    Props {
        colors: vec![[1.0; 4]],
        materials: vec![0],
        shots: Shots::new(&[], &Pictures::default(), GRAVITY),
        devices: Devices::new(std::iter::empty(), 0, GRAVITY),
        lines_of_weapons: LinesOfWeapons::new(&[], &[]),
        gestures: Gestures::new(&Scene::default(), 0, GRAVITY),
        announcer: None,
        talk: None,
        bombs: None,
        count_downs: None,
        boss_bars: None,
        shields: None,
        crown: Affine3A::IDENTITY,
        fire: None,
        ghost: None,
    }
}

const CRATE: usize = 3;
const MAP_WITH_A_CRATE: u32 = 2;

fn files_with_a_crate() -> GameFiles {
    const BETWEEN_THE_PLAYERS: f32 = -1.0;
    let mut files = files_with_an_open_room();
    let map = files.pack.maps.iter_mut().find(|map| map.scene == MAP_WITH_A_CRATE).expect("the second map");
    let mut crate_ = map.tree.nodes.last().expect("the weapon on the map").clone();
    crate_.name = "Crate".into();
    crate_.position[2] = BETWEEN_THE_PLAYERS;
    crate_.parts.retain(|part| !matches!(part, Part::WeaponPickup { .. }));
    crate_.parts.push(Part::Synced(Synced { index: 900, ..Synced::default() }));
    map.tree.nodes.push(crate_);
    map.places_in_file.push(CRATE as u32);
    files
}

struct Running {
    files: Arc<GameFiles>,
    server: Arc<Server>,
    thread: Option<JoinHandle<Result<(), String>>>,
}

impl Running {
    fn new(lobby: &str) -> Self {
        Self::with(files_with_an_open_room(), lobby)
    }

    fn with(files: GameFiles, lobby: &str) -> Self {
        let config = format!("listen = '127.0.0.1:0'\nmaps = 'x'\nlobby = [{{ code = 'MAIN', {lobby} }}]");
        let config: Config = toml::from_str(&config).expect("a valid config");
        let server = Server::start(&config, files.clone()).expect("a server");
        let listening = server.clone();
        Self { files: Arc::new(files), server, thread: Some(std::thread::spawn(move || listening.run())) }
    }

    fn join(&self, account: u32, role: Role) -> Client {
        self.join_the_lobby("MAIN", account, role)
    }

    fn join_the_lobby(&self, lobby: &str, account: u32, role: Role) -> Client {
        self.join_at(self.server.address().expect("a bound port"), lobby, account, role)
    }

    fn join_at(&self, address: SocketAddr, lobby: &str, account: u32, role: Role) -> Client {
        let link = Link::open(address, lobby, user_with_account(account), role).expect("a socket");
        let online = Online::new(link, self.files.clone(), props()).expect("a start scene");
        Client { online, inputs: Inputs::without_pads() }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.server.stop();
        let ended = self.thread.take().map(|thread| thread.join().expect("the server doesn't panic"));
        assert_eq!(ended, Some(Ok(())));
    }
}

fn attack(player: &mut Client, slot: u8, frame: u32) {
    let (Some(own), Some(other)) = (Fight::of(&player.game).neck(slot), Fight::of(&player.game).neck(1 - slot)) else {
        return;
    };
    let away = other - own;
    player.inputs.unity.change(Key::Board(Pressed::KeyD), away.y < -0.7);
    player.inputs.unity.change(Key::Board(Pressed::KeyA), away.y > 0.7);
    player.inputs.unity.change(Key::Mouse(MouseButton::Left), away.length() < 2.0 && frame.is_multiple_of(20));
    player.inputs.under_the_mouse = own + Vec2::new(0.1, away.y);
}

#[test]
fn two_players_fight_until_one_is_dead_and_the_next_map_starts_the_same_for_both() {
    let running = Running::new("players = 2, record = false");
    let mut players = vec![running.join(1001, Role::Plays)];
    wait_until(&mut players, |players| Fight::of(&players[0].game).neck(0).is_some());
    players.push(running.join(1002, Role::Plays));
    let (mut entered, mut died, mut healths) = ([false; 2], [false; 2], [[100.0; 2]; 2]);
    let end = Instant::now() + Duration::from_secs(20);
    for frame in 0.. {
        let started = Instant::now();
        assert!(started < end, "no fight on the next map: dead {died:?}, entered {entered:?}, healths {healths:?}");
        for (index, player) in players.iter_mut().enumerate() {
            if !entered[index] {
                attack(player, index as u8, frame);
            }
            let turn = player.step(FRAME).expect("a working socket");
            for slot in [0, 1] {
                let fight = Fight::of(&player.game);
                let Some(fighter) = fight.fighter(slot) else { continue };
                healths[index][usize::from(slot)] = fighter.health_handler.health;
                died[index] |= fighter.info.is_dead;
            }
            if let Some(MapTurn::Load(level)) = turn {
                assert!([1, 2].contains(&level));
                assert!(died[index], "the death is seen before the map changes");
                entered[index] = true;
            }
        }
        if entered == [true; 2] && players.iter().all(|player| player.is_fight_on()) {
            break;
        }
        std::thread::sleep(Duration::from_secs_f32(FRAME / TIMES_REAL_TIME).saturating_sub(started.elapsed()));
    }
    assert_eq!(healths, [[100.0; 2]; 2], "everyone starts afresh");
    for (index, place) in [(0_u8, 5.0), (1, -5.0)] {
        for player in &players {
            let neck = Fight::of(&player.game).neck(index).expect("both are there");
            assert!((neck.y - place).abs() < 1.0, "player {index} starts at {neck}");
        }
    }
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_millis(600) {
        for player in &mut players {
            player.step(FRAME).expect("a working socket");
            assert!(player.is_fight_on() && player.pace() > 0.99, "nothing counts down again during a fight");
        }
        std::thread::sleep(Duration::from_secs_f32(FRAME));
    }
}

#[test]
fn everyone_plays_with_the_options_of_the_lobby() {
    let running = Running::new("players = 2, record = false, health = 300, regeneration = true, weapon_drops = 'high'");
    let mut players = vec![running.join(1001, Role::Plays)];
    wait_until_everyone_is_there(&mut players);
    players.push(running.join(1002, Role::Plays));
    wait_until_everyone_is_there(&mut players);
    for player in &players {
        let options = player.game.options;
        assert_eq!((options.hp, options.regen, options.weapons_spawn), (300, 1, WeaponsSpawn::OFTEN));
    }
    (0..60).for_each(|_| step_all(&mut players));
    let [by, hurt] =
        [0, 1].map(|slot| players[0].game.controller_handler.player_with_id(slot).expect("a player").fighter);
    players[0].game.hurt(hurt, 150.0, Some(by));
    let health = |player: &Client| Fight::of(&player.game).fighter(1).expect("a player").health_handler.health;
    wait_until(&mut players, |players| players.iter().all(|player| (49.0..60.0).contains(&health(player))));
    wait_until(&mut players, |players| health(&players[1]) > 65.0);
}

#[test]
fn a_map_of_the_workshop_comes_for_two_players_and_for_who_joins_later() {
    const ITEM: u64 = 5_000_000_042;
    const NUMBER_HERE: u32 = 1_000_000;
    let mut files = files_with_an_open_room();
    let map = files.pack.maps.iter_mut().find(|map| map.scene == MAP_WITH_A_CRATE).expect("the second map");
    (map.scene, map.name) = (NUMBER_HERE, "Workshop".into());
    map.source = Some(Source::Workshop(ITEM));
    let running = Running::with(files, "players = 3, record = false, maps = ['Workshop']");
    let mut players = vec![running.join(1001, Role::Plays)];
    wait_until_everyone_is_there(&mut players);
    players.push(running.join(1002, Role::Plays));
    wait_until_everyone_is_there(&mut players);
    (0..60).for_each(|_| step_all(&mut players));
    let loser = players[0].game.controller_handler.player_with_id(0).expect("a player").fighter;
    players[0].game.hurt(loser, 500.0, None);
    wait_until(&mut players, |players| players.iter().all(|player| player.is_fight_on()));
    players.push(running.join(1003, Role::Plays));
    let wanted = MapWrapper::of_workshop_item(ITEM);
    wait_until(&mut players, |players| {
        let is_there = |game: &Game| game.manager.last_map_number == wanted && game.brawl.levels.contains_key(&MAP);
        players.iter().all(|player| is_there(&player.game))
    });
}

#[derive(Debug, Default, PartialEq)]
struct Seen {
    maps: Vec<u32>,
    deaths: [u32; 2],
    is_dead: [bool; 2],
}

impl Seen {
    fn look(&mut self, client: &Client, turn: Option<MapTurn>) {
        self.maps.extend(turn.and_then(|turn| if let MapTurn::Load(level) = turn { Some(level) } else { None }));
        for slot in [0, 1] {
            let is_dead = Fight::of(&client.game).fighter(slot as u8).is_some_and(|fighter| fighter.info.is_dead);
            self.deaths[slot] += u32::from(is_dead && !self.is_dead[slot]);
            self.is_dead[slot] = is_dead;
        }
    }
}

#[test]
fn two_players_on_bad_lines_see_the_same_deaths_and_go_over_the_same_maps() {
    const ROUNDS: usize = 4;
    const FRAMES_NOBODY_IS_HURT_AFTER_A_SPAWN: usize = 60;
    const FAR: Line =
        Line { delay: Duration::from_millis(50), jitter: Duration::from_millis(20), lost_percent: 5.0, seed: 22 };
    const NEAR: Line = Line { delay: Duration::from_millis(5), jitter: Duration::from_millis(5), seed: 11, ..FAR };
    let running = Running::new("players = 2, record = false");
    let server = running.server.address().expect("a bound port");
    let mut players = Vec::new();
    for (line, account) in [(NEAR, 1001), (FAR, 1002)] {
        let address = line.to(server).expect("a line");
        players.push(running.join_at(address, "MAIN", account, Role::Plays));
        wait_until_everyone_is_there(&mut players);
    }
    let mut seen = [Seen::default(), Seen::default()];
    for round in 0..ROUNDS {
        let loser = round % 2;
        (0..FRAMES_NOBODY_IS_HURT_AFTER_A_SPAWN).for_each(|_| step_all(&mut players));
        let end = Instant::now() + LONGER_THAN_A_BUSY_MACHINE_TAKES;
        while seen.iter().any(|own| own.maps.len() <= round) || !players.iter().all(|player| player.is_fight_on()) {
            assert!(Instant::now() < end, "round {round} never ended: {seen:?}");
            if seen[loser].maps.len() == round && !seen[loser].is_dead[loser] {
                let player = players[loser].game.controller_handler.player_with_id(loser).expect("a player").fighter;
                players[loser].game.hurt(player, 500.0, None);
            }
            for (player, seen) in players.iter_mut().zip(&mut seen) {
                let turn = player.step(FRAME).expect("a working socket");
                seen.look(player, turn);
            }
            std::thread::sleep(Duration::from_secs_f32(FRAME / TIMES_REAL_TIME));
        }
    }
    assert_eq!(seen[0], seen[1]);
    assert_eq!(seen[0].deaths, [2, 2]);
}

fn step_all(clients: &mut [Client]) {
    for client in clients {
        client.step(FRAME).expect("a working socket");
    }
    std::thread::sleep(Duration::from_secs_f32(FRAME / TIMES_REAL_TIME));
}

const LONGER_THAN_A_BUSY_MACHINE_TAKES: Duration = Duration::from_secs(120);

fn stutter(client: &mut Client, turn: usize) {
    const TURNS_OF_A_PHASE: usize = 90;
    const SLOWER: usize = 10;
    let is_slow = (turn / TURNS_OF_A_PHASE).is_multiple_of(2);
    let frames = if is_slow { usize::from(turn.is_multiple_of(SLOWER)) } else { 2 };
    for _ in 0..frames {
        client.step(FRAME).expect("a working socket");
    }
}

#[track_caller]
fn wait_until_everyone_is_there(clients: &mut [Client]) {
    let seats = clients.len() as u8;
    wait_until(clients, |clients| {
        clients.iter().all(|client| (0..seats).all(|slot| Fight::of(&client.game).neck(slot).is_some()))
    });
}

fn wait_until(clients: &mut [Client], is_true: impl Fn(&[Client]) -> bool) {
    let end = Instant::now() + LONGER_THAN_A_BUSY_MACHINE_TAKES;
    while !is_true(clients) {
        assert!(Instant::now() < end, "what was waited for never came");
        step_all(clients);
    }
}

fn press(clients: &mut [Client], key_code: KeyCode) {
    let is = |key| key == key_code;
    clients[0].type_a_key(KeyEvent { key_code: Some(key_code), ..KeyEvent::default() });
    clients[0].note_the_keys(KeysDown { return_key: is(KeyCode::Return), escape: is(KeyCode::Escape), any: true });
    step_all(clients);
    clients[0].note_the_keys(KeysDown::default());
}

#[test]
fn a_spectator_sees_who_plays_and_hears_what_they_say() {
    let running = Running::new("players = 2, spectators = 1, record = false");
    let mut clients = vec![running.join(1001, Role::Plays)];
    wait_until(&mut clients, |clients| Fight::of(&clients[0].game).neck(0).is_some());
    clients.push(running.join(1003, Role::OnlyWatches));
    let sees_the_player = |clients: &[Client]| Fight::of(&clients[1].game).neck(0).is_some();
    wait_until(&mut clients, sees_the_player);
    clients[0].game.chat.field.letters_of_the_font = ('a'..='z').collect();
    press(&mut clients, KeyCode::Return);
    assert!(clients[0].is_typing());
    for letter in "hello".chars() {
        clients[0].type_a_key(KeyEvent { character: Some(letter), ..KeyEvent::default() });
    }
    press(&mut clients, KeyCode::Return);
    assert!(!clients[0].is_typing());
    let is_heard = (0..300).any(|_| {
        step_all(&mut clients);
        clients[1].view.take_noises().contains(&Sounding { by: Some(0), noise: Noise::Chats(ChatClip::StartBubble) })
    });
    assert!(is_heard);
    let shown = clients[1].game.chat.managers.values().map(|own| own.text.as_str()).collect::<Vec<_>>();
    assert_eq!(shown, ["hello"]);
    assert!(clients[1].game.controller_handler.players.iter().all(|player| player.player_id == 0));
}

fn sees_both(client: &Client) -> bool {
    [0, 1].iter().all(|slot| Fight::of(&client.game).neck(*slot).is_some())
}

fn say(player: &mut Client, text: &str) {
    let own = player.game.multiplayer_manager.local_chat_manager.expect("an own fighter");
    on_talked(&mut player.game, own, text).expect("a player with a seat");
}

#[test]
fn a_change_of_the_map_during_another_one_replaces_it() {
    let running = Running::new("players = 2, record = false");
    let mut players = vec![running.join(1001, Role::Plays)];
    wait_until(&mut players, |players| Fight::of(&players[0].game).neck(0).is_some());
    players.push(running.join(1002, Role::Plays));
    wait_until(&mut players, |players| players.iter().all(sees_both));
    say(&mut players[0], "/start");
    wait_until(&mut players, |players| players.iter().all(|player| player.is_fight_on()));
    for frames_later in [1, 120, 200] {
        say(&mut players[0], "/map 1");
        (0..frames_later).for_each(|_| step_all(&mut players));
        say(&mut players[0], "/map 2");
        let fights_there =
            |player: &Client| player.game.manager.last_map_number.scene() == Some(2) && player.is_fight_on();
        wait_until(&mut players, |players| players.iter().all(fights_there));
        for player in &players {
            assert_eq!(player.game.brawl.levels.keys().copied().collect::<Vec<_>>(), [MAP, START]);
            assert!(sees_both(player), "after {frames_later} frames");
        }
    }
}

fn line_that_loses_the_first_map(server: SocketAddr) -> SocketAddr {
    const LARGEST_DATAGRAM: usize = 65_536;
    let socket = UdpSocket::bind("127.0.0.1:0").expect("a free port");
    socket.set_read_timeout(Some(Duration::from_secs(2))).expect("a timeout");
    let address = socket.local_addr().expect("a bound port");
    std::thread::spawn(move || {
        let (mut client, mut has_lost_it, mut buffer) = (None, false, vec![0; LARGEST_DATAGRAM]);
        while let Ok((count, from)) = socket.recv_from(&mut buffer) {
            let datagram = &buffer[..count];
            let is_a_map = Packet::parse(datagram).is_some_and(|packet| packet.kind == MsgType::MAP_CHANGE);
            if is_a_map && !std::mem::replace(&mut has_lost_it, true) {
                continue;
            }
            let to = if from == server { client } else { Some(server) };
            client = if from == server { client } else { Some(from) };
            let _ = to.map(|to| socket.send_to(datagram, to));
        }
    });
    address
}

#[test]
fn a_player_whose_line_loses_the_change_of_the_map_gets_it_all_the_same() {
    let running = Running::new("players = 2, record = false");
    let line = line_that_loses_the_first_map(running.server.address().expect("a bound port"));
    let mut players = vec![running.join_at(line, "MAIN", 1001, Role::Plays)];
    wait_until(&mut players, |players| Fight::of(&players[0].game).neck(0).is_some());
    players.push(running.join(1002, Role::Plays));
    wait_until(&mut players, |players| players.iter().all(sees_both));
    say(&mut players[0], "/start");
    let scene = |player: &Client| player.game.manager.last_map_number.scene();
    wait_until(&mut players, |players| {
        players.iter().all(|player| player.is_fight_on()) && scene(&players[0]) == scene(&players[1])
    });
}

#[test]
fn a_crate_lies_in_the_same_place_for_the_players_and_a_spectator() {
    const AT_MOST: f32 = 0.1;
    const ON_THE_FLOOR: Vec3 = Vec3::new(0.0, 3.5, -1.0);
    const LOWEST: f32 = 2.0;
    const HIGHEST: f32 = 6.1;
    let running = Running::with(files_with_a_crate(), "players = 2, spectators = 1, record = false");
    let mut clients = vec![running.join(1001, Role::Plays)];
    wait_until(&mut clients, |clients| Fight::of(&clients[0].game).neck(0).is_some());
    clients.push(running.join(1002, Role::Plays));
    clients.push(running.join(1003, Role::OnlyWatches));
    wait_until(&mut clients, |clients| clients.iter().all(sees_both));
    say(&mut clients[0], "/start");
    wait_until(&mut clients, |clients| clients.iter().all(|player| player.is_fight_on()));
    say(&mut clients[0], &format!("/map {MAP_WITH_A_CRATE}"));
    let place = |client: &Client| {
        Fight::of(&client.game).places_on(MAP, Some).get(&CRATE).map(|own| drawn(own.place().position))
    };
    let lies_there = |client: &Client| place(client).is_some_and(|own| own.distance(ON_THE_FLOOR) < AT_MOST);
    let lies_still = |clients: &[Client]| clients.iter().all(|client| client.is_fight_on() && lies_there(client));
    wait_until(&mut clients, |clients| !clients.iter().all(|player| player.is_fight_on()));
    let end = Instant::now() + LONGER_THAN_A_BUSY_MACHINE_TAKES;
    let mut turns = 0..;
    while !lies_still(&clients) {
        assert!(Instant::now() < end, "the crate never lay still: {:?}", clients.iter().map(place).collect::<Vec<_>>());
        let (steady, stuttering) = clients.split_at_mut(2);
        stutter(&mut stuttering[0], turns.next().unwrap_or_default());
        step_all(steady);
        for own in clients.iter().filter_map(place) {
            assert!((LOWEST..HIGHEST).contains(&own.y), "the crate flies away: {own}");
        }
    }
}

#[test]
fn who_finds_no_lobby_or_no_seat_is_told_so() {
    let running = Running::new("players = 1, record = false");
    let refusal = |mut client: Client| {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            assert!(Instant::now() < end, "nobody was refused");
            match client.step(FRAME) {
                Ok(_) => std::thread::sleep(Duration::from_millis(5)),
                Err(error) => return error.to_string(),
            }
        }
    };
    assert_eq!(refusal(running.join_the_lobby("NONE", 1001, Role::Plays)), "the server has no such lobby");
    assert_eq!(refusal(running.join(1002, Role::OnlyWatches)), "the lobby has no free seat");
}

#[test]
fn a_bot_joins_a_lobby_acts_there_and_says_what_it_is() {
    let folder = std::env::temp_dir().join(format!("sf-bot-in-a-lobby-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let settings = Settings { hidden: [8, 8], hidden_of_the_judge: [8, 8], ..Settings::default() };
    let shapes = Shapes::of(&settings);
    let brain = Brain::new(shapes, &mut fastrand::Rng::with_seed(1));
    let about = About { shapes, settings, round: 12, decisions: 0, rating: 0.0 };
    Bot::save(&folder.join("newest.bot"), &about, &brain).expect("a saved bot");
    let running = Running::new("players = 2, record = false");
    let mut clients = vec![running.join(1001, Role::Plays)];
    clients[0].let_a_bot_play(Guest::newest(&folder).expect("a bot"));
    std::fs::remove_dir_all(&folder).expect("removed");
    wait_until(&mut clients, |clients| Fight::of(&clients[0].game).neck(0).is_some());
    clients.push(running.join(1002, Role::Plays));
    let is_told = |clients: &[Client]| {
        clients[1].game.chat.managers.values().any(|manager| manager.text == "I AM A BOT, GENERATION 12")
    };
    wait_until(&mut clients, is_told);
    let place = |clients: &[Client]| Fight::of(&clients[1].game).neck(0);
    let before = place(&clients).expect("the other one sees the bot");
    wait_until(&mut clients, |clients| place(clients).is_some_and(|now| (now - before).length() > 1.0));
}
