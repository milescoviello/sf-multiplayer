use std::sync::Arc;

use sf_characters::puppet::{GUN, puppet};
use sf_characters::{FightingState, Report};
use sf_maps::{
    AcceptedCollisions, AnimationType, Body, Call, CallAction, Collider, Curve, DelayedSpawn, Destructible, EffectId,
    EffectNumbers, Explosion, GameMap, Impact, Makes, MapPack, Node, Part, PhysicsSettings, Shape, StartScene,
    StatWords, StateAnimation, StateCurve, Surface, Synced, Travel, Tree, UnityRandom,
};
use sf_protocol::{MsgType, channel};
use sf_world::{GameFiles, ObjectState, PlayerUpdate, Shot, World};

const SCENE: u32 = 6;
const CRATE: u16 = 5;
const TRAP: u16 = 7;
const BARREL: u16 = 9;
const BLAST: EffectId = 0;
const STEP: f64 = 1.0 / 60.0;
const WALL_Z: f32 = -10.0;

fn node(name: &str, [y, z]: [f32; 2], scale: [f32; 3], parts: Vec<Part>) -> Node {
    let (position, rotation) = ([0.0, y, z], [0.0, 0.0, 0.0, 1.0]);
    Node {
        name: name.into(),
        parent: Some(0),
        active: true,
        layer: 0,
        position,
        rotation,
        scale,
        parts,
        file_orders: vec![],
    }
}

fn alone(name: &str, parts: Vec<Part>) -> Tree {
    Tree { name: name.into(), nodes: vec![Node { parent: None, ..node(name, [0.0; 2], [1.0; 3], parts) }] }
}

fn solid() -> Part {
    let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
    let (trigger, enabled, surface, hazard) = (false, true, Surface::default(), None);
    Part::Collider(Collider { file_order: 0, shape, trigger, enabled, surface, hazard })
}

fn body(mass: f32) -> Part {
    let (drag, angular_drag, gravity, kinematic, is_smoothed) = (0.0, 0.05, true, false, false);
    Part::Body(Body {
        file_order: 0,
        mass,
        drag,
        angular_drag,
        gravity,
        kinematic,
        is_smoothed,
        collides_continuously: false,
        constraints: 0,
    })
}

fn synced(index: u16) -> Part {
    Part::Synced(Synced { index, ..Synced::default() })
}

fn barrel(node: u32) -> Vec<Part> {
    let fuse =
        DelayedSpawn { seconds: 1.0, removes_self: true, waits_for_start: true, turned: None, makes: Some(BLAST) };
    let calls = vec![Call { node, action: CallAction::StartCounting }];
    let piece = Destructible { index: BARREL, threshold: 8.0, event: true, calls, ..Destructible::default() };
    vec![solid(), body(700.0), Part::DelayedSpawn(fuse), Part::Destructible(piece)]
}

fn blast() -> Tree {
    let explosion = Explosion {
        radius: 3.0,
        force: 800.0,
        non_player_force: 10_000.0,
        non_player_velocity_change: 1.0,
        damage: 5.0,
        screen_shake_force: 0.0,
        fall: 0.0,
        auto: true,
        only_this_layer: -1,
        spam: false,
        remove_force: false,
        stop_after: 0.0,
    };
    alone("Blast", vec![Part::Explosion(explosion), Part::RemoveAfter { seconds: 1.0 }])
}

fn stands_still(animates: AnimationType) -> StateAnimation {
    let curve = || StateCurve { curve: Curve { keys: vec![] }, duration: 1.0, multiplier: 1.0 };
    StateAnimation {
        animates,
        axes: [false; 3],
        first: curve(),
        second: curve(),
        starts_in_first: true,
        rect_scale: true,
        scale_with_time_scale: false,
        dont_play_for: 0.0,
    }
}

