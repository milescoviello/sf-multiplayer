use std::sync::Arc;

use sf_maps::{
    Accepts, Body, Call, CallAction, Collider, DelayedSpawn, Destructible, EffectId, Explosion, GameMap, Impact,
    MapPack,
};
use sf_maps::{Faces, Node, Part, Shape, Surface, Synced, Tree, Weapon};
use sf_protocol::{MsgType, channel};
use sf_world::{ObjectState, Shot, World};

const SCENE: u32 = 6;
const CRATE: u16 = 5;
const BARREL: u16 = 9;
const BLAST: EffectId = 0;

fn node(name: &str, [y, z]: [f32; 2], scale: [f32; 3], parts: Vec<Part>) -> Node {
    let position = [0.0, y, z];
    Node {
        name: name.into(),
        parent: Some(0),
        active: true,
        layer: 0,
        position,
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale,
        parts,
    }
}

fn solid() -> Part {
    let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
    Part::Collider(Collider {
        file_order: 0,
        shape,
        trigger: false,
        enabled: true,
        surface: Surface::default(),
        hazard: None,
    })
}

fn body(mass: f32) -> Part {
    Part::Body(Body {
        file_order: 0,
        mass,
        drag: 0.0,
        angular_drag: 0.05,
        gravity: true,
        kinematic: false,
        constraints: 0,
    })
}

fn synced(index: u16) -> Part {
    Part::Synced(Synced {
        index,
        send_rate: 5.0,
        sync_rotation: true,
        only_initial_state: false,
        stops_when_kinematic: false,
    })
}

fn barrel() -> Vec<Part> {
    let fuse = DelayedSpawn {
        seconds: 1.0,
        removes_self: true,
        waits_for_start: true,
        turned: None,
        spares_its_maker: false,
        makes: Some(BLAST),
    };
    let calls = vec![Call { node: 3, action: CallAction::StartCounting }];
    let piece = Destructible { index: BARREL, threshold: 8.0, simple: false, event: true, middle: [0.0; 3], calls };
    vec![solid(), body(700.0), Part::DelayedSpawn(fuse), Part::Destructible(piece), Part::StaysKinematic]
}

fn blast() -> Tree {
    let explosion = Explosion {
        radius: 3.0,
        force: 800.0,
        object_force: 10_000.0,
        object_velocity: 1.0,
        damage: 5.0,
        at_start: true,
        repeats_for: 0.0,
        stops_motion: false,
        knocks_down_for: 0.0,
        shake: 0.0,
    };
    let burst = Node { parent: None, ..node("Blast", [0.0; 2], [1.0; 3], vec![Part::Explosion(explosion)]) };
    Tree { name: "Blast".into(), nodes: vec![burst] }
}

fn rocket() -> Tree {
    let impact =
        Impact { never_stops: false, removed_after: None, makes: Some(BLAST), calls: vec![], faces: Faces::default() };
    let flight = Part::Flight { speed: 30.0, friction: 0.0, hard_friction: false };
    let nose = Node { parent: None, ..node("Rocket", [0.0; 2], [1.0; 3], vec![flight, Part::Impact(impact)]) };
    Tree { name: "Rocket".into(), nodes: vec![nose] }
}

