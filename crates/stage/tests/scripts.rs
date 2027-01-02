use std::sync::{Arc, Mutex};

use sf_maps::{
    AcceptedCollisions, AnimationType, Body, Call, CallAction, CodeAnimation, Collider, Combine, Curve, Destructible,
    Direction, Key, LavaFlow, Node, Part, PathMover, PhysicsSettings, ShakeOnImpact, Shape, StateAnimation, StateCurve,
    Surface, Tree,
};
use sf_physics::math::vec3;
use sf_physics::{Push, Shown};
use sf_stage::{Frame, Happening, Level, Luck, MapSound, Materials, Stage};

const FRAME_SECONDS: f32 = 1.0 / 60.0;

fn node(name: &str, at: [f32; 3], parts: Vec<Part>) -> Node {
    let (rotation, scale) = ([0.0, 0.0, 0.0, 1.0], [1.0; 3]);
    Node {
        name: name.into(),
        parent: None,
        active: true,
        layer: 0,
        position: at,
        rotation,
        scale,
        parts,
        file_orders: vec![],
    }
}

fn body(gravity: bool) -> Part {
    let (drag, angular_drag, constraints) = (0.0, 0.0, 0);
    Part::Body(Body {
        file_order: 0,
        mass: 10.0,
        drag,
        angular_drag,
        gravity,
        kinematic: false,
        is_smoothed: false,
        collides_continuously: false,
        constraints,
    })
}

fn block(size: [f32; 3], enabled: bool) -> Part {
    let (friction_combine, bounce_combine) = (Combine::Average, Combine::Average);
    let surface =
        Surface { dynamic_friction: 0.6, static_friction: 0.6, bounciness: 0.0, friction_combine, bounce_combine };
    let shape = Shape::Box { center: [0.0; 3], size };
    Part::Collider(Collider { file_order: 0, shape, trigger: false, enabled, surface, hazard: None })
}

fn empty_stage() -> Stage {
    Stage::new(&PhysicsSettings { gravity: -20.0, step_seconds: 0.01666, layer_masks: vec![u32::MAX; 32] })
}

fn level(nodes: Vec<Node>) -> (Stage, Level) {
    level_on(empty_stage(), nodes)
}

fn level_on(mut stage: Stage, nodes: Vec<Node>) -> (Stage, Level) {
    let level = Level::new(&mut stage, &Tree { name: "Level".into(), nodes }, Luck::of(|_, [least, _]| least));
    (stage, level)
}

fn play(stage: &mut Stage, level: &mut Level, frames: usize) {
    for _ in 0..frames {
        level.step(stage);
        level.update(stage, Frame::of(FRAME_SECONDS));
    }
}

#[test]
fn a_gun_hovers_over_the_ground_and_turns_solid_after_its_hollow_time() {
    let gun = Part::WeaponPickup {
        id: 1,
        up_force: 7.0,
        fly_up_after: 0.0,
        cant_be_pickled_up_for: 1.0,
        unending: false,
        send_the_movement_ability: None,
    };
    let ground = node("Ground", [0.0, -0.5, 0.0], vec![block([20.0, 1.0, 20.0], true)]);
    let gun = node("Gun", [0.0, 0.6, 0.0], vec![body(true), block([0.2, 0.2, 0.2], false), gun]);
    let (mut stage, mut level) = level(vec![ground, gun]);
    play(&mut stage, &mut level, 18);
    assert_eq!(stage.scene.shapes.len(), 1);
    play(&mut stage, &mut level, 2);
    assert_eq!(stage.scene.shapes.len(), 2);
    let gun = level.added.bodies[1].expect("a gun");
    for _ in 0..200 {
        play(&mut stage, &mut level, 1);
        let height = stage.scene.bodies[gun].pose().position.y;
        assert!((0.12..0.95).contains(&height), "{height}");
    }
}

#[test]
fn a_ghost_gun_is_there_when_its_map_says_so() {
    let gun = Part::WeaponPickup {
        id: 1,
        up_force: 0.0,
        fly_up_after: f32::MAX,
        cant_be_pickled_up_for: 2.0,
        unending: false,
        send_the_movement_ability: None,
    };
    let gun = node("Gun", [0.0, 2.0, 0.0], vec![body(true), block([0.2; 3], true), gun, Part::GhostGun]);
    let (mut stage, mut level) = level(vec![gun]);
    let mut after = |steps| {
        play(&mut stage, &mut level, steps);
        level.looks.get(&0).map(|look| look.materials)
    };
    assert_eq!([after(1), after(90), after(60)], [Materials::Off, Materials::Off, Materials::On].map(Some));
}

