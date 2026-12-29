use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use glam::Vec2;
use sf_characters::Input;
use sf_characters::puppet::puppet;
use sf_client::net::{Connection, Event, PlayerState, Role};
use sf_client::shots::Fired;
use sf_client::weapons::Appears;
use sf_maps::{Body, Collider, GameMap, MapPack, Node, Part, Shape, Surface, Synced, Tree};
use sf_server::{Config, Server};
use sf_world::GameFiles;

const SCENE: u32 = 6;
const PATIENCE: Duration = Duration::from_secs(5);

const CRATE: u16 = 3;
const CRATE_STARTS_AT: f32 = 5.0;
const WEAPON_AT: f32 = -6.5;

fn node(name: &str, parent: Option<u32>, height: f32, parts: Vec<Part>) -> Node {
    let (position, rotation, scale) = ([0.0, height, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]);
    Node { name: name.into(), parent, active: true, layer: 0, position, rotation, scale, parts, file_orders: vec![] }
}

fn level_with_a_crate_and_a_weapon() -> MapPack {
    let body = Body {
        file_order: 0,
        mass: 10.0,
        drag: 0.0,
        angular_drag: 0.05,
        gravity: true,
        kinematic: false,
        is_smoothed: false,
        constraints: 0,
    };
    let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
    let collider =
        Collider { file_order: 0, shape, trigger: false, enabled: true, surface: Surface::default(), hazard: None };
    let synced = Synced {
        index: CRATE,
        send_rate: 0.2,
        sync_rotation: true,
        only_initial_state: false,
        stops_when_kinematic: false,
    };
    let parts = vec![Part::Body(body), Part::Collider(collider), Part::Synced(synced)];
    let weapon = Part::WeaponPickup {
        id: 6,
        up_force: 0.0,
        fly_up_after: f32::MAX,
        unending: false,
        send_the_movement_ability: None,
    };
    let nodes = vec![
        node("Map", None, 0.0, vec![]),
        node("Crate", Some(0), CRATE_STARTS_AT, parts),
        node("Gun6", Some(0), WEAPON_AT, vec![weapon]),
    ];
    let tree = Tree { name: "level6".into(), nodes };
    let map = GameMap { scene: SCENE, name: "Woods1".into(), world: "Woods".into(), tree, ..GameMap::default() };
    MapPack { maps: vec![map], ..MapPack::default() }
}

struct Running {
    server: Arc<Server>,
    thread: Option<JoinHandle<Result<(), String>>>,
}

impl Running {
    fn new() -> Self {
        let config = "listen = '127.0.0.1:0'\nmaps = 'x'\nlobby = [{ code = 'MAIN', players = 2, spectators = 1, record = false }]";
        let config: Config = toml::from_str(config).expect("a valid config");
        let files = GameFiles { pack: level_with_a_crate_and_a_weapon(), anatomy: puppet() };
        let server = Server::start(&config, files).expect("a server");
        let listening = server.clone();
        Self { server, thread: Some(std::thread::spawn(move || listening.run())) }
    }

    fn join(&self, lobby: &str, steam_id: u64, role: Role) -> Connection {
        Connection::open(self.server.address().expect("a bound port"), lobby, steam_id, role).expect("a socket")
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.server.stop();
        let ended = self.thread.take().map(|thread| thread.join().expect("the server doesn't panic"));
        assert_eq!(ended, Some(Ok(())));
    }
}

