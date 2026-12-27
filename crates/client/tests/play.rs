use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{Affine3A, Vec2};
use sf_characters::puppet::puppet;
use sf_client::arena::Arena;
use sf_client::devices::Devices;
use sf_client::gestures::Gestures;
use sf_client::keys::Key;
use sf_client::net::{Connection, Role};
use sf_client::online::{MapTurn, Online, Props};
use sf_client::shots::Shots;
use sf_client::walls::Walls;
use sf_client::weapons::Weapons;
use sf_maps::draw::{Node, Pictures, Scene};
use sf_maps::{Collider, GameMap, MapPack, PhysicsSettings, Shape, Surface, Tree};
use sf_server::{Config, Server};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

const LEVEL: u32 = 6;
const GRAVITY: f32 = -20.0;
const FRAME: f32 = 1.0 / 60.0;
const TIMES_REAL_TIME: f32 = 3.0;

fn floor() -> Scene {
    let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
    let surface = Surface::default();
    let collider = Collider { file_order: 0, shape, trigger: false, enabled: true, surface, hazard: None };
    let node = Node {
        name: "Floor".into(),
        parent: None,
        active: true,
        position: [0.0, -1.5, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [10.0, 1.0, 80.0],
        scripts: vec![],
        network_index: None,
        weapon: None,
        layer: 0,
        mass: None,
        colliders: vec![collider],
    };
    Scene { nodes: vec![node], spawn_points: vec![[0.0, 0.0, 6.0], [0.0, 0.0, -6.0]], ..Scene::default() }
}

fn player(server: &Server, steam_id: u64) -> Online {
    let address = server.address().expect("a bound port");
    let connection = Connection::open(address, "MAIN", steam_id, Role::Plays).expect("a socket");
    let props = Props {
        colors: vec![[1.0; 4]],
        weapons: Weapons::new(&[], GRAVITY),
        shots: Shots::new(&[], &Pictures::default(), GRAVITY),
        devices: Devices::new(&[], &Pictures::default(), &[], 0, GRAVITY),
        gestures: Gestures::new(&Scene::default(), 0, GRAVITY),
        shake: None,
        announcer: None,
        talk: None,
        journey: None,
        crown: Affine3A::IDENTITY,
        fire: None,
        edges: Walls::default(),
    };
    let mut player = Online::new(connection, Role::Plays, Arena::new(puppet(), PhysicsSettings::default()), props);
    player.enter(0, &mut floor());
    player
}

fn attack(player: &mut Online, slot: u8, frame: u32) {
    let (Some(own), Some(other)) = (player.arena.neck(slot), player.arena.neck(1 - slot)) else { return };
    let away = other - own;
    player.change_key(Key::Board(KeyCode::KeyD), away.y < -0.7);
    player.change_key(Key::Board(KeyCode::KeyA), away.y > 0.7);
    player.change_key(Key::Mouse(MouseButton::Left), away.length() < 2.0 && frame.is_multiple_of(20));
    player.look_at(own + Vec2::new(0.1, away.y));
}

#[test]
fn two_players_fight_until_one_is_dead_and_the_next_map_starts_the_same_for_both() {
    let config = "listen = '127.0.0.1:0'\nmaps = 'x'\nlobby = [{ code = 'MAIN', players = 2, record = false }]";
    let config: Config = toml::from_str(config).expect("a valid config");
    let map = GameMap { scene: LEVEL, tree: Tree { name: "level6".into(), nodes: vec![] }, ..GameMap::default() };
    let pack = MapPack { maps: vec![map], ..MapPack::default() };
    let server = Server::start(&config, pack).expect("a server");
    let listening: Arc<Server> = server.clone();
    let thread = std::thread::spawn(move || listening.run());

    let mut players = [player(&server, 1001), player(&server, 1002)];
    let (mut entered, mut died, mut healths) = ([false; 2], [false; 2], [[100.0; 2]; 2]);
    let end = Instant::now() + Duration::from_secs(20);
    for frame in 0.. {
        let started = Instant::now();
        assert!(started < end, "no fight on the next map: dead {died:?}, entered {entered:?}, healths {healths:?}");
        for (index, player) in players.iter_mut().enumerate() {
            player.receive().expect("a working socket");
            if !entered[index] {
                attack(player, index as u8, frame);
            }
            if let Some(MapTurn::Load(level)) = player.step(FRAME).expect("a working socket") {
                assert_eq!((level, died), (LEVEL, [true; 2]), "both saw the death before the map changed");
                player.enter(level, &mut floor());
                entered[index] = true;
            }
            for slot in [0, 1] {
                let Some(fighter) = player.arena.fighter(slot) else { continue };
                healths[index][usize::from(slot)] = fighter.health;
                died[index] |= fighter.is_dead;
            }
        }
        if entered == [true; 2] && players.iter().all(Online::is_fight_on) {
            break;
        }
        std::thread::sleep(Duration::from_secs_f32(FRAME / TIMES_REAL_TIME).saturating_sub(started.elapsed()));
    }
    assert_eq!(healths, [[100.0; 2]; 2], "everyone starts afresh");
    for (index, place) in [(0_u8, 6.0), (1, -6.0)] {
        for player in &players {
            let neck = player.arena.neck(index).expect("both are there");
            assert!((neck.y - place).abs() < 1.0, "player {index} starts at {neck}");
        }
    }
    server.stop();
    assert_eq!(thread.join().expect("the server doesn't panic"), Ok(()));
}