#[test]
fn a_gun_that_lands_pushes_the_camera_down() {
    let (id, up_force, fly_up_after, cant_be_pickled_up_for) = (1, 0.0, 0.0, 1.0);
    let (unending, send_the_movement_ability) = (false, None);
    let gun =
        Part::WeaponPickup { id, up_force, fly_up_after, cant_be_pickled_up_for, unending, send_the_movement_ability };
    let ground = node("Ground", [0.0, -0.5, 0.0], vec![block([20.0, 1.0, 20.0], true)]);
    let gun = node("Gun", [0.0, 2.0, 0.0], vec![body(true), block([0.2; 3], true), gun]);
    let (mut stage, mut level) = level(vec![ground, gun]);
    play(&mut stage, &mut level, 60);
    let shakes = level.happened.iter().filter_map(|happened| match happened {
        Happening::Shake(toward) => Some(toward.y),
        _ => None,
    });
    let shakes: Vec<f32> = shakes.collect();
    assert!(shakes.first().is_some_and(|toward| *toward < -0.02), "{shakes:?}");
}

#[test]
fn a_hard_landing_on_a_crate_pushes_the_camera_up_and_that_of_a_person_a_tenth_as_much() {
    let own = ShakeOnImpact {
        ignore_rigidbodies: false,
        amount: 0.1,
        threshold: 7.0,
        scale_with_impact: false,
        impact_clips: 4,
    };
    let shakes = |frames_before: usize, speed: f32, is_a_person: bool| {
        let block = || block([1.0; 3], true);
        let crate_ = node("Crate", [0.0; 3], vec![body(false), block(), Part::ShakeOnImpact(own)]);
        let (mut stage, mut level) = level(vec![crate_, node("Foot", [0.0, 1.5, 0.0], vec![body(false), block()])]);
        let foot = level.added.bodies[1].expect("a foot");
        level.people = Arc::new(is_a_person.then_some((foot, 0)).into_iter().collect());
        play(&mut stage, &mut level, frames_before);
        stage.scene.bodies[foot].shove(vec3(0.0, -speed, 0.0), Push::Velocity);
        play(&mut stage, &mut level, 10);
        let shakes = level.happened.iter().filter_map(|happening| match happening {
            Happening::Shake(shake) => Some(shake.to_array()),
            _ => None,
        });
        shakes.collect::<Vec<_>>()
    };
    assert_eq!(shakes(40, 8.0, false), [[0.0, 0.1, 0.0]]);
    assert_eq!(shakes(40, 8.0, true), [[0.0, 0.1 * 0.1, 0.0]]);
    assert!(shakes(40, 6.0, false).is_empty() && shakes(10, 8.0, false).is_empty());
}

#[test]
fn a_platform_waits_and_then_goes_from_stop_to_stop() {
    let mover = PathMover {
        can_play: true,
        auto: true,
        force: 300.0,
        change_delay: 0.2,
        speed_up_seconds: 0.5,
        targets: vec![],
        positions: vec![[0.0, 0.0, 4.0], [0.0, 0.0, -4.0]],
        force_multipliers: vec![],
        start_delay: 0.5,
        send_rate: 0.0,
    };
    let Part::Body(slow) = body(false) else { unreachable!() };
    let parts = vec![Part::Body(Body { drag: 4.0, ..slow }), block([2.0, 1.0, 2.0], true), Part::PathMover(mover)];
    let (mut stage, mut level) = level(vec![node("Platform", [0.0, 5.0, 0.0], parts)]);
    let platform = level.added.bodies[0].expect("a platform");
    play(&mut stage, &mut level, 29);
    assert_eq!(stage.scene.bodies[platform].pose().position.z, 0.0);
    let mut reached = [f32::MAX, f32::MIN];
    for _ in 0..900 {
        play(&mut stage, &mut level, 1);
        let at = stage.scene.bodies[platform].pose().position.z;
        reached = [reached[0].min(at), reached[1].max(at)];
    }
    assert!(reached[0] < -3.0 && reached[1] > 3.0, "{reached:?}");
}