fn wait_for(connection: &mut Connection, wanted: impl Fn(&Event) -> bool) -> Event {
    let end = Instant::now() + PATIENCE;
    while Instant::now() < end {
        if let Some(event) = connection.poll().expect("a working socket").into_iter().find(&wanted) {
            return event;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("nothing that was waited for came in {PATIENCE:?}");
}

#[test]
fn players_and_a_spectator_see_the_same_match() {
    let running = Running::new();
    let mut watcher = running.join("MAIN", 1003, Role::OnlyWatches);
    assert_eq!(wait_for(&mut watcher, |_| true), Event::Joined { slot: 2, scene: 0, others: vec![] });
    assert_eq!(wait_for(&mut running.join("MAIN", 1004, Role::OnlyWatches), |_| true), Event::NoSeat);
    let mut first = running.join("MAIN", 1001, Role::Plays);
    assert_eq!(wait_for(&mut first, |_| true), Event::Joined { slot: 0, scene: 0, others: vec![] });
    let mut second = running.join("MAIN", 1002, Role::Plays);
    assert_eq!(wait_for(&mut second, |_| true), Event::Joined { slot: 1, scene: 0, others: vec![0] });

    let state = PlayerState { position: [2.5, -4.0], weapon: 3, ..PlayerState::default() };
    let state = PlayerState { fighting: 1, ..state };
    let shots = vec![Fired { from: Vec2::new(2.5, -4.5), toward: Vec2::new(0.0, -1.0), snake: None }];
    first.report(&state, &shots).expect("sent");
    for client in [&mut second, &mut watcher] {
        let fired = wait_for(client, |event| matches!(event, Event::PlayerFired { .. }));
        assert_eq!(fired, Event::PlayerFired { slot: 0, weapon: 2, shots: shots.clone() });
    }
    first.report(&state, &[]).expect("sent");
    for client in [&mut second, &mut watcher] {
        let moved = wait_for(client, |event| matches!(event, Event::PlayerMoved { .. }));
        let Event::PlayerMoved { slot: 0, state: seen, sent: Some(_) } = moved else { panic!("got {moved:?}") };
        assert_eq!(seen, state);
    }

    first.say("hello").expect("sent");
    let talked = wait_for(&mut second, |event| matches!(event, Event::PlayerTalked { .. }));
    assert_eq!(talked, Event::PlayerTalked { slot: 0, text: "hello".into() });

    second.say("/start").expect("sent");
    for client in [&mut first, &mut second, &mut watcher] {
        let change = wait_for(client, |event| matches!(event, Event::MapChanged { .. }));
        let Event::MapChanged { scene, winner, round_id } = change else { panic!("got {change:?}") };
        assert_eq!((scene, winner), (SCENE, None));
        client.map_is_loaded_with_round(scene, round_id).expect("sent");
        let on_map = wait_for(client, |event| matches!(event, Event::MapWeapons(_)));
        let Event::MapWeapons(on_map) = on_map else { unreachable!() };
        assert_eq!(on_map.iter().map(|weapon| weapon.at).collect::<Vec<_>>(), [Vec2::new(WEAPON_AT, 0.0)]);
    }
}

#[test]
fn a_spectator_sees_the_crate_of_the_map() {
    let running = Running::new();
    let mut watcher = running.join("MAIN", 1003, Role::OnlyWatches);
    let mut player = running.join("MAIN", 1001, Role::Plays);
    wait_for(&mut watcher, |event| matches!(event, Event::Joined { .. }));
    wait_for(&mut player, |event| matches!(event, Event::Joined { .. }));
    player.player_input(0, Input::default()).expect("input sent");
    player.say("/start").expect("sent");
    let is_there = |event: &Event| {
        let Event::ObjectsMoved { objects, .. } = event else { return false };
        objects.iter().any(|object| object.index == CRATE && (object.position[0] - CRATE_STARTS_AT).abs() < 0.1)
    };
    wait_for(&mut watcher, is_there);
    wait_for(&mut player, is_there);
}

#[test]
fn a_dropped_weapon_is_there_until_somebody_takes_it() {
    let running = Running::new();
    let mut watcher = running.join("MAIN", 1003, Role::OnlyWatches);
    let mut player = running.join("MAIN", 1001, Role::Plays);
    wait_for(&mut watcher, |event| matches!(event, Event::Joined { .. }));
    wait_for(&mut player, |event| matches!(event, Event::Joined { .. }));
    let (at, left, aim) = (Vec2::new(2.0, -3.5), Vec2::new(0.0, -1.0), Vec2::new(0.5, -0.5));
    let appearing = |event: &Event| matches!(event, Event::WeaponAppeared { .. });

    player.drop_weapon(5, at, left).expect("sent");
    let Event::WeaponAppeared { weapon: dropped, by: None } = wait_for(&mut watcher, appearing) else { unreachable!() };
    assert_eq!((dropped.weapon, dropped.at, dropped.appears), (5, at, Appears::Dropped { toward: left }));
    let weapon = dropped.ids.expect("the server numbers it").weapon;
    player.pick_up(weapon).expect("sent");
    assert_eq!(
        wait_for(&mut watcher, |event| matches!(event, Event::WeaponTaken { .. })),
        Event::WeaponTaken { slot: 0, weapon }
    );

    player.throw_weapon(5, at, left, aim).expect("sent");
    let Event::WeaponAppeared { weapon: thrown, by: Some(_) } = wait_for(&mut watcher, appearing) else {
        unreachable!()
    };
    assert_eq!((thrown.weapon, thrown.at, thrown.appears), (5, at, Appears::Thrown { toward: left, aim }));
}

#[test]
fn an_unknown_lobby_refuses() {
    let running = Running::new();
    assert_eq!(wait_for(&mut running.join("NONE", 1001, Role::Plays), |_| true), Event::Refused);
}
