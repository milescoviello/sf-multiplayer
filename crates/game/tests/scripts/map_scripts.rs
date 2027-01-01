use sf_maps::{
    AnimationType, AreaSpawner, Body, Call, CallAction, Collider, ConstantForce, DelayedSpawn, LavaFlow, Node, Part,
    PathMover, Shape, Spawn, SpawnObject, StateAnimation, StateCurve, Surface, Tree,
};
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::{from_euler_degrees, stored_rotation};
use sf_stage::{Frame, Happening, Level, Luck, MapSound, Materials, Side, Stage, fade_the_sound_of_lava};

use crate::curves::curve;
use crate::dice::Dice;
use crate::level_selection::start;
use crate::{Answers, compare, hex, list, yes};

pub const OWN: usize = 1;
pub const OTHER: usize = 2;
const CLOCK: usize = 3;

#[derive(Default)]
struct Set {
    own: Vec<Part>,
    layer: u8,
    timers: Vec<Part>,
    below: Vec<Node>,
    each_frame: EachFrame,
    adds_up_exactly: bool,
}

type Before = Box<dyn Fn(&mut Level, &mut Stage, &mut Dice)>;
type After = Box<dyn FnMut(&Level, &Stage, f32, &mut Answers)>;

struct EachFrame {
    before: Before,
    after: After,
}

impl Default for EachFrame {
    fn default() -> Self {
        Self { before: Box::new(|_, _, _| {}), after: Box::new(|_, _, _, _| {}) }
    }
}

impl From<Part> for Set {
    fn from(own: Part) -> Self {
        Self { own: vec![own], ..Self::default() }
    }
}

pub fn share(dice: &mut Dice, parts: f32) -> f32 {
    dice.roll(9) as f32 / parts
}

pub fn at(dice: &mut Dice) -> Vec3 {
    let mut roll = |parts: f32| (dice.roll(17) as f32 - 8.0) / parts;
    vec3(0.0, roll(3.0), roll(1.7))
}

pub fn words(value: &[f32]) -> String {
    value.iter().map(|part| format!("{:08x}", (part + 0.0).to_bits())).collect::<Vec<_>>().join(",")
}

fn turn_in_words(turn: Quat) -> String {
    words(&[turn.x, turn.y, turn.z, turn.w])
}

pub fn node(name: &str, parent: Option<u32>, at: Vec3, parts: Vec<Part>) -> Node {
    Node {
        name: name.into(),
        parent,
        active: name != "other",
        layer: 0,
        position: at.to_array(),
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
        parts,
        file_orders: vec![],
    }
}

pub fn turned(degrees: f32) -> Quat {
    stored_rotation(from_euler_degrees([degrees, 0.0, 0.0]))
}

pub fn turned_by(degrees: f32) -> [f32; 4] {
    let Quat { x, y, z, w } = turned(degrees);
    [x, y, z, w]
}

pub fn a_body() -> Part {
    Part::Body(Body {
        file_order: 0,
        mass: 1.0,
        drag: 0.0,
        angular_drag: 0.0,
        gravity: true,
        kinematic: false,
        is_smoothed: false,
        collides_continuously: false,
        constraints: 0,
    })
}

fn timer(dice: &mut Dice, node: usize, action: CallAction) -> Part {
    let seconds = share(dice, 20.0);
    let repeat = dice.chance();
    let within = share(dice, 9.0);
    let disable_after = dice.of(&[f32::INFINITY, within]);
    let calls = vec![Call { node: node as u32, action }];
    Part::TimeEvent { seconds, calls, repeat, disable_after, once: dice.chance(), enabled: true }
}

fn timers(dice: &mut Dice, actions: &[CallAction]) -> Vec<Part> {
    actions.iter().map(|action| timer(dice, OWN, *action)).collect()
}