#[test]
fn a_steady_push_speeds_a_body_up_along_its_own_side() {
    let push = Part::SteadyForce { direction: Direction::Forward, amount: 3.0 };
    let mut thing = node("Thing", [0.0; 3], vec![body(false), block([1.0; 3], true), push]);
    thing.rotation = [0.0, std::f32::consts::FRAC_1_SQRT_2, 0.0, std::f32::consts::FRAC_1_SQRT_2];
    let (mut stage, mut level) = level(vec![thing]);
    play(&mut stage, &mut level, 10);
    let velocity = stage.scene.bodies[level.added.bodies[0].expect("a thing")].velocity;
    assert!((velocity.x - 10.0 * 3.0 * 0.01666).abs() < 1e-5 && velocity.z.abs() < 1e-5, "{velocity:?}");
}

fn line(from: f32, to: f32) -> Curve {
    let key = |time, value| Key { time, value, slope_in: to - from, slope_out: to - from };
    Curve { keys: vec![key(0.0, from), key(1.0, to)] }
}

fn rise(play_on_awake: bool, first_delay: f32, on_end: Vec<Call>) -> CodeAnimation {
    CodeAnimation {
        animates: AnimationType::Position,
        looping: false,
        play_on_awake,
        disables_object: false,
        in_real_time: false,
        axes: [false, true, false],
        curve: line(0.0, 1.0),
        duration: 0.5,
        random_duration: 0.0,
        multiplier: 3.0,
        first_delay,
        loops: 0,
        on_end,
        synced: false,
    }
}

fn still(position: [f32; 3], parts: Vec<Part>) -> Node {
    let mut found = node("Part", position, parts);
    if let Some(Part::Body(body)) = found.parts.first_mut() {
        body.kinematic = true;
    }
    found
}

#[test]
fn a_bridge_that_is_stepped_on_lets_its_dust_fall() {
    let calls = [CallAction::PlayParticles, CallAction::StopParticles].map(|action| Call { node: 1, action }).into();
    let event = Part::TimeEvent {
        seconds: 0.05,
        calls,
        repeat: false,
        disable_after: f32::INFINITY,
        once: false,
        enabled: true,
    };
    let dust = Node { parent: Some(0), ..still([0.0; 3], vec![]) };
    let (mut stage, mut level) = level(vec![still([0.0; 3], vec![event]), dust]);
    play(&mut stage, &mut level, 10);
    let told: Vec<_> = level.happened.iter().filter(|what| !matches!(what, Happening::Shake(_))).collect();
    let [Happening::PlayedParticles { node: 1 }, Happening::StoppedParticles { node: 1 }] = told[..] else {
        panic!("{told:?}");
    };
}

/// The recorded cubes of a desert map wait two seconds and move for the first time in the 122nd frame.
#[test]
fn a_delayed_animation_counts_down_first_and_then_moves_twice_in_one_frame() {
    let (mut stage, mut level) = level(vec![still([0.0; 3], vec![Part::CodeAnimation(rise(true, 2.0, vec![]))])]);
    let mut height_after = |frames: usize| {
        (0..frames).for_each(|_| level.update(&mut stage, Frame::of(FRAME_SECONDS)));
        (level.tree.nodes[0].position[1] * 10.0).round()
    };
    assert_eq!([height_after(121), height_after(1), height_after(1)], [0.0, 2.0, 3.0]);
}

#[test]
fn a_hit_within_the_frame_starts_an_animation_that_moves_twice_in_it() {
    let calls = vec![Call { node: 0, action: CallAction::PlayAnimation }];
    let (index, threshold, middle) = (0, 8.0, [0.0; 3]);
    let piece = Destructible { index, threshold, event: true, middle, calls, ..Destructible::default() };
    let parts = vec![Part::Destructible(piece), Part::CodeAnimation(rise(false, 0.0, vec![]))];
    let (mut stage, mut level) = level(vec![still([0.0; 3], parts)]);
    level.start_the_frame(&mut stage, Frame::of(FRAME_SECONDS));
    level.strike(&mut stage, 0, vec3(0.0, -20.0, 0.0), 1.0);
    level.end_the_frame(&mut stage);
    assert!((level.tree.nodes[0].position[1] - 0.2).abs() < 1e-6, "{:?}", level.tree.nodes[0].position);
}

#[test]
fn a_body_that_changes_its_size_is_put_where_its_object_is() {
    let grows = CodeAnimation { animates: AnimationType::Scale, axes: [true; 3], ..rise(true, 0.0, vec![]) };
    let mut pumpkin = node("Pumpkin", [0.0, 10.0, 0.0], vec![body(true), Part::CodeAnimation(grows)]);
    pumpkin.parent = Some(0);
    let (mut stage, mut level) = level(vec![still([0.0, -2.67, 0.0], vec![]), pumpkin]);
    for _ in 0..20 {
        play(&mut stage, &mut level, 1);
        let body = level.added.bodies[1].expect("a body");
        let object = level.tree.nodes[1].position[1] + -2.67;
        assert_eq!(stage.scene.bodies[body].pose().position.y.to_bits(), object.to_bits());
    }
}

