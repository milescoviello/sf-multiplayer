use glam::{Affine3A, Vec2, Vec3};
use sf_characters::Limb;
use sf_characters::puppet::puppet;
use sf_client::arena::Arena;
use sf_client::net::{BrokenPiece, MovedObject};
use sf_client::walls::Walls;
use sf_maps::{Body, Collider, Destructible, GameMap, Node, Part, PhysicsSettings, Shape, Surface, Synced, Tree};
use sf_world::GameFiles;

const FRAME: f32 = 1.0 / 60.0;
const US: u8 = 0;
const CRATE: u16 = 7;
const ICE: u16 = 8;
const PLACES_IN_FILE: [u32; 5] = [0, 2, 5, 6, 9];

fn node(name: &str, along: f32, up: f32, parts: Vec<Part>) -> Node {
    let (rotation, scale, position) = ([0.0, 0.0, 0.0, 1.0], [1.0; 3], [0.0, up, along]);
    let parent = (name != "Map").then_some(0);
    Node { name: name.into(), parent, active: true, layer: 0, position, rotation, scale, parts, file_orders: vec![] }
}

fn block(size: [f32; 3]) -> Part {
    let (surface, shape) = (Surface::default(), Shape::Box { center: [0.0; 3], size });
    Part::Collider(Collider { file_order: 0, shape, trigger: false, enabled: true, surface, hazard: None })
}

fn body() -> Part {
    let (mass, drag, angular_drag, gravity, constraints) = (100.0, 0.0, 0.05, true, 0);
    Part::Body(Body {
        file_order: 0,
        mass,
        drag,
        angular_drag,
        gravity,
        kinematic: false,
        is_smoothed: false,
        constraints,
    })
}

fn map() -> GameMap {
    let (send_rate, sync_rotation, only_initial_state, stops_when_kinematic) = (5.0, true, false, false);
    let synced = Synced { index: CRATE, send_rate, sync_rotation, only_initial_state, stops_when_kinematic };
    let (threshold, simple, event, middle) = (8.0, true, false, [0.0; 3]);
    let piece = Destructible { index: ICE, threshold, simple, event, middle, calls: vec![] };
    let nodes = vec![
        Node { position: [0.0, 0.0, -40.0], ..node("Map", 0.0, 0.0, vec![]) },
        node("Floor", 0.0, -5.5, vec![block([10.0, 1.0, 60.0])]),
        node("Loose", 12.0, 5.0, vec![body(), block([1.0; 3])]),
        node("Crate", 8.0, 5.0, vec![body(), block([1.0; 3]), Part::Synced(synced)]),
        node("Ice", 12.0, 0.0, vec![block([1.0; 3]), Part::Destructible(piece)]),
    ];
    let tree = Tree { name: "Map".into(), nodes };
    GameMap { scene: 6, tree, places_in_file: PLACES_IN_FILE.to_vec(), ..GameMap::default() }
}

fn entered() -> Arena {
    let mut arena = Arena::new(puppet(), PhysicsSettings::default());
    arena.play(US, Vec2::ZERO);
    arena.enter(&Walls::default(), Some(&map()), true);
    arena
}

fn place(arena: &Arena, node: usize) -> Vec3 {
    let places = arena.map_places();
    let place: Affine3A = places[&(PLACES_IN_FILE[node] as usize)];
    place.translation.into()
}

#[test]
fn a_loose_thing_falls_by_itself_and_one_the_host_moves_waits_for_word() {
    let mut arena = entered();
    let waits_at = place(&arena, 3);
    (0..120).for_each(|_| arena.step(FRAME, 1.0));
    assert!((place(&arena, 2).y - 1.0).abs() < 0.1, "it lies on the ice: {}", place(&arena, 2));
    assert!(place(&arena, 3).distance(waits_at) < 1e-4);

    for told in [3.0, 1.0] {
        arena.move_objects([MovedObject { index: CRATE, position: [told, 8.0], up: [1.0, 0.0] }]);
        (0..12).for_each(|_| arena.step(FRAME, 1.0));
    }
    let glided_to = place(&arena, 3);
    assert!((glided_to.y - 1.0).abs() < 0.3 && glided_to.x.abs() < 1e-4, "{glided_to}");
}

#[test]
fn map_updates_at_the_same_clock_stay_finite() {
    let mut arena = entered();
    for told in [3.0, 1.0] {
        arena.move_objects([MovedObject { index: CRATE, position: [told, 8.0], up: [1.0, 0.0] }]);
    }
    for _ in 0..12 {
        arena.step(FRAME, 1.0);
        assert!(arena.map_places().values().all(Affine3A::is_finite));
    }
}

#[test]
fn a_map_arrives_without_moving_the_players() {
    let mut arena = Arena::new(puppet(), PhysicsSettings::default());
    arena.play(US, Vec2::ZERO);
    let hip = |arena: &Arena| arena.fight().limbs(US).expect("our fighter")[Limb::Hip as usize].translation;
    let before = hip(&arena);
    arena.enter(&Walls::default(), Some(&map()), true);
    assert!((hip(&arena) - before).length() < 1e-4);
}

#[test]
fn what_lies_on_a_piece_falls_once_the_host_says_that_it_broke() {
    let mut arena = entered();
    (0..120).for_each(|_| arena.step(FRAME, 1.0));
    arena.break_a_piece(BrokenPiece { index: ICE, force: Vec2::X * 90.0, multiplier: 1.0 });
    (0..120).for_each(|_| arena.step(FRAME, 1.0));
    assert!((place(&arena, 2).y - -4.5).abs() < 0.1, "it lies on the floor: {}", place(&arena, 2));
    assert!(arena.take_broken_pieces().is_empty(), "only who breaks it tells the others");
}

#[test]
#[ignore = "needs an installed copy of the game: SF_GAME_DATA=.../StickFight_Data"]
fn two_players_go_through_every_map_in_a_row() {
    let game = std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA is set");
    let files = GameFiles::read(game.as_ref()).expect("the game's files are read");
    let mut arena = Arena::new(files.anatomy.clone(), files.pack.physics.clone());
    arena.start.clone_from(&files.pack.start);
    for slot in [0, 1] {
        arena.play(slot, Vec2::new(5.0, f32::from(slot)));
    }
    for map in &files.pack.maps {
        arena.enter(&Walls::default(), Some(map), true);
        let point = |slot: u8| map.spawn_points.get(usize::from(slot)).unwrap_or(&map.spawn_points[0]);
        arena.begin_at(|slot| Vec2::new(point(slot)[1], point(slot)[2]));
        arena.let_them_fight(true, false);
        (0..240).for_each(|_| arena.step(FRAME, 1.0));
        assert!(arena.map_places().values().all(Affine3A::is_finite), "{}", map.name);
    }
}