fn tell_what_happened(level: &mut Level, side: Side, told: &mut Answers) {
    for happening in std::mem::take(&mut level.happened) {
        match happening {
            Happening::Make { effect: made, place, .. } => {
                told.say(format_args!(
                    "makes thing{made}(Clone) {} {}",
                    words(&place.position.to_array()),
                    turn_in_words(stored_rotation(place.rotation))
                ));
            }
            Happening::Spawn { spawnable, place, degrees, is_shared, .. } if side.is_online() => {
                let (at, turned) = (words(&place.position.to_array()), words(&degrees.to_array()));
                told.say(format_args!("spawns thing{spawnable} {at} {turned} {}", yes(is_shared)));
            }
            Happening::Spawn { spawnable, place, .. } => {
                let turned = turn_in_words(stored_rotation(place.rotation));
                let at = words(&place.position.to_array());
                told.say(format_args!("makes thing{spawnable}(Clone) {at} {turned}"));
            }
            Happening::Heard(MapSound::GhostPlatform) => told.say("sounds"),
            Happening::Choose { node, chosen } if side == Side::Host => {
                told.say(format_args!("tells {}", hex(&level.map_info_of_a_choice(node, &chosen))));
            }
            _ => {}
        }
    }
}

fn tell_the_pushes(level: &Level, stage: &mut Stage, told: &mut Answers) {
    for body in level.bodies() {
        let body = &mut stage.scene.bodies[body];
        for (push, mode) in [(&mut body.kick, 2), (&mut body.push, 5)] {
            let push = std::mem::replace(push, Vec3::ZERO);
            if push != Vec3::ZERO {
                told.say(format_args!("pushes {} {mode}", words(&push.to_array()).replace(',', " ")));
            }
        }
    }
}

fn tell(level: &mut Level, side: Side, told: &mut Answers) {
    tell_what_happened(level, side, told);
    let is_other_on = yes(level.tree.nodes[OTHER].active);
    if level.is_destroyed(OWN) {
        return told.say(format_args!("gone {is_other_on}"));
    }
    let place = level.object_of(OWN).place();
    let own = &level.tree.nodes[OWN];
    let force = own.parts.iter().find_map(|part| match part {
        Part::ConstantForce(own) => Some(own.force[1]),
        _ => None,
    });
    told.say(format_args!(
        "{} {} {} {} {} {is_other_on} {}",
        words(&place.position.to_array()),
        words(&own.rotation),
        words(&own.scale),
        yes(own.active),
        own.layer,
        words(&[force.unwrap_or_default()]),
    ));
}

fn play(script: &str, set: impl Fn(&mut Dice) -> Set) {
    compare(&format!("Map.{script}"), |dice, told| {
        let mut stage = Stage::new(&sf_maps::PhysicsSettings::default());
        stage.random = start(dice);
        let map = at(dice);
        let scale = [1.0, (1 + dice.roll(9)) as f32 / 7.0, (1 + dice.roll(9)) as f32 / 3.0];
        let there = at(dice) * dice.of(&[1.0, 1.0, 5.0]);
        let degrees = dice.roll(2880) as f32 / 4.0 - 360.0;
        let degrees = dice.of(&[0.0, 0.0, degrees]);
        let Set { own, layer, timers, below, mut each_frame, adds_up_exactly } = set(dice);
        let mut own = node("own", Some(0), there, own);
        (own.rotation, own.scale, own.layer) = (turned_by(degrees), scale, layer);
        let mut nodes = vec![
            node("map", None, map, vec![]),
            own,
            node("other", Some(0), Vec3::ZERO, vec![]),
            node("clock", Some(0), Vec3::ZERO, timers),
        ];
        nodes.extend(below);
        let is_fight_on = dice.chance();
        let is_in_the_menu = dice.one_in(4);
        let is_online = dice.one_in(3);
        let hosts = dice.chance();
        let side = if !is_online {
            Side::Alone
        } else if hosts {
            Side::Host
        } else {
            Side::Guest
        };
        stage.side = side;
        let mut level = Level::load(&mut stage, &Tree { name: "Map".into(), nodes }, Luck::default());
        (level.is_fight_on, level.is_in_the_menu) = (is_fight_on, is_in_the_menu);
        tell_the_pushes(&level, &mut stage, told);
        tell(&mut level, side, told);
        (each_frame.after)(&level, &stage, 0.0, told);
        for _ in 0..40 {
            let seconds = (1 + dice.roll(6)) as f32 / if adds_up_exactly { 64.0 } else { 60.0 };
            let speed = dice.roll(9) as f32 - 4.0;
            if let Some(body) = level.added.bodies[OWN] {
                stage.scene.bodies[body].velocity = vec3(0.0, speed, 0.0);
            }
            level.begin_a_frame(seconds);
            (each_frame.before)(&mut level, &mut stage, dice);
            level.before_the_step(&mut stage);
            level.update(&mut stage, Frame::of(seconds));
            tell_the_pushes(&level, &mut stage, told);
            tell(&mut level, side, told);
            (each_frame.after)(&level, &stage, seconds, told);
        }
    });
}