#[test]
fn a_platform_that_is_touched_shakes_and_then_falls_without_colliders() {
    let call = |action| Call { node: 0, action };
    let event = Part::CollisionEvent {
        calls: vec![call(CallAction::RockGo)],
        ignore_seconds: 0.0,
        accepts: AcceptedCollisions::Player,
    };
    let animation = Part::CodeAnimation(rise(false, 0.0, vec![call(CallAction::RockFall)]));
    let platform = still([0.0, 0.0, 0.0], vec![body(true), block([2.0, 1.0, 2.0], true), event, animation]);
    let foot = node("Foot", [0.0, 1.05, 0.0], vec![body(true), block([0.5, 1.0, 0.5], true)]);
    let (mut stage, mut level) = level(vec![platform, foot]);
    play(&mut stage, &mut level, 40);
    assert_eq!(level.tree.nodes[0].position[1], 0.0, "only a player sets it off");
    let foot = level.added.bodies[1].expect("a foot");
    level.people = Arc::new([(foot, 0)].into_iter().collect());
    stage.scene.bodies[foot].shove(vec3(0.0, 4.0, 0.0), Push::Velocity);
    play(&mut stage, &mut level, 120);
    assert_eq!(level.added.colliders_of(0), 0);
    assert!(level.tree.nodes[0].position[1] < -1.0);
}

#[test]
fn platforms_fall_in_the_order_in_which_they_began_to_shake() {
    let platform = |node: u32| {
        let calls = vec![Call { node, action: CallAction::PlayAnimation }];
        let (index, threshold, middle) = (0, 8.0, [0.0; 3]);
        let piece = Destructible { index, threshold, event: true, middle, calls, ..Destructible::default() };
        let animation = rise(false, 0.0, vec![Call { node, action: CallAction::RockFall }]);
        still(
            [0.0, 0.0, 9.0 * node as f32],
            vec![body(true), Part::Destructible(piece), Part::CodeAnimation(animation)],
        )
    };
    let drawn = Arc::new(Mutex::new(vec![]));
    let luck = {
        let drawn = drawn.clone();
        Luck::of(move |node, [least, _]| {
            drawn.lock().expect("the draws").push(node);
            least
        })
    };
    let mut stage = Stage::new(&PhysicsSettings { step_seconds: 0.01666, ..PhysicsSettings::default() });
    let tree = Tree { name: "Level".into(), nodes: [0, 1].map(platform).into() };
    let mut level = Level::new(&mut stage, &tree, luck);
    drawn.lock().expect("the draws").clear();
    level.start_the_frame(&mut stage, Frame::of(FRAME_SECONDS));
    for node in [1, 0] {
        level.strike(&mut stage, node, vec3(0.0, -20.0, 0.0), 1.0);
    }
    level.end_the_frame(&mut stage);
    play(&mut stage, &mut level, 60);
    assert_eq!(*drawn.lock().expect("the draws"), [1, 1, 0, 0]);
}

#[test]
fn a_held_body_that_a_script_moves_is_shown_between_two_steps() {
    let (mut stage, mut level) =
        level(vec![still([0.0; 3], vec![body(true), Part::CodeAnimation(rise(true, 0.0, vec![]))])]);
    stage.scene.smooth_every_object();
    play(&mut stage, &mut level, 5);
    let own = level.added.bodies[0].expect("a body");
    assert!(stage.scene.place_shown(own, Shown::BetweenSteps { share: 0.5 }).is_some());
}

fn ghost(start_on: bool, seconds: f32) -> (Stage, Level) {
    let state = || StateCurve { curve: line(0.5, 1.0), duration: 2.5, multiplier: 1.0 };
    let blink = StateAnimation {
        animates: AnimationType::Scale,
        starts_in_first: true,
        rect_scale: true,
        scale_with_time_scale: false,
        dont_play_for: 0.0,
        axes: [false, true, false],
        first: state(),
        second: state(),
    };
    let (on_seconds, off_seconds, start_after, send_rate) = (seconds, seconds, 0.0, 5.0);
    let ghost = Part::GhostPlatform { on_seconds, off_seconds, start_after, start_on, send_rate };
    level(vec![node("Ghost", [0.0; 3], vec![ghost, Part::StateAnimation(blink), block([2.0, 1.0, 2.0], true)])])
}

