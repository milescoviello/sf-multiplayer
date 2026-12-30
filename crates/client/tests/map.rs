use std::sync::Arc;

use glam::{Affine3A, Vec2, Vec3};
use sf_characters::MAP;
use sf_client::arena::Arena;
use sf_client::net::BrokenPiece;
use sf_game::invented::files;
use sf_game::{Happening, MapWrapper};
use sf_maps::{Body, Collider, Destructible, GameMap, Node, Part, Shape, Surface, Synced, Tree};
use sf_world::GameFiles;

const FRAME: f32 = 1.0 / 60.0;
const SCENE: u32 = 6;
const US: usize = 0;
const CRATE: u16 = 7;
const ICE: u16 = 8;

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
    let piece =
        Destructible { index: ICE, threshold, simple, event, middle, calls: vec![], ice_destruction_audio: None };
    let nodes = vec![
        Node { position: [0.0, 0.0, -40.0], ..node("Map", 0.0, 0.0, vec![]) },
        node("Floor", 0.0, -5.5, vec![block([10.0, 1.0, 60.0])]),
        node("Loose", 12.0, 5.0, vec![body(), block([1.0; 3])]),
        node("Crate", 8.0, 5.0, vec![body(), block([1.0; 3]), Part::Synced(synced)]),
        node("Ice", 12.0, 0.0, vec![block([1.0; 3]), Part::Destructible(piece)]),
    ];
    let tree = Tree { name: "Map".into(), nodes };
    GameMap { scene: SCENE, tree, spawn_points: vec![[0.0, -4.0, -8.0]], ..GameMap::default() }
}

fn steps(arena: &mut Arena, frames: usize) {
    (0..frames).for_each(|_| arena.step(FRAME, None));
}

fn go_to(arena: &mut Arena, scene: u32) {
    let next = MapWrapper::of_scene(scene);
    arena.game.on_map_changed(next, None);
    while !arena.game.happened.contains(&Happening::ReadyUp) {
        arena.step(FRAME, None);
    }
    arena.game.start_count_down();
    while !arena.game.manager.in_fight {
        arena.step(FRAME, None);
    }
}

fn entered() -> Arena {
    let mut files = files();
    files.pack.maps.push(map());
    let mut arena = Arena::new(Arc::new(files)).expect("a start scene");
    arena.game.spawn_player(US, true, false);
    go_to(&mut arena, SCENE);
    arena
}

fn places(arena: &Arena) -> Vec<Affine3A> {
    let places = arena.fight().places_on(MAP, Some);
    (0..places.len()).map(|node| places[&node]).collect()
}

fn place(arena: &Arena, node: usize) -> Vec3 {
    places(arena)[node].translation.into()
}

#[test]
fn a_loose_thing_falls_by_itself_and_one_the_host_moves_waits_for_word() {
    let mut arena = entered();
    let waits_at = place(&arena, 3);
    steps(&mut arena, 120);
    assert!((place(&arena, 2).y - 1.0).abs() < 0.1, "it lies on the ice: {}", place(&arena, 2));
    assert!(place(&arena, 3).distance(waits_at) < 1e-4);
    for told in [3.0, 1.0] {
        arena.game.on_object_moved(CRATE, [told, 8.0], [1.0, 0.0]);
        steps(&mut arena, 12);
    }
    let glided_to = place(&arena, 3);
    assert!((glided_to.y - 1.0).abs() < 0.3 && glided_to.x.abs() < 1e-4, "{glided_to}");
}

#[test]
fn map_updates_at_the_same_clock_stay_finite() {
    let mut arena = entered();
    for told in [3.0, 1.0] {
        arena.game.on_object_moved(CRATE, [told, 8.0], [1.0, 0.0]);
    }
    for _ in 0..12 {
        arena.step(FRAME, None);
        assert!(places(&arena).iter().all(Affine3A::is_finite));
    }
}

#[test]
fn what_lies_on_a_piece_falls_once_the_host_says_that_it_broke() {
    let mut arena = entered();
    steps(&mut arena, 120);
    arena.break_a_piece(BrokenPiece { index: ICE, force: Vec2::X * 90.0, multiplier: 1.0 });
    steps(&mut arena, 120);
    assert!((place(&arena, 2).y - -4.5).abs() < 0.1, "it lies on the floor: {}", place(&arena, 2));
    assert!(arena.broken_pieces().is_empty(), "only who breaks it tells the others");
}

#[test]
#[ignore = "needs an installed copy of the game: SF_GAME_DATA=.../StickFight_Data"]
fn two_players_go_through_every_map_in_a_row() {
    let game = std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA is set");
    let files = Arc::new(GameFiles::read(game.as_ref()).expect("the game's files are read"));
    let mut arena = Arena::new(files.clone()).expect("a start scene");
    (0..2).for_each(|slot| arena.game.spawn_player(slot, slot == US, false));
    for map in &files.pack.maps {
        go_to(&mut arena, map.scene);
        steps(&mut arena, 240);
        assert!(places(&arena).iter().all(Affine3A::is_finite), "{}", map.name);
    }
}