#[test]
fn move_object() {
    play("MoveObject", |dice| Part::SteadyMove { speed: share(dice, 7.0) - 3.0 }.into());
}

#[test]
fn random_variation() {
    play("RandomVariation", |dice| {
        let (scale, position) = (share(dice, 20.0), share(dice, 5.0));
        Part::RandomVariation { scale, position, rotation: dice.roll(200) as f32 }.into()
    });
}

#[test]
fn random_scale() {
    play("RandomScale", |dice| {
        let min = share(dice, 20.0);
        let max = min + share(dice, 9.0);
        Part::RandomSize { between: [min, max], curve: curve(dice) }.into()
    });
}

#[test]
fn spin() {
    play("Spin", |dice| {
        let degrees_per_second =
            [dice.roll(900) as f32 - 450.0, dice.of(&[0.0, 0.0, 50.0]), dice.of(&[0.0, 0.0, -70.0])];
        let curve = curve(dice);
        let mut maybe = |parts: f32| {
            let seconds = share(dice, parts);
            dice.of(&[0.0, seconds])
        };
        let start_seconds = maybe(9.0);
        Part::Spin { degrees_per_second, start_seconds, delay: maybe(20.0), curve }.into()
    });
}

#[test]
fn help_up() {
    play("HelpUp", |dice| {
        let force = ConstantForce {
            force: [0.0, share(dice, 0.07), 0.0],
            relative_force: [0.0; 3],
            torque: [0.0; 3],
            relative_torque: [0.0; 3],
        };
        let own = vec![a_body(), Part::ConstantForce(force), Part::LiftsMoreWhenRising];
        Set { own, ..Set::default() }
    });
}

#[test]
fn shrink_over_time() {
    play("ShrinkOverTime", |dice| Part::Shrinks { seconds: (1 + dice.roll(9)) as f32 / 7.0 }.into());
}

#[test]
fn remove_after_seconds() {
    play("RemoveAfterSeconds", |dice| Part::RemoveAfter { seconds: share(dice, 9.0) }.into());
}

#[test]
fn remove_off_screen() {
    play("RemoveOffScreen", |_| Part::RemovedOffScreen.into());
}

#[test]
fn ignore_player_when_off_screen() {
    play("IgnorePlayerWhenOffScreen", |dice| Set {
        own: vec![Part::HiddenBelowScreen],
        layer: dice.roll(32) as u8,
        ..Set::default()
    });
}

#[test]
fn enable_after_frame() {
    play("EnableAfterFrame", |_| Part::EnablesAfterFrame { node: OTHER as u32 }.into());
}

#[test]
fn enable_object() {
    play("EnableObject", |dice| Part::Enables { node: OTHER as u32, seconds: share(dice, 9.0) }.into());
}

#[test]
fn time_event() {
    play("TimeEvent", |dice| {
        let own = timer(dice, OWN, CallAction::SpawnObject);
        let (can_only_be_called_once, identity_rotation, mirror_layers) = (false, false, false);
        let made = SpawnObject { obj: Some(0), can_only_be_called_once, identity_rotation, mirror_layers };
        let calls = [CallAction::FireTimeEvent, CallAction::StopTimeEvent, CallAction::StopAndHideTimeEvent];
        Set { own: vec![own, Part::SpawnObject(made)], timers: timers(dice, &calls), ..Set::default() }
    });
}