fn changes_of_a_ghost((mut stage, mut level): (Stage, Level)) -> Vec<(usize, usize, f32)> {
    let now = |level: &Level| (level.added.colliders_of(0), level.tree.nodes[0].position[0]);
    let mut changes = vec![(0, now(&level).0, now(&level).1)];
    for frame in 1..500 {
        level.update(&mut stage, Frame::of(FRAME_SECONDS));
        let (colliders, aside) = now(&level);
        if changes.last().is_none_or(|last| (last.1, last.2) != (colliders, aside)) {
            changes.push((frame, colliders, aside));
        }
    }
    changes
}

#[test]
fn a_ghost_platform_steps_aside_and_comes_back_in_the_frames_of_the_game() {
    assert_eq!(changes_of_a_ghost(ghost(true, 4.0)), [(0, 1, 0.0), (421, 1, 2.0), (427, 0, 2.0)]);
    assert_eq!(changes_of_a_ghost(ghost(false, 2.0))[..2], [(0, 0, 2.0), (241, 1, 0.0)]);
}

#[test]
fn a_ghost_platform_without_an_animation_stays_where_it_is() {
    let (on_seconds, off_seconds, start_after, send_rate) = (1.0, 1.0, 0.0, 5.0);
    let ghost = Part::GhostPlatform { on_seconds, off_seconds, start_after, start_on: false, send_rate };
    let platform = level(vec![node("Ghost", [0.0; 3], vec![ghost, block([2.0, 1.0, 2.0], true)])]);
    assert_eq!(changes_of_a_ghost(platform), [(0, 1, 0.0)]);
}

#[test]
fn a_ghost_platform_is_see_through_while_it_stands_aside() {
    for start_on in [true, false] {
        let (mut stage, mut level) = ghost(start_on, 2.0);
        let mut seen = vec![];
        while seen.len() < 3 {
            let look = (level.tree.nodes[0].position[0] > 0.0, level.looks[&0].materials);
            if seen.last() != Some(&look) {
                seen.push(look);
            }
            level.update(&mut stage, Frame::of(FRAME_SECONDS));
        }
        let [on, off] = [(false, Materials::On), (true, Materials::Off)];
        assert_eq!(seen, if start_on { [on, off, on] } else { [off, on, off] });
    }
}

#[test]
fn a_ghost_platform_is_heard_when_it_starts_to_fade() {
    let heard_in = |start_on: bool| {
        let (mut stage, mut level) = ghost(start_on, 2.0);
        (1..400).find(|_| {
            level.update(&mut stage, Frame::of(FRAME_SECONDS));
            level.happened.iter().any(|what| matches!(what, Happening::Heard(MapSound::GhostPlatform)))
        })
    };
    assert_eq!([true, false].map(heard_in), [Some(181), Some(121)]);
}

#[test]
fn the_picture_of_the_lava_moves_down_with_its_end() {
    let flow = LavaFlow { target: 0.0, always_on: true, burning: 1, start: 2, end: 3, source: 4 };
    let bare = |name: &str| node(name, [0.0; 3], vec![]);
    let (mut stage, mut level) = level(vec![
        node("Lava", [0.0; 3], vec![Part::LavaFlow(flow)]),
        bare("Burns"),
        bare("Start"),
        bare("End"),
        node("Source", [0.0, 20.0, 0.0], vec![]),
    ]);
    let mut before = 0.0;
    for _ in 0..60 {
        play(&mut stage, &mut level, 5);
        let offset = level.looks[&0].texture_offset.expect("an offset");
        let end = level.place_of(3).position.y;
        assert!(offset <= before && offset >= -0.5, "{offset} after {before}");
        assert!((end - (20.0 + offset * 30.0).min(18.0)).abs() < 1e-3, "{end} at {offset}");
        before = offset;
    }
    assert!(before < -0.1, "{before}");
}

#[test]
fn a_ghost_platform_that_appears_starts_to_grow_in_the_next_frame() {
    let (mut stage, mut level) = ghost(false, 2.0);
    for is_on in [false, true] {
        level.switch(&mut stage, 0, is_on);
    }
    let size = |level: &Level| level.tree.nodes[0].scale.map(f32::to_bits);
    let hidden = size(&level);
    let grows = (1..200).find(|_| {
        level.update(&mut stage, Frame::of(FRAME_SECONDS));
        size(&level) != hidden
    });
    assert_eq!(grows, Some(122));
}

