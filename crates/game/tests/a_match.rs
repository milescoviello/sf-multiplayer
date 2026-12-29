use std::sync::Arc;

use sf_characters::puppet::puppet;
use sf_characters::{Input, Limb, MAP, START};
use sf_game::{Controls, Device, Game, Happening, WeaponsSpawn};
use sf_maps::{
    Animated, Body, Collider, Curve, GameMap, Key, MapPack, Node, NodeId, Part, PhysicsSettings, Shape, StartScene,
    StateAnimation, StateCurve, Surface, Travel, Tree, Weapon,
};
use sf_physics::math::Vec3;
use sf_world::GameFiles;

const FRAME: f32 = 1.0 / 60.0;
const ROOM: NodeId = 2;
const DOOR: NodeId = 4;
const EDGE: NodeId = 0;
const FIRST: Device = Device::Keyboard;
const SECOND: Device = Device::Gamepad(0);

fn line(from: f32, to: f32) -> Curve {
    let slope = to - from;
    let key = |time: f32, value: f32| Key { time, value, slope_in: slope, slope_out: slope };
    Curve { keys: vec![key(0.0, from), key(1.0, to)] }
}

fn slides(axes: [bool; 3], first: [f32; 2], second: [f32; 2], starts_in_first: bool) -> StateAnimation {
    let state = |[from, to]: [f32; 2]| StateCurve { curve: line(from, to), duration: 1.0, multiplier: 1.0 };
    StateAnimation {
        animates: Animated::Position,
        starts_in_first,
        rect_scale: false,
        scale_with_time_scale: true,
        dont_play_for: 0.0,
        axes,
        first: state(first),
        second: state(second),
    }
}

fn solid() -> Part {
    Part::Collider(Collider {
        file_order: 0,
        shape: Shape::Box { center: [0.0; 3], size: [1.0; 3] },
        trigger: false,
        enabled: true,
        surface: Surface::default(),
        hazard: None,
    })
}

fn node(name: &str, parent: Option<NodeId>, position: [f32; 3], scale: [f32; 3], parts: Vec<Part>) -> Node {
    let rotation = [0.0, 0.0, 0.0, 1.0];
    let name = name.to_owned();
    Node { name, parent, active: true, layer: 0, position, rotation, scale, parts, file_orders: vec![] }
}

fn start_scene() -> StartScene {
    let one = [1.0; 3];
    let edge = Node { active: false, ..node("Death", None, [0.0, -40.0, 0.0], [10.0, 1.0, 60.0], vec![solid()]) };
    let door_moves = Part::StateAnimation(slides([false, true, false], [0.0, 0.0], [0.0, 4.0], true));
    let nodes = vec![
        edge,
        node("Manager", None, [0.0; 3], one, vec![]),
        node("Map", Some(1), [0.0; 3], one, vec![]),
        node("Floor", Some(ROOM), [0.0, -0.5, 0.0], [4.0, 1.0, 60.0], vec![solid()]),
        node("Door", Some(ROOM), [0.0, 1.0, -14.0], [4.0, 3.0, 0.5], vec![solid(), door_moves]),
    ];
    StartScene {
        tree: Tree { name: "start".into(), nodes },
        room: ROOM,
        door: DOOR,
        under_the_manager: vec![ROOM],
        enabled_on_start: vec![EDGE],
        disabled_on_start: vec![],
        travel: Travel {
            map: slides([false, false, true], [40.0, 0.0], [0.0, 40.0], true),
            starts_at: [0.0, 0.0, -40.0],
            players: line(0.0, 1.0),
            players_seconds: 2.0,
        },
        words_for_winners: vec!["WON".into(), "GOT IT".into()],
        sounds_for_winners: 3,
        statistics: GameMap::default(),
        camera: None,
    }
}

fn map(scene: u32, height: f32) -> GameMap {
    let nodes = vec![
        node("Map", None, [0.0, 0.0, -40.0], [1.0; 3], vec![]),
        node("Floor", Some(0), [0.0, height - 0.5, 0.0], [4.0, 1.0, 60.0], vec![solid()]),
    ];
    let spawn_points = vec![[0.0, height + 1.0, 5.0], [0.0, height + 1.0, -5.0]];
    let (name, world) = (format!("Woods{scene}"), "Woods".to_owned());
    GameMap { scene, name, world, spawn_points, tree: Tree { name: "map".into(), nodes }, ..GameMap::default() }
}