fn start_scene() -> StartScene {
    let wall = |name: &str, z: f32| Node { parent: None, ..node(name, [0.0, z], [4.0, 9.0, 1.0], vec![solid()]) };
    let travel = Travel {
        map: stands_still(AnimationType::Position),
        starts_at: [0.0; 3],
        players: Curve { keys: vec![] },
        players_seconds: 1.0,
    };
    StartScene {
        tree: Tree { name: "start".into(), nodes: vec![wall("Barriers", WALL_Z), wall("Map", 1.0)] },
        room: 1,
        places_in_the_room: vec![None, Some(0)],
        door: 1,
        under_the_manager: vec![1],
        enabled_on_start: vec![],
        disabled_on_start: vec![],
        enabled_when_online: vec![],
        disabled_when_online: vec![],
        online_boxes: vec![],
        travel,
        words_for_statistics: StatWords::default(),
        words_for_winners: vec![],
        sounds_for_winners: 0,
        statistics: GameMap::default(),
        camera: None,
    }
}

fn world() -> World {
    let platform =
        Part::GhostPlatform { on_seconds: 9.0, off_seconds: 9.0, start_after: 1.0, start_on: true, send_rate: 1.0 };
    let blink = Part::StateAnimation(stands_still(AnimationType::Scale));
    let trips = Part::CollisionEvent {
        calls: vec![Call { node: 5, action: CallAction::RockFall }],
        ignore_seconds: 0.0,
        accepts: AcceptedCollisions::Player,
    };
    let rains =
        Part::ObjectSpawner { spawnable: 0, start_delay: 0.0, rate: 0.5, random: 0.0, limit: 1, sync_position: false };
    let root = Node { parent: None, position: [0.0, 0.0, -40.0], ..node("Map", [0.0; 2], [1.0; 3], vec![]) };
    let nodes = vec![
        root,
        node("Floor", [-0.5, 0.0], [4.0, 1.0, 60.0], vec![solid()]),
        node("Crate", [2.0, 3.0], [1.0; 3], vec![solid(), body(100.0), synced(CRATE)]),
        node("Barrel", [0.5, 6.0], [1.0; 3], barrel(3)),
        node("Platform", [4.0, 12.344_999], [1.0; 3], vec![solid(), platform, blink]),
        node("Trap", [3.0, -8.0], [1.0; 3], vec![solid(), body(50.0), synced(TRAP), Part::StaysKinematic, trips]),
        node("Rain", [8.0, 20.0], [1.0; 3], vec![rains]),
    ];
    let map = GameMap { scene: SCENE, tree: Tree { name: "Map".into(), nodes }, ..GameMap::default() };
    let physics = PhysicsSettings { layer_masks: vec![u32::MAX; 32], ..PhysicsSettings::default() };
    let mut anatomy = puppet();
    let pickup = Part::WeaponPickup {
        id: GUN as i32,
        up_force: 0.0,
        fly_up_after: 1.0,
        cant_be_pickled_up_for: 1.0,
        unending: false,
        send_the_movement_ability: None,
    };
    let drops = vec![Some(alone("Gun", vec![solid(), body(20.0), pickup]))];
    let lands =
        Impact { never_stops: false, removed_after: None, makes: Some(BLAST), calls: vec![], faces: <_>::default() };
    let shots = vec![Some(alone("Shell", vec![Part::Impact(lands)]))];
    let spawnables = vec![alone("Loose barrel", barrel(0))];
    anatomy = anatomy.with_drops(drops).with_makes(Makes { shots, effects: vec![blast()], spawnables, present: None });
    let pack = MapPack { maps: vec![map], physics, start: Some(start_scene()), ..MapPack::default() };
    let mut world = World::new(
        Arc::new(GameFiles { pack, anatomy, effect_numbers: EffectNumbers::default() }),
        UnityRandom::new(7),
    );
    world.load(SCENE);
    world
}

fn run(world: &mut World, seconds: u32) {
    for _ in 0..seconds * 60 {
        world.advance(STEP);
    }
}

fn fighting() -> World {
    let mut world = world();
    world.start_fight();
    run(&mut world, 3);
    world.take_events();
    world
}

fn object(world: &mut World, index: u16) -> Option<ObjectState> {
    world.objects(true).into_iter().find(|object| object.index == index)
}

fn crate_z(world: &mut World) -> f32 {
    object(world, CRATE).expect("the crate is there").z
}