#[test]
fn a_countdown_waits_three_frames_and_then_for_the_real_clock() {
    let shown_when = |realtime_seconds: Option<f32>| {
        let calls = vec![Call { node: 0, action: CallAction::CountDown }];
        let (repeat, disable_after, once, enabled) = (false, f32::INFINITY, false, true);
        let starts = Part::TimeEvent { seconds: 0.0, calls, repeat, disable_after, once, enabled };
        let counts = Part::CountsDown { shows: [1, 2, 3, 4], seconds_each: 0.5 };
        let digit = || Node { active: false, ..node("Digit", [0.0; 3], vec![]) };
        let (mut stage, mut level) =
            level(vec![node("Count", [0.0; 3], vec![starts, counts]), digit(), digit(), digit(), digit()]);
        stage.realtime_seconds = realtime_seconds;
        let mut shown = [0; 4];
        for frame in 1..70 {
            level.update(&mut stage, Frame { unscaled_seconds: 2.0 * FRAME_SECONDS, ..Frame::of(FRAME_SECONDS) });
            for (first, digit) in shown.iter_mut().zip(&level.tree.nodes[1..]) {
                *first = if digit.active && *first == 0 { frame } else { *first };
            }
        }
        shown
    };
    assert_eq!(shown_when(None), [4, 20, 36, 52]);
    assert_eq!(shown_when(Some(2.0 * FRAME_SECONDS)), [4, 19, 34, 49]);
}

#[test]
fn a_blinking_object_takes_its_colliders_and_its_scripts_with_it() {
    let blinks = Part::Blinks { node: 1, on_seconds: 0.2, off_seconds: 0.1 };
    let mut lamp = still([0.0; 3], vec![block([1.0, 1.0, 1.0], true), Part::CodeAnimation(rise(true, 0.0, vec![]))]);
    lamp.parent = Some(0);
    let (mut stage, mut level) = level(vec![node("Switch", [0.0; 3], vec![blinks]), lamp]);
    let mut changes = vec![];
    for _ in 0..40 {
        level.update(&mut stage, Frame::of(FRAME_SECONDS));
        let now = (level.added.colliders_of(1), level.tree.nodes[1].position[1] > 0.0);
        if changes.last() != Some(&now) {
            changes.push(now);
        }
    }
    assert_eq!(changes, [(1, true), (0, false), (1, true), (0, false)]);
}

#[test]
fn a_laser_reaches_to_the_first_thing_it_sees() {
    let sees = vec![Part::SetScaleByRayCast, Part::SetPositionByRayCast { target: 1 }, Part::RayCast { mask: 1 }];
    let laser = node("Laser", [0.0; 3], sees);
    let spark = node("Spark", [0.0; 3], vec![]);
    let wall = node("Wall", [0.0, 0.0, 7.5], vec![block([4.0, 4.0, 1.0], true)]);
    let (mut stage, mut level) = level(vec![laser, spark, wall]);
    assert_eq!(level.tree.nodes[0].scale[2], 7.0);
    assert_eq!(level.tree.nodes[1].position, [0.0, 0.0, 7.0]);
    let before = |level: &Level| level.places_before_the_late_update().to_vec();
    level.tree.nodes[0].position[2] = 1.0;
    level.late_update(&mut stage, FRAME_SECONDS);
    assert_eq!(before(&level).iter().find(|(node, _)| *node == 1).map(|(_, own)| own.position.z), Some(7.0));
    level.late_update(&mut stage, FRAME_SECONDS);
    assert!(before(&level).iter().all(|(node, own)| *own == sf_stage::local(&level.tree.nodes[*node])));
}

#[test]
fn an_object_comes_after_its_delay_or_at_the_end_of_the_first_frame() {
    let hidden = |name: &str| Node { active: false, ..node(name, [0.0; 3], vec![]) };
    let after_a_delay = node("Later", [0.0; 3], vec![Part::Enables { node: 1, seconds: FRAME_SECONDS * 2.5 }]);
    let after_a_frame = node("Soon", [0.0; 3], vec![Part::EnablesAfterFrame { node: 3 }]);
    let (mut stage, mut level) = level(vec![after_a_delay, hidden("Slow"), after_a_frame, hidden("Quick")]);
    let is_on = |level: &Level| [1, 3].map(|node| level.is_active(node));
    assert_eq!(is_on(&level), [false, true]);
    play(&mut stage, &mut level, 2);
    assert_eq!(is_on(&level), [false, true]);
    play(&mut stage, &mut level, 1);
    assert_eq!(is_on(&level), [true, true]);
}