fn game() -> Game {
    let physics = PhysicsSettings { layer_masks: vec![u32::MAX; 32], ..PhysicsSettings::default() };
    let weapon = Weapon { id: 0, rarity: 5, selected: true, ..Weapon::default() };
    let pack =
        MapPack { physics, maps: vec![map(1, 0.0), map(2, 3.0)], weapons: vec![weapon], start: Some(start_scene()) };
    let body = Part::Body(Body {
        file_order: 0,
        mass: 20.0,
        drag: 0.0,
        angular_drag: 0.0,
        gravity: true,
        kinematic: false,
        is_smoothed: false,
        constraints: 0,
    });
    let pickup = Part::WeaponPickup { id: 0, up_force: 0.0, fly_up_after: 60.0, unending: false };
    let gun =
        Tree { name: "Gun".into(), nodes: vec![node("Gun", None, [0.0; 3], [1.0; 3], vec![solid(), body, pickup])] };
    let anatomy = puppet().with_drops(vec![Some(gun)]);
    Game::new(Arc::new(GameFiles { pack, anatomy }), 3).expect("a start scene")
}

fn press(devices: &[Device]) -> Controls {
    Controls { pressed: devices.to_vec(), inputs: vec![] }
}

fn run(game: &mut Game, frames: usize) -> Vec<Happening> {
    let mut happened = Vec::new();
    for _ in 0..frames {
        game.frame(FRAME, &Controls::default());
        happened.append(&mut game.happened);
    }
    happened
}

fn with_two_players() -> Game {
    let mut game = game();
    game.frame(FRAME, &press(&[FIRST, SECOND]));
    run(&mut game, 120);
    game
}

fn place(game: &Game, player: usize, limb: Limb) -> Vec3 {
    game.stage.scene.bodies[game.brawl.fighters[player].bodies[limb as usize]].pose().position
}

#[test]
fn whoever_presses_a_button_joins_once_and_only_four_fit() {
    let mut game = game();
    let devices: Vec<Device> = std::iter::once(FIRST).chain((0..5).map(Device::Gamepad)).collect();
    game.frame(FRAME, &press(&[FIRST, FIRST]));
    assert_eq!(game.controller_handler.players.len(), 1);
    game.frame(FRAME, &press(&devices));
    let ids: Vec<usize> = game.controller_handler.players.iter().map(|player| player.player_id).collect();
    assert_eq!((ids, game.manager.players_alive.len()), (vec![0, 1, 2, 3], 4));
    game.detach_device(FIRST);
    assert_eq!((game.controller_handler.players.len(), game.manager.players_alive.len()), (3, 3));
    game.frame(FRAME, &press(&[FIRST]));
    assert_eq!(game.controller_handler.players[3].player_id, 0);
}

#[test]
fn the_last_one_standing_in_the_room_wins_and_the_first_map_slides_in() {
    let mut game = with_two_players();
    game.hurt(0, 500.0, Some(1));
    assert_eq!(game.happened.iter().filter(|what| matches!(what, Happening::Won { winner: Some(1), .. })).count(), 1);
    assert!(!game.manager.in_fight && game.manager.still_in_menu && game.time.manager_time < 1.0);
    let happened = run(&mut game, 85);
    assert!(happened.is_empty() && game.time.time_scale < 0.02, "time slows down first");
    assert_eq!(run(&mut game, 30), [Happening::MapLoads]);
    assert!(!game.manager.still_in_menu && !game.brawl.levels[&START].tree.nodes[ROOM as usize].active);
    assert!(game.brawl.levels[&START].tree.nodes[EDGE as usize].active, "the edges come with the first fight");
    assert_eq!(run(&mut game, 45), [Happening::MapComes]);
    run(&mut game, 70);
    assert!(game.manager.in_fight && !game.brawl.fighters[0].is_dead);
    assert_eq!((game.manager.last_map_number, game.manager.players_alive.len()), (1, 2));
    for (player, along) in [(0, 5.0), (1, -5.0)] {
        assert!((place(&game, player, Limb::Hip).z - along).abs() < 0.5);
    }
    let stats: Vec<_> = game.controller_handler.players.iter().map(|player| player.stats).collect();
    assert_eq!([stats[0].deaths, stats[1].kills, stats[1].wins, stats[0].suicides], [1, 1, 1, 0]);
    assert_eq!(game.crown.crown_barrer, Some(1));
}