fn world() -> World {
    let platform =
        Part::GhostPlatform { on_seconds: 9.0, off_seconds: 9.0, start_after: 1.0, start_on: true, send_rate: 1.0 };
    let root = Node { parent: None, position: [0.0, 0.0, -40.0], ..node("Map", [0.0; 2], [1.0; 3], vec![]) };
    let nodes = vec![
        root,
        node("Floor", [-0.5, 0.0], [4.0, 1.0, 60.0], vec![solid()]),
        node("Crate", [2.0, 3.0], [1.0; 3], vec![solid(), body(100.0), synced(CRATE)]),
        node("Barrel", [0.5, 6.0], [1.0; 3], barrel()),
        node("Platform", [4.0, 12.344_999], [1.0; 3], vec![solid(), platform]),
        node(
            "Trap",
            [3.0, -8.0],
            [1.0; 3],
            vec![
                solid(),
                body(50.0),
                synced(7),
                Part::StaysKinematic,
                Part::CollisionEvent {
                    calls: vec![Call { node: 5, action: CallAction::RockFall }],
                    ignore_seconds: 0.0,
                    accepts: Accepts::Player,
                },
            ],
        ),
    ];
    let pickup = Part::WeaponPickup { id: 0, up_force: 0.0, fly_up_after: 1.0, unending: false };
    let gun = Node { parent: None, ..node("Gun", [0.0; 2], [0.5; 3], vec![solid(), body(20.0), pickup]) };
    let drop = Tree { name: "Gun".into(), nodes: vec![gun] };
    let map = GameMap { scene: SCENE, tree: Tree { name: "Map".into(), nodes }, ..GameMap::default() };
    let launcher = Weapon { id: 22, name: "RPG".into(), server_shot: Some(rocket()), ..Weapon::default() };
    let weapons = vec![Weapon { id: 0, name: "PISTOL".into(), drop, ..Weapon::default() }, launcher];
    let pack = MapPack { maps: vec![map], weapons, effects: vec![blast()], ..MapPack::default() };
    let mut world = World::new(Arc::new(pack), fastrand::Rng::with_seed(7));
    world.load(SCENE);
    world
}

fn run(world: &mut World, seconds: u32) {
    for _ in 0..seconds * 60 {
        world.advance(1.0 / 60.0);
    }
}

fn object(world: &mut World, index: u16) -> Option<ObjectState> {
    world.objects(true).into_iter().find(|object| object.index == index)
}

fn crate_z(world: &mut World) -> f32 {
    object(world, CRATE).expect("the crate is there").z
}

#[test]
fn a_crate_waits_for_the_map_to_settle_then_falls_and_goes_quiet() {
    let mut world = world();
    run(&mut world, 2);
    assert_eq!(object(&mut world, CRATE).map(|object| (object.y, object.z)), Some((2.0, 3.0)));
    run(&mut world, 10);
    let landed = object(&mut world, CRATE).expect("the crate is there");
    assert!((landed.y - 0.5).abs() < 0.02 && landed.up_y > 0.99, "{landed:?}");
    run(&mut world, 4);
    assert!(world.objects(false).iter().all(|object| object.index != CRATE));
    world.push(CRATE, 0, [0.0, -400.0]);
    run(&mut world, 1);
    assert!(crate_z(&mut world) < 2.5);
    assert!(world.objects(false).iter().any(|object| object.index == CRATE));
}

#[test]
fn a_player_shoves_a_crate_and_trips_a_trap() {
    let mut world = world();
    run(&mut world, 5);
    for step in 0..120_u8 {
        world.move_player(0, [1.2, f32::from(step) * 0.05]);
        world.advance(1.0 / 60.0);
    }
    assert!(crate_z(&mut world) > 5.0);
    world.move_player(0, [3.0, -8.0]);
    run(&mut world, 1);
    world.remove_player(0);
    run(&mut world, 3);
    assert!(object(&mut world, 7).is_none(), "the trap fell through the floor and out of the map");
}

#[test]
fn a_barrel_breaks_once_and_blows_the_crate_away() {
    let mut world = world();
    run(&mut world, 5);
    world.take_events();
    let hit =
        [&BARREL.to_le_bytes()[..], &0_i16.to_le_bytes(), &900_i16.to_le_bytes(), &1.0_f32.to_le_bytes()].concat();
    world.destroy(MsgType::OBJECT_DESTRUCTION_COLLISION, &hit);
    let before = crate_z(&mut world);
    run(&mut world, 3);
    assert!(crate_z(&mut world) < before - 0.3);
    assert!(object(&mut world, BARREL).is_none());
}