#[test]
fn spawn_object() {
    play("SpawnObject", |dice| {
        let (can_only_be_called_once, identity_rotation) = (dice.chance(), dice.chance());
        let own = SpawnObject { obj: Some(0), can_only_be_called_once, identity_rotation, mirror_layers: false };
        Set { own: vec![Part::SpawnObject(own)], timers: timers(dice, &[CallAction::SpawnObject]), ..Set::default() }
    });
}

#[test]
fn spawn_object_after_delay() {
    play("SpawnObjectAfterDelay", |dice| {
        let seconds = share(dice, 9.0);
        let (removes_self, waits_for_start) = (dice.chance(), dice.chance());
        let turned = dice.one_in(3).then(|| [(); 3].map(|()| dice.roll(3))).filter(|halves| *halves != [0; 3]);
        let turned = turned.map(|halves| halves.map(|half| half as f32 * 180.0));
        let turned = turned.or_else(|| dice.one_in(3).then_some([0.0; 3]));
        let own = DelayedSpawn { seconds, removes_self, waits_for_start, turned, makes: Some(0) };
        let calls = [CallAction::StartCounting, CallAction::Spawn];
        Set { own: vec![Part::DelayedSpawn(own)], timers: timers(dice, &calls), ..Set::default() }
    });
}

#[test]
fn object_spawner() {
    play("ObjectSpawner", |dice| {
        let spawnable = dice.roll(3) as u16;
        let (start_delay, rate, random) = (share(dice, 9.0), share(dice, 20.0), share(dice, 9.0));
        let (limit, sync_position) = (dice.of(&[9999, 2]), dice.chance());
        Part::ObjectSpawner { spawnable, start_delay, rate, random, limit, sync_position }.into()
    });
}

#[test]
fn spawn_object_in_random_range() {
    play("SpawnObjectInRandomRange", |dice| {
        let spawnable = dice.roll(3) as u16;
        let (center, spread) = (at(dice).to_array(), at(dice).to_array());
        let (cooldown, random_cooldown) = (share(dice, 20.0), share(dice, 9.0));
        let [turns, at_node, removed_off_screen, always, sync_position] = [(); 5].map(|()| dice.chance());
        Part::AreaSpawner(AreaSpawner {
            spawnable,
            center,
            spread,
            cooldown,
            random_cooldown,
            at_node,
            turns,
            removed_off_screen,
            always,
            sync_position,
        })
        .into()
    });
}

#[test]
fn snake_spawner() {
    play("SnakeSpawner", |dice| {
        let spawns = dice.some(0, 3, |dice, _| {
            let spawnable = dice.roll(3) as u16;
            let rotation = [dice.roll(360) as f32, dice.of(&[0.0, 180.0]), 0.0];
            Spawn { spawnable, rotation, position: at(dice).to_array() }
        });
        Part::SnakeSpawner { spawns }.into()
    });
}

#[test]
fn add_force() {
    play("AddForce", |dice| {
        let velocity = (1 + dice.roll(90)) as f32 / 7.0;
        let push = Part::LaunchForce { velocity, whole_tree: false, own_forward: false };
        Set { own: vec![a_body(), push], ..Set::default() }
    });
}

#[test]
fn add_force_to_all_rigidbody_children() {
    play("AddForceToAllRigidbodyChildren", |dice| {
        let velocity = (1 + dice.roll(90)) as f32 / 7.0;
        let push = Part::LaunchForce { velocity, whole_tree: true, own_forward: dice.chance() };
        let below = [(); 2].map(|()| Node {
            rotation: turned_by(dice.roll(360) as f32),
            ..node("below", Some(OWN as u32), Vec3::ZERO, vec![a_body()])
        });
        Set { own: vec![a_body(), push], below: below.into(), ..Set::default() }
    });
}

fn keeps_in_step(
    draw: impl Fn(&mut Dice) -> Vec<u8> + 'static,
    mut then: impl FnMut(&Level, &mut Answers) + 'static,
) -> EachFrame {
    EachFrame {
        before: Box::new(move |level, stage, dice| {
            if dice.one_in(8) {
                level.follow_the_host(stage, OWN, &draw(dice));
            }
        }),
        after: Box::new(move |level, _, _, told| {
            told.say(hex(&level.state_of(OWN).expect("a state").to_bytes()));
            then(level, told);
        }),
    }
}