fn stands(place: [f32; 2]) -> PlayerUpdate {
    let report = Report { aim: [0.0, 1.0], stick_up: 0.0, movement: 0, stance: FightingState::Idle, weapon: None };
    PlayerUpdate { place, report, shots: vec![], sent: None }
}

fn hard_hit(object: u16) -> Vec<u8> {
    [&object.to_le_bytes()[..], &0_i16.to_le_bytes(), &900_i16.to_le_bytes(), &1.0_f32.to_le_bytes()].concat()
}

#[test]
fn a_map_stands_still_until_the_countdown_ends() {
    let mut world = world();
    run(&mut world, 5);
    let before = object(&mut world, CRATE).expect("the crate is there");
    assert!((before.y - 2.0).abs() < 0.03 && (before.z - 3.0).abs() < 1e-5, "{before:?}");
    world.start_fight();
    run(&mut world, 1);
    assert_eq!(object(&mut world, CRATE), Some(before));
    run(&mut world, 10);
    let landed = object(&mut world, CRATE).expect("the crate is there");
    assert!((landed.y - 0.5).abs() < 0.02 && landed.up_y > 0.99, "{landed:?}");
    run(&mut world, 4);
    assert!(world.objects(false).iter().all(|object| object.index != CRATE));
    world.push(CRATE, 0, [0.0, -400.0]);
    run(&mut world, 1);
    assert!(crate_z(&mut world) < landed.z - 0.1);
    assert!(world.objects(false).iter().any(|object| object.index == CRATE));
}

#[test]
fn the_walls_of_the_start_scene_stay_and_its_room_is_gone() {
    let mut world = fighting();
    for _ in 0..10 {
        world.push(CRATE, 0, [0.0, -1500.0]);
        run(&mut world, 1);
    }
    let z = crate_z(&mut world);
    assert!((WALL_Z + 0.9..WALL_Z + 1.2).contains(&z), "the crate is at {z}");
}

#[test]
fn a_player_shoves_a_crate_and_trips_a_trap() {
    let mut world = fighting();
    for step in 0..240_u8 {
        world.hear(0, &stands([1.2, f32::from(step) * 0.03]));
        world.advance(STEP);
    }
    assert!(crate_z(&mut world) > 3.8);
    for _ in 0..120 {
        world.hear(1, &stands([3.0, -8.0]));
        world.advance(STEP);
    }
    world.remove_player(1);
    run(&mut world, 3);
    assert!(object(&mut world, TRAP).is_none(), "the trap fell through the floor and out of the map");
}

#[test]
fn a_barrel_breaks_once_and_blows_the_crate_away() {
    let mut world = fighting();
    world.destroy(MsgType::OBJECT_DESTRUCTION_COLLISION, &hard_hit(BARREL));
    let before = crate_z(&mut world);
    run(&mut world, 3);
    assert!(crate_z(&mut world) < before - 0.3);
    assert!(object(&mut world, BARREL).is_none());
}

#[test]
fn a_shot_pushes_the_crate_only_when_its_shooter_tells() {
    let mut world = fighting();
    world.hear(0, &stands([1.5, -1.0]));
    world.hear(1, &stands([1.5, -5.0]));
    let before = crate_z(&mut world);
    world.shoot(0, GUN as u8, &[Shot { from: [0.6, -1.5], toward: [0.0, 1.0], object: u16::MAX }]);
    run(&mut world, 1);
    assert!((crate_z(&mut world) - before).abs() < 0.01, "{} {before}", crate_z(&mut world));
    world.push(CRATE, 0, [0.0, 300.0]);
    run(&mut world, 1);
    assert!(crate_z(&mut world) > before + 0.3, "{} {before}", crate_z(&mut world));
}

