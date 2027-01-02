use sf_characters::puppet::puppet;
use sf_maps::animation::{Animator, AnimatorState, Clip, Moves, Stretch, Track, Transition};
use sf_maps::{
    AnimationType, Body, BoxOfTheRoom, Collider, Curve, EffectNumbers, GameMap, Key, Levels, MapPack, Node, NodeId,
    Part, PhysicsSettings, Shape, StartScene, StatPiece, StatWords, StateAnimation, StateCurve, Surface, Travel, Tree,
    Weapon, WeaponTiers,
};
use sf_world::GameFiles;

pub const ROOM: NodeId = 2;
pub const DOOR: NodeId = 4;
pub const EDGE: NodeId = 0;
pub const HOST_BOX: NodeId = 5;
pub const BLOCKERS: NodeId = 6;
pub const LID: NodeId = 7;
pub const BOX: [f32; 3] = [0.0, 1.0, 12.0];
pub const STATISTICS: u32 = 102;
pub const WEAPON_ON_THE_MAP: [f32; 3] = [0.0, 6.0, 1.0];

fn line(from: f32, to: f32) -> Curve {
    let slope = to - from;
    let key = |time: f32, value: f32| Key { time, value, slope_in: slope, slope_out: slope };
    Curve { keys: vec![key(0.0, from), key(1.0, to)] }
}