fn state_curve(dice: &mut Dice) -> StateCurve {
    StateCurve { curve: curve(dice), duration: share(dice, 20.0), multiplier: 1.0 }
}

fn box_collider() -> Part {
    let surface = Surface::default();
    let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
    Part::Collider(Collider { file_order: 0, shape, trigger: false, enabled: true, surface, hazard: None })
}

#[test]
fn ghost_platform() {
    play("GhostPlatform", |dice| {
        let (on_seconds, off_seconds) = (share(dice, 9.0) - 2.0, share(dice, 9.0) - 2.0);
        let later = share(dice, 20.0);
        let start_after = dice.of(&[0.0, later]);
        let start_on = dice.chance();
        let ghost = Part::GhostPlatform { on_seconds, off_seconds, start_after, start_on, send_rate: 5.0 };
        let animation = StateAnimation {
            animates: AnimationType::Scale,
            starts_in_first: true,
            rect_scale: false,
            scale_with_time_scale: true,
            dont_play_for: 0.0,
            axes: [true; 3],
            first: state_curve(dice),
            second: state_curve(dice),
        };
        let tell_the_looks = |level: &Level, told: &mut Answers| {
            let is_solid =
                level.tree.nodes[OWN].parts.iter().any(|part| matches!(part, Part::Collider(own) if own.enabled));
            let is_on = level.looks.get(&OWN).is_some_and(|look| look.materials == Materials::On);
            let [box_, face] = if is_on { ["on", "face"] } else { ["off", "off"] };
            told.say(format_args!("{} {} {box_} {face} mist", yes(is_solid), yes(is_on)));
        };
        Set {
            own: vec![box_collider(), ghost, Part::StateAnimation(animation)],
            each_frame: keeps_in_step(|dice| vec![dice.roll(2) as u8], tell_the_looks),
            adds_up_exactly: true,
            ..Set::default()
        }
    });
}

#[test]
fn pillar_handler() {
    play("PillarHandler", |dice| {
        let value = share(dice, 3.0);
        let lowest = -share(dice, 4.0);
        let value_cap = dice.of(&[0.0, lowest]);
        let (is_stood_on, multiplier) = (dice.chance(), share(dice, 3.0));
        let draw = |dice: &mut Dice| (share(dice, 3.0) - 1.0).to_le_bytes().to_vec();
        Set {
            own: vec![Part::Pillar { value, value_cap, is_stood_on, multiplier, send_rate: 5.0 }],
            each_frame: keeps_in_step(draw, |_, _| {}),
            ..Set::default()
        }
    });
}

#[test]
fn move_along_path_using_force() {
    play("MoveAlongPathUsingForce", |dice| {
        let (can_play, auto) = (dice.chance(), !dice.one_in(3));
        let force = dice.roll(90) as f32 / 0.7;
        let (change_delay, speed_up_seconds) = (share(dice, 9.0), (1 + dice.roll(9)) as f32 / 7.0);
        let later = share(dice, 9.0);
        let start_delay = dice.of(&[0.0, later]);
        let positions = dice.some(2, 4, |dice, _| (at(dice) * dice.of(&[0.1, 1.0])).to_array());
        let force_multipliers = if dice.chance() { dice.some(4, 4, |dice, _| share(dice, 4.0)) } else { vec![] };
        let count = positions.len() as u32;
        let (targets, send_rate) = (vec![], 5.0);
        let mover = PathMover {
            can_play,
            auto,
            force,
            change_delay,
            speed_up_seconds,
            targets,
            positions,
            force_multipliers,
            start_delay,
            send_rate,
        };
        let EachFrame { before: hear_the_host, after } = keeps_in_step(
            move |dice| vec![dice.roll(count) as u8],
            |level, told| told.say(level.current_position_index(OWN).expect("a target")),
        );
        let before = Box::new(move |level: &mut Level, stage: &mut Stage, dice: &mut Dice| {
            hear_the_host(level, stage, dice);
            if dice.one_in(8) {
                level.set_new_position_index(OWN, dice.roll(count) as u8);
            }
        });
        Set { own: vec![a_body(), Part::PathMover(mover)], each_frame: EachFrame { before, after }, ..Set::default() }
    });
}