#[test]
fn the_next_map_replaces_the_last_one_and_only_one_death_counts_in_a_step() {
    let mut game = with_two_players();
    game.hurt(0, 500.0, Some(1));
    run(&mut game, 300);
    assert!(game.manager.in_fight);
    game.hurt(1, 500.0, Some(0));
    game.hurt(0, 500.0, Some(1));
    assert!(game.brawl.fighters[1].is_dead && !game.brawl.fighters[0].is_dead);
    run(&mut game, 300);
    assert_eq!((game.manager.last_map_number, game.manager.in_fight), (2, true));
    let maps: Vec<u64> = game.brawl.levels.keys().copied().collect();
    assert_eq!(maps, [MAP, START]);
    assert!(game.brawl.levels[&MAP].tree.nodes[0].position[2].abs() < 1e-6, "the map stands in the middle");
}

#[test]
fn weapons_fall_as_often_as_the_option_says() {
    let mut game = with_two_players();
    game.options.weapons_spawn = WeaponsSpawn::Never;
    game.hurt(0, 500.0, Some(1));
    run(&mut game, 700);
    assert!(game.manager.in_fight && game.brawl.loose.is_empty());
    game.options.weapons_spawn = WeaponsSpawn::Often;
    game.hurt(0, 500.0, Some(1));
    run(&mut game, 235);
    assert!(game.manager.in_fight && game.brawl.loose.is_empty());
    run(&mut game, 120);
    assert!(!game.brawl.loose.is_empty());
}

#[test]
fn a_weapon_that_lies_around_shrinks_for_a_second_when_the_map_changes() {
    let mut game = with_two_players();
    game.options.weapons_spawn = WeaponsSpawn::Often;
    game.hurt(0, 500.0, Some(1));
    run(&mut game, 355);
    assert!(!game.brawl.loose.is_empty());
    game.hurt(0, 500.0, Some(1));
    assert!((0..200).any(|_| run(&mut game, 1).contains(&Happening::MapLoads)));
    run(&mut game, 60);
    assert!(!game.brawl.loose.is_empty());
    run(&mut game, 2);
    assert!(game.brawl.loose.is_empty());
}

#[test]
fn the_door_opens_when_everyone_stands_at_it() {
    let mut game = with_two_players();
    let height = |game: &Game| game.brawl.levels[&START].place_of(DOOR as usize).position.y;
    assert_eq!((game.online_room.players_close_enough, game.online_room.players_alive), (0, 2));
    assert!((height(&game) - 1.0).abs() < 1e-3);
    for player in 0..2 {
        let away = Vec3 { x: 0.0, y: 0.0, z: -12.5 - place(&game, player, Limb::Torso).z };
        game.brawl.fighters[player].shift(&mut game.stage.scene, away);
    }
    run(&mut game, 90);
    assert_eq!(game.online_room.players_close_enough, 2);
    assert!(height(&game) > 3.0, "it opened to {}", height(&game));
}

#[test]
fn time_stands_still_while_the_game_is_paused() {
    let mut game = with_two_players();
    (game.time.pause_time, game.is_paused) = (0.0, true);
    run(&mut game, 2);
    let before = place(&game, 0, Limb::Head);
    let input = Input { movement: [1.0, 0.0], jump_pressed: true, ..Input::default() };
    for _ in 0..30 {
        game.frame(FRAME, &Controls { pressed: vec![], inputs: vec![(FIRST, input)] });
    }
    assert_eq!(place(&game, 0, Limb::Head), before);
}