#[test]
fn a_body_that_is_blown_away_while_the_level_runs_is_gone_after_its_time() {
    let blown = node("Swoosher", [0.0; 3], vec![body(false)]);
    let (mut stage, mut level) = level(vec![node("Room", [0.0; 3], vec![]), Node { parent: Some(0), ..blown }]);
    play(&mut stage, &mut level, 3);
    level.remove_after(1, 6.5 * FRAME_SECONDS);
    play(&mut stage, &mut level, 6);
    assert_eq!(level.bodies().count(), 1);
    play(&mut stage, &mut level, 1);
    assert_eq!(level.bodies().count(), 0);
}

#[test]
fn scripts_draw_at_the_start_in_the_order_of_the_file() {
    const LONGEST: f32 = 2.0;
    let (start_delay, rate, random, limit, sync_position) = (0.0, 0.0, LONGEST, 1, false);
    let spawner = Part::ObjectSpawner { spawnable: 0, start_delay, rate, random, limit, sync_position };
    let nodes = [30, 10, 20].map(|file_order| Node {
        file_orders: vec![file_order],
        parent: Some(0),
        ..node("Spawner", [0.0, 0.0, file_order as f32], vec![spawner.clone()])
    });
    let settings = PhysicsSettings { gravity: -20.0, step_seconds: 0.01666, layer_masks: vec![u32::MAX; 32] };
    let mut stage = Stage::new(&settings);
    let mut same = stage.random.clone();
    let tree = Tree { name: "Level".into(), nodes: [&[node("Map", [0.0; 3], vec![])], &nodes[..]].concat() };
    let mut level = Level::load(&mut stage, &tree, Luck::default());
    let mut wanted = [10.0, 20.0, 30.0].map(|place| (same.between(0.0, LONGEST), place));
    assert_eq!(stage.random.state(), same.state());
    level.is_fight_on = true;
    let mut came_from = Vec::new();
    for _ in 0..130 {
        level.update(&mut stage, Frame::of(FRAME_SECONDS));
        came_from.extend(level.happened.drain(..).filter_map(|happening| match happening {
            Happening::Spawn { place, .. } => Some(place.position.z),
            _ => None,
        }));
    }
    wanted.sort_by(|(one, _), (other, _)| one.total_cmp(other));
    assert_eq!(came_from, wanted.map(|(_, place)| place));
}

#[test]
fn a_treadmill_pushes_a_person_the_way_of_the_side_on_which_the_first_limb_is() {
    let pushed = |order: [usize; 2]| {
        let belt = still([0.0; 3], vec![body(true), block([4.0, 1.0, 4.0], true), Part::Treadmill]);
        let above = node("Foot", [0.0, 0.99, 0.0], vec![body(true), block([0.5, 1.0, 0.5], true)]);
        let below = node("Head", [0.0, -3.0, 1.5], vec![body(false), block([0.5; 3], true)]);
        let (mut stage, mut level) = level(vec![belt, above, below]);
        let limbs = order.map(|limb| level.added.bodies[limb].expect("a limb"));
        level.people = Arc::new(limbs.map(|limb| (limb, 0)).into_iter().collect());
        play(&mut stage, &mut level, 10);
        stage.scene.bodies[level.added.bodies[2].expect("a head")].velocity.z
    };
    assert!(pushed([1, 2]) > 0.1 && pushed([2, 1]) < -0.1, "{} {}", pushed([1, 2]), pushed([2, 1]));
}