#[test]
fn a_dropped_gun_is_followed_and_picked_up_once() {
    let mut world = fighting();
    let spawned = world.spawn_weapon(GUN as u8, [6.0, -3.0], false);
    assert_eq!((spawned.len(), spawned[0], spawned[1] as i8, spawned[2] as i8), (8, 0, 6, -3));
    let told = |world: &mut World| {
        world.take_events();
        run(world, 1);
        let updates = world.take_events().into_iter().filter(|event| event.body[..2] == spawned[5..7]);
        updates.map(|event| (event.kind, event.channel)).collect::<Vec<_>>()
    };
    let five_a_second = vec![(MsgType::OBJECT_UPDATE, channel::OBJECT_UPDATE); 5];
    assert_eq!(told(&mut world), five_a_second);
    run(&mut world, 10);
    assert_eq!(told(&mut world), five_a_second, "a gun that lies still is told of too");
    let weapon = u16::from_le_bytes([spawned[3], spawned[4]]);
    assert!(world.take_weapon(weapon) && !world.take_weapon(weapon));
    assert_eq!(told(&mut world), []);
}

#[test]
fn a_weapon_dropped_before_the_first_map_can_be_picked_up_once() {
    let mut world = World::new(
        Arc::new(GameFiles { pack: MapPack::default(), anatomy: puppet(), effect_numbers: EffectNumbers::default() }),
        UnityRandom::new(7),
    );
    let dropped = world.drop_weapon(&[1, 0, 0, 0, 0, 0, 100]);
    let weapon = u16::from_le_bytes([dropped[7], dropped[8]]);
    assert!(world.take_weapon(weapon) && !world.take_weapon(weapon));
}

#[test]
fn what_a_map_throws_in_is_told_to_everyone_and_breaks_by_its_number() {
    let mut world = world();
    world.start_fight();
    run(&mut world, 2);
    let events = world.take_events();
    let spawned = events.iter().find(|event| event.kind == MsgType::OBJECT_SPAWNED).expect("a barrel falls in");
    let number = u16::from_le_bytes([spawned.body[23], spawned.body[24]]);
    let is_told = |world: &mut World| world.take_events().iter().any(|event| event.body[..2] == number.to_le_bytes());
    world.destroy(MsgType::OBJECT_DESTRUCTION_COLLISION, &hard_hit(number));
    run(&mut world, 1);
    assert!(is_told(&mut world), "it still burns");
    run(&mut world, 1);
    world.take_events();
    run(&mut world, 1);
    assert!(!is_told(&mut world), "it blew up");
}

#[test]
fn a_platform_is_known_by_its_place_before_the_map_slides_in() {
    let platforms = world().platforms();
    let [platform] = platforms.as_slice() else { panic!("one platform") };
    assert_eq!(platform.key.map(|value| format!("{value:.3}")), ["4.000", "-27.660"]);
    assert_eq!((platform.position[1], platform.state.as_slice()), (4.0, &[1][..]));
}

#[test]
#[ignore = "needs an installed copy of the game: SF_GAME_DATA=.../StickFight_Data"]
fn the_game_can_be_saved_and_read_back() {
    let game = std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA is set");
    let files = GameFiles::read(game.as_ref()).expect("the game's files are read");
    let path = std::env::temp_dir().join(format!("sf-world-{}.json.gz", std::process::id()));
    files.save(&path).expect("the file is written");
    let loaded = GameFiles::read(&path);
    std::fs::remove_file(&path).expect("the file is removed");
    let [first, second] = [files, loaded.expect("the file is read back")].map(|files| format!("{files:?}"));
    let is_same = first == second;
    assert!(is_same);
}

#[test]
#[ignore = "needs an installed copy of the game: SF_GAME_DATA=.../StickFight_Data"]
fn every_map_of_the_game_plays() {
    let game = std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA is set");
    let files = Arc::new(GameFiles::read(game.as_ref()).expect("the game's files are read"));
    let weapons = files.pack.weapons.iter().cycle();
    for (map, weapon) in files.pack.maps.iter().zip(weapons) {
        let mut world = World::new(files.clone(), UnityRandom::new(7));
        world.load(map.scene);
        world.start_fight();
        run(&mut world, 1);
        world.hear(0, &stands([2.0, -2.0]));
        world.spawn_weapon(weapon.id, [11.0, 0.0], false);
        let shot = Shot { from: [6.0, 0.0], toward: [-1.0, 0.3], object: 900 };
        world.shoot(0, weapon.id, &[shot; 3]);
        run(&mut world, 5);
        let after = world.objects(true);
        assert!(after.iter().all(|object| object.y.is_finite() && object.z.is_finite()), "{}", map.name);
    }
}