#[test]
fn enable_objects_per_player() {
    const FIRST: usize = CLOCK + 1;
    play("EnableObjectsPerPlayer", |dice| {
        let below = dice.some(1, 5, |_, _| node("choice", Some(0), Vec3::ZERO, vec![]));
        let count = below.len();
        let nodes = (FIRST..FIRST + count).map(|node| node as u32).collect();
        let before = move |level: &mut Level, stage: &mut Stage, dice: &mut Dice| {
            if dice.one_in(20) {
                let length = dice.of(&[3, 4]);
                let chosen = dice.some(3, 3, |dice, _| dice.roll(count as u32) as u8);
                level.hear_a_map_info(stage, &[vec![length], chosen].concat());
            }
        };
        let after = move |level: &Level, _: &Stage, _: f32, told: &mut Answers| {
            told.say(list((FIRST..FIRST + count).map(|node| yes(level.tree.nodes[node].active))));
        };
        Set {
            own: vec![Part::RandomObjects { nodes }],
            below,
            each_frame: EachFrame { before: Box::new(before), after: Box::new(after) },
            ..Set::default()
        }
    });
}

#[test]
fn lava_flow() {
    const START: u32 = 4;
    const END: u32 = 5;
    const SOURCE: u32 = 6;
    const BURNING: u32 = 7;
    play("LavaFlow", |dice| {
        let mut volume = share(dice, 8.0);
        let (target, always_on) = (-share(dice, 5.0), dice.chance());
        let source = at(dice);
        let after = move |level: &Level, _: &Stage, seconds: f32, told: &mut Answers| {
            for cube in [START, END, BURNING].map(|node| node as usize) {
                let own = &level.tree.nodes[cube];
                let place = level.place_of(cube).position.to_array();
                told.say(format_args!("{} {} {}", words(&place), words(&own.scale), yes(own.active)));
            }
            let look = level.looks.get(&OWN).copied().unwrap_or_default();
            if let Some(wanted) = look.fades_to_volume {
                volume = fade_the_sound_of_lava(volume, wanted, seconds);
            }
            told.say(words(&[look.texture_offset.unwrap_or_default(), volume]).replace(',', " "));
        };
        let own = LavaFlow { target, always_on, burning: BURNING, start: START, end: END, source: SOURCE };
        let below = [Vec3::ZERO, Vec3::ZERO, source, Vec3::ZERO].map(|at| node("part", Some(0), at, vec![]));
        Set {
            own: vec![Part::LavaFlow(own)],
            below: below.into(),
            each_frame: EachFrame { after: Box::new(after), ..EachFrame::default() },
            ..Set::default()
        }
    });
}

#[test]
fn destroy_object() {
    play("DestroyObject", |dice| Set { timers: timers(dice, &[CallAction::Destroy]), ..Set::default() });
}

#[test]
fn set_rigidbody_settings() {
    play("SetRigidbodySettings", |dice| {
        let radians_per_second = share(dice, 0.03);
        let is_solid = !dice.one_in(4);
        let after = move |level: &Level, stage: &Stage, _: f32, told: &mut Answers| {
            let body = level.added.bodies[OWN].map(|body| stage.scene.bodies[body].top_spin);
            told.say(words(&[body.unwrap_or_default()]));
        };
        let own = vec![Part::MaxAngularVelocity { radians_per_second }];
        Set {
            own: if is_solid { own.into_iter().chain([a_body()]).collect() } else { own },
            each_frame: EachFrame { after: Box::new(after), ..EachFrame::default() },
            ..Set::default()
        }
    });
}

#[test]
fn random_material() {
    play("RandomMaterial", |dice| {
        let after = |level: &Level, _: &Stage, _: f32, told: &mut Answers| {
            let material = level.looks.get(&OWN).and_then(|look| look.material).expect("it has chosen one");
            told.say(format_args!("material{material}"));
        };
        Set {
            own: vec![Part::RandomMaterial { possible_materials: 1 + dice.roll(5) as i32 }],
            each_frame: EachFrame { after: Box::new(after), ..EachFrame::default() },
            ..Set::default()
        }
    });
}