#[test]
fn any_button_hides_the_intro_and_starts_the_music_after_the_first_frames() {
    const FRAMES_AFTER_THE_FIRST: usize = 5;
    let call = |action| Call { node: 0, action };
    let seconds = 1.5;
    let event = Part::TimeEvent {
        seconds,
        calls: vec![Call { node: 1, action: CallAction::SetActive { on: true } }],
        repeat: false,
        disable_after: f32::MAX,
        once: false,
        enabled: true,
    };
    let any_input = Part::AnyInputEvent {
        calls: vec![
            call(CallAction::StopAndHideTimeEvent),
            call(CallAction::PlayOneShot { clip: 7 }),
            call(CallAction::StartMusic),
        ],
    };
    let logo = Node { parent: Some(0), active: false, ..node("Logo", [0.0; 3], vec![]) };
    let nodes = vec![node("Intro", [0.0; 3], vec![event, any_input, Part::DisableIfPlayed]), logo];

    let (mut stage, mut watched) = level(nodes.clone());
    play(&mut stage, &mut watched, (seconds / FRAME_SECONDS) as usize + 2);
    assert!(
        watched.is_active(1) && watched.happened.is_empty(),
        "the logo shows, and the music waits for the last event"
    );

    let (mut stage, mut skipped) = level(nodes.clone());
    stage.any_input = true;
    play(&mut stage, &mut skipped, FRAMES_AFTER_THE_FIRST);
    assert!(skipped.is_active(0), "a button that was still down when the game started is no wish to skip it");
    play(&mut stage, &mut skipped, 1);
    let heard =
        skipped.happened.iter().map(|what| matches!(what, Happening::Called { action: CallAction::StartMusic, .. }));
    assert_eq!((skipped.is_active(0), heard.collect::<Vec<_>>()), (false, vec![true]), "what is hidden makes no sound");

    let mut after_a_match = empty_stage();
    after_a_match.has_played = true;
    let (_, again) = level_on(after_a_match, nodes);
    assert!(!again.is_active(0), "it does not come again after a match");
}

#[test]
fn an_event_stops_a_wave_and_its_rings_and_starts_a_clip_in_the_next_frame() {
    const FRAMES_UNTIL_IT_CALLS: usize = 3;
    let calls = [
        (1, CallAction::EnableTranslate { on: false }),
        (2, CallAction::StopAnimations),
        (3, CallAction::GoOutOfBounds),
        (3, CallAction::GoOutOfBounds),
        (4, CallAction::EnableRandomClip),
        (4, CallAction::PlaySound),
    ];
    let event = Part::TimeEvent {
        seconds: 0.05,
        calls: calls.map(|(node, action)| Call { node, action }).into(),
        repeat: false,
        disable_after: f32::MAX,
        once: false,
        enabled: true,
    };
    let runs = Part::Translate {
        move_vector: [0.0, 0.0, 15.0],
        start_curve: Curve { keys: vec![] },
        seconds_to_start: 0.0,
        seconds_before_starting: 0.0,
    };
    let leaves = Part::OutOfBoundsEvent {
        calls: vec![Call { node: 3, action: CallAction::PlayOneShot { clip: 7 } }],
        min: [-9.0; 2],
        max: [9.0; 2],
    };
    let ring = Part::CodeAnimation(CodeAnimation { duration: 9.0, ..rise(true, 0.0, vec![]) });
    let nodes = vec![
        node("Waves", [0.0; 3], vec![event]),
        node("Wave", [0.0; 3], vec![runs]),
        node("Ring", [0.0; 3], vec![ring]),
        node("Side", [0.0; 3], vec![leaves]),
        node("Sound", [0.0; 3], vec![Part::PlayRandomClip { clips: 3, enabled: false }]),
    ];
    let (mut stage, mut level) = level(nodes);
    play(&mut stage, &mut level, FRAMES_UNTIL_IT_CALLS);
    let places = |level: &Level| [1, 2].map(|node| level.place_of(node).position);
    let at = places(&level);
    assert!(at[0].z > 0.5 && at[1].y > 0.0, "{at:?}");
    let laugh = level.happened.pop();
    assert!(matches!(laugh, Some(Happening::PlayedOneShot { node: 4, .. })), "{laugh:?}");
    let heard = format!("{:?}", std::mem::take(&mut level.happened));
    let called = |node, action| Happening::Called { node, action };
    let wanted = [called(3, CallAction::PlayOneShot { clip: 7 }), called(4, CallAction::PlaySound)];
    assert_eq!(heard, format!("{wanted:?}"));
    play(&mut stage, &mut level, 3);
    assert_eq!(places(&level), at);
    assert!(level.happened.is_empty(), "{:?}", level.happened);
}

#[test]
fn what_another_level_starts_after_the_steps_counts_with_the_time_of_the_frame() {
    let height_after = |seconds: f32| {
        let (mut stage, mut level) = level(vec![still([0.0; 3], vec![Part::CodeAnimation(rise(false, 0.0, vec![]))])]);
        level.before_the_step(&mut stage);
        level.move_the_clock_on(seconds);
        level.play_animation(&mut stage, 0);
        level.tree.nodes[0].position[1]
    };
    let [quarter, half] = [0.25, 0.5].map(height_after);
    assert!(quarter > 0.0 && half > quarter * 1.5, "{quarter} {half}");
}