#[test]
fn a_rocket_flies_past_its_shooter_and_throws_the_crate() {
    let mut world = world();
    run(&mut world, 5);
    world.move_player(0, [1.5, -2.0]);
    world.move_player(1, [1.5, -5.0]);
    let before = crate_z(&mut world);
    let shot = |toward| Shot { from: [0.6, -2.5], toward, object: u16::MAX };
    world.shoot(0, 0, &[shot([0.0, 1.0])]);
    world.shoot(0, 22, &[shot([0.0, -1.0])]);
    run(&mut world, 1);
    assert!((crate_z(&mut world) - before).abs() < 0.01, "a pistol shot and a rocket the other way leave it alone");
    world.shoot(0, 22, &[shot([0.0, 1.0])]);
    run(&mut world, 1);
    assert!(crate_z(&mut world) > before + 0.3);
}

#[test]
fn a_spawned_gun_is_followed_and_picked_up_once() {
    let mut world = world();
    run(&mut world, 3);
    let spawned = world.spawn_weapon(0, [6.0, -3.0], false);
    assert_eq!((spawned.len(), spawned[0], spawned[1] as i8, spawned[2] as i8), (8, 0, 6, -3));
    run(&mut world, 1);
    let updates = world.take_events();
    assert!(
        updates.iter().all(|event| (event.kind, event.channel) == (MsgType::OBJECT_UPDATE, channel::OBJECT_UPDATE))
    );
    assert!(updates.len() >= 4 && updates.iter().all(|event| event.body[..2] == spawned[5..7]));
    let weapon = u16::from_le_bytes([spawned[3], spawned[4]]);
    assert!(world.take_weapon(weapon) && !world.take_weapon(weapon));
    run(&mut world, 1);
    assert_eq!(world.take_events(), []);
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
fn every_map_of_the_game_settles() {
    let game = std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA is set");
    let pack = Arc::new(sf_maps::extract(game.as_ref()).expect("the game's files are read").pack);
    for map in &pack.maps {
        let mut world = World::new(pack.clone(), fastrand::Rng::with_seed(7));
        world.load(map.scene);
        let before = world.objects(true);
        world.start_fight();
        if map.name == "Desert8" {
            run(&mut world, 5);
            for (count, weapon) in pack.weapons.iter().enumerate() {
                world.spawn_weapon(weapon.id, [11.0, count as f32 % 16.0 - 8.0], false);
                run(&mut world, 1);
            }
        }
        for weapon in pack.weapons.iter().filter(|weapon| weapon.server_shot.is_some() && map.name == "Winter7") {
            let shot = Shot { from: [6.0, 0.0], toward: [-1.0, 0.3], object: 900 + u16::from(weapon.id) };
            world.shoot(0, weapon.id, &[shot; 3]);
            run(&mut world, 1);
        }
        run(&mut world, 20);
        let after = world.objects(true);
        assert!(after.iter().all(|object| object.y.is_finite() && object.z.is_finite()), "{}", map.name);
        let breaks =
            world.take_events().iter().filter(|event| event.kind == MsgType::OBJECT_DESTRUCTION_COLLISION).count();
        let name = map.name.as_str();
        let (fuses, wrecking_ball, shot_at) = ("Western2", "Xmas8", "Winter7");
        let barrels_rain = "Western4";
        assert_eq!(breaks > 0, [fuses, barrels_rain, shot_at].contains(&name), "{breaks} pieces broke on {name}");
        if ![fuses, wrecking_ball, shot_at].contains(&name) {
            assert_eq!(after.len(), before.len(), "objects vanished from {name}");
        }
        if map.name == "Desert8" {
            let moved = |(before, after): (&ObjectState, &ObjectState)| (after.y - before.y).hypot(after.z - before.z);
            let most = before.iter().zip(&after).map(moved).fold(0.0, f32::max);
            assert!(after.len() == 162 && most < 0.5, "Desert8's stack moved {most} under falling guns");
        }
    }
}