fn slides(axes: [bool; 3], first: [f32; 2], second: [f32; 2], starts_in_first: bool) -> StateAnimation {
    let state = |[from, to]: [f32; 2]| StateCurve { curve: line(from, to), duration: 1.0, multiplier: 1.0 };
    StateAnimation {
        animates: AnimationType::Position,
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

fn words_for_statistics() -> StatWords {
    const CHECKS: [&str; 10] = [
        "CheckForBestKiller",
        "CheckForWorstKiller",
        "CheckForFallOut",
        "CheckForBulletHits",
        "CheckForPickups",
        "CheckForBulletFired",
        "CheckForPunches",
        "CheckForBlocks",
        "CheckForBulletMissed",
        "CheckForCrownSteals",
    ];
    let wording = |check: &str| vec![vec![StatPiece::Player, StatPiece::Text(format!(" {check} ")), StatPiece::Number]];
    StatWords {
        colors: ["ONE", "TWO", "THREE", "FOUR"].map(String::from).into(),
        wordings: CHECKS.iter().map(|check| ((*check).to_owned(), wording(check))).collect(),
    }
}

fn start_scene() -> StartScene {
    let one = [1.0; 3];
    let edge = Node { active: false, ..node("Death", None, [0.0; 3], one, vec![]) };
    let door_moves = Part::StateAnimation(slides([false, true, false], [0.0, 0.0], [0.0, 4.0], true));
    let nodes = vec![
        edge,
        node("Manager", None, [0.0; 3], one, vec![]),
        node("Map", Some(1), [0.0; 3], one, vec![]),
        node("Floor", Some(ROOM), [0.0, -0.5, 0.0], [4.0, 1.0, 60.0], vec![solid()]),
        node("Door", Some(ROOM), [0.0, 1.0, -14.0], [4.0, 3.0, 0.5], vec![solid(), door_moves]),
        node("Host", Some(ROOM), BOX, one, vec![lowers_the_lid_without_its_flag()]),
        node("Blockers", Some(HOST_BOX), [0.0, 4.0, 0.0], one, vec![solid()]),
        node("Lid", Some(HOST_BOX), [0.0, 5.0, 0.0], one, vec![]),
        node("Death", Some(EDGE), [0.0, -40.0, 0.0], [10.0, 1.0, 60.0], vec![solid()]),
    ];
    StartScene {
        tree: Tree { name: "start".into(), nodes },
        room: ROOM,
        places_in_the_room: vec![None, None, Some(0), Some(1), Some(2), Some(3), Some(4), Some(5), None],
        door: DOOR,
        under_the_manager: vec![ROOM],
        enabled_on_start: vec![EDGE],
        disabled_on_start: vec![],
        enabled_when_online: vec![],
        disabled_when_online: vec![],
        online_boxes: vec![BoxOfTheRoom {
            node: HOST_BOX,
            blockers: BLOCKERS,
            particles_in_the_room: BLOCKERS,
            hosts: true,
        }],
        travel: Travel {
            map: slides([false, false, true], [40.0, 0.0], [0.0, 40.0], true),
            starts_at: [0.0, 0.0, -40.0],
            players: line(0.0, 1.0),
            players_seconds: 2.0,
        },
        words_for_winners: vec!["WON".into(), "GOT IT".into()],
        words_for_statistics: words_for_statistics(),
        sounds_for_winners: 3,
        statistics: statistics(),
        camera: None,
    }
}

fn lowers_the_lid_without_its_flag() -> Part {
    let state = |height: f32, transitions: Vec<Transition>| {
        let axes = [0.0, height, 0.0].map(|at| vec![Stretch { from: f32::MIN, cubic: [0.0, 0.0, 0.0, at] }]);
        let track = Track { node: LID, moves: Moves::Position, axes };
        AnimatorState { clip: Clip { seconds: 1.0, tracks: vec![track], ..Clip::default() }, transitions }
    };
    let goes_down = Transition { to: 1, needs_flag: Some(false), exit_time: None, seconds: 0.25 };
    Part::Animator(Animator { states: vec![state(5.0, vec![goes_down]), state(4.0, vec![])], starts_in: 0, flag: true })
}

fn statistics() -> GameMap {
    let mut own = map(STATISTICS, 0.0);
    let stat_level = own.tree.nodes.len() as NodeId;
    own.tree.nodes[0].parts.push(Part::Enables { node: stat_level, seconds: 3.0 });
    own.tree.nodes.push(Node { active: false, ..node("StatLevel", Some(0), [0.0; 3], [1.0; 3], vec![]) });
    own.places_in_file.push(2);
    own
}

fn map_with_a_gun(scene: u32, height: f32) -> GameMap {
    let mut own = map(scene, height);
    own.tree.nodes.push(node("Gun", Some(0), WEAPON_ON_THE_MAP, [1.0; 3], gun(f32::MAX)));
    own.places_in_file.push(2);
    own
}

fn map(scene: u32, height: f32) -> GameMap {
    let nodes = vec![
        node("Map", None, [0.0, 0.0, -40.0], [1.0; 3], vec![]),
        node("Floor", Some(0), [0.0, height - 0.5, 0.0], [4.0, 1.0, 60.0], vec![solid()]),
    ];
    let spawn_points = vec![[0.0, height + 1.0, 5.0], [0.0, height + 1.0, -5.0]];
    let (name, world) = (format!("Woods{scene}"), "Woods".to_owned());
    GameMap {
        scene,
        name,
        world,
        spawn_points,
        places_in_file: vec![0, 1],
        tree: Tree { name: "map".into(), nodes },
        ..GameMap::default()
    }
}

fn gun(fly_up_after: f32) -> Vec<Part> {
    let body = Part::Body(Body {
        file_order: 0,
        mass: 20.0,
        drag: 0.0,
        angular_drag: 0.0,
        gravity: true,
        kinematic: false,
        is_smoothed: false,
        collides_continuously: false,
        constraints: 0,
    });
    vec![
        solid(),
        body,
        Part::WeaponPickup {
            id: 0,
            up_force: 0.0,
            fly_up_after,
            cant_be_pickled_up_for: 1.0,
            unending: false,
            send_the_movement_ability: None,
        },
    ]
}

pub fn files() -> GameFiles {
    let physics = PhysicsSettings { layer_masks: vec![u32::MAX; 32], ..PhysicsSettings::default() };
    let weapon = Weapon { id: 0, rarity: 5, selected: true, ..Weapon::default() };
    let pack = MapPack {
        levels: Levels { forest: vec![1, 2], ..Levels::default() },
        map_categories: vec!["Woods".into()],
        physics,
        maps: vec![map(1, 0.0), map_with_a_gun(2, 3.0)],
        weapons: vec![weapon],
        weapon_tiers: WeaponTiers { weapons: vec!["Gun0".into()], ..WeaponTiers::default() },
        start: Some(start_scene()),
    };
    let gun = Tree { name: "Gun".into(), nodes: vec![node("Gun", None, [0.0; 3], [1.0; 3], gun(60.0))] };
    let anatomy = puppet().with_drops(vec![Some(gun)]);
    GameFiles { pack, anatomy, effect_numbers: EffectNumbers::default() }
}
