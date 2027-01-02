use sf_maps::{
    Body, Call, CallAction, Collider, Combine, Curve, DelayedSpawn, Destructible, Key, Node, Part, PhysicsSettings,
    Shape, SpawnObject, Surface, Tree,
};
use sf_physics::Cast;
use sf_physics::math::vec3;
use sf_stage::{Frame, Happening, Level, Luck, Stage};

fn node(name: &str, parent: Option<u32>, at: [f32; 3], parts: Vec<Part>) -> Node {
    let (rotation, scale) = ([0.0, 0.0, 0.0, 1.0], [1.0; 3]);
    Node {
        name: name.into(),
        parent,
        active: true,
        layer: 0,
        position: at,
        rotation,
        scale,
        parts,
        file_orders: vec![],
    }
}

fn body(kinematic: bool) -> Part {
    let (drag, angular_drag, constraints) = (0.0, 0.0, 0);
    Part::Body(Body {
        file_order: 0,
        mass: 10.0,
        drag,
        angular_drag,
        gravity: true,
        kinematic,
        is_smoothed: false,
        collides_continuously: false,
        constraints,
    })
}

fn block() -> Part {
    let (friction_combine, bounce_combine) = (Combine::Average, Combine::Average);
    let surface =
        Surface { dynamic_friction: 0.6, static_friction: 0.6, bounciness: 0.0, friction_combine, bounce_combine };
    let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
    Part::Collider(Collider { file_order: 0, shape, trigger: false, enabled: true, surface, hazard: None })
}

fn piece() -> Part {
    let (index, threshold, middle) = (0, 8.0, [0.0; 3]);
    Part::Destructible(Destructible {
        index,
        threshold,
        middle,
        ice_destruction_audio: Some(5),
        ..Destructible::default()
    })
}

fn level(nodes: Vec<Node>) -> (Stage, Level) {
    let settings = PhysicsSettings { gravity: -20.0, step_seconds: 0.01666, layer_masks: vec![u32::MAX; 32] };
    let mut stage = Stage::new(&settings);
    let level = Level::new(&mut stage, &Tree { name: "Level".into(), nodes }, Luck::of(|_, [least, _]| least));
    (stage, level)
}

fn play(stage: &mut Stage, level: &mut Level, frames: usize) {
    for _ in 0..frames {
        level.step(stage);
        level.update(stage, Frame::of(1.0 / 60.0));
    }
}

#[test]
fn a_hard_hit_lets_the_pieces_go_that_are_near_enough() {
    let at = |z: f32| node("Piece", Some(0), [0.0, 0.0, z], vec![body(true), block(), piece()]);
    let mut prop = node("Prop", Some(0), [0.0, 1.0, 0.0], vec![Part::Prop]);
    prop.scale = [2.0; 3];
    let group = node("Group", None, [0.0; 3], vec![Part::GathersWhatIsBelow]);
    let audio = node("IceDestructionAudio", None, [0.0; 3], vec![Part::IceDestructionAudio { clips: 3 }]);
    let (mut stage, mut level) = level(vec![group, at(0.0), at(1.5), at(9.0), prop, audio]);
    play(&mut stage, &mut level, 31);
    let held = |stage: &Stage, level: &Level| {
        [1, 2, 3].map(|node: usize| stage.scene.bodies[level.added.bodies[node].expect("a piece")].is_kinematic)
    };
    level.strike(&mut stage, 1, vec3(0.0, -7.0, 0.0), 1.0);
    assert!(level.happened.is_empty());
    assert_eq!(held(&stage, &level), [true; 3]);
    level.strike(&mut stage, 1, vec3(0.0, -16.0, 0.0), 1.0);
    assert_eq!(held(&stage, &level), [false, false, true]);
    let is_heard = |what: &Happening| matches!(what, Happening::PlayedOneShot { clip: 0..3, .. });
    assert_eq!(level.happened.iter().filter(|what| is_heard(what)).count(), 1);
    play(&mut stage, &mut level, 1);
    assert!(level.happened.iter().any(|happening| matches!(happening, Happening::Gone { node: 4 })));
    let speed = |node: usize| stage.scene.bodies[level.added.bodies[node].expect("a piece")].velocity.y;
    let share = 1.0 - 1.5 / 2.0;
    assert!((speed(2) - (-16.0 * share * 300.0 / 10.0 - 20.0 * 0.01666)).abs() < 1e-3, "{}", speed(2));
}

#[test]
fn a_simple_piece_that_breaks_in_a_step_is_solid_until_the_frame_ends() {
    let simple = Part::Destructible(Destructible { simple: true, threshold: 8.0, ..Destructible::default() });
    let (mut stage, mut level) = level(vec![node("Piece", None, [0.0; 3], vec![body(true), block(), simple])]);
    play(&mut stage, &mut level, 1);
    let down = Cast { from: vec3(0.0, 3.0, 0.0), along: vec3(0.0, -1.0, 0.0), reach: 9.0, radius: 0.0 };
    let is_solid = |stage: &mut Stage| stage.scene.nearest(&down, |_| true).is_some();
    level.break_at(&mut stage, 0, vec3(0.0, 100.0, 0.0), 1.0);
    level.step(&mut stage);
    let in_the_step = is_solid(&mut stage);
    level.update(&mut stage, Frame::of(1.0 / 60.0));
    assert_eq!([in_the_step, is_solid(&mut stage)], [true, false]);
}

#[test]
fn breaking_ice_is_heard_once_in_half_a_second() {
    let at = |z: f32| node("Piece", Some(0), [0.0, 0.0, z], vec![body(true), block(), piece()]);
    let mut nodes = vec![node("Group", None, [0.0; 3], vec![Part::GathersWhatIsBelow])];
    nodes.extend([0.0, 9.0, 18.0, 27.0].map(at));
    nodes.push(node("IceDestructionAudio", None, [0.0; 3], vec![Part::IceDestructionAudio { clips: 3 }]));
    let (mut stage, mut level) = level(nodes);
    let mut heard_after = |piece: usize, frames: usize| {
        play(&mut stage, &mut level, frames);
        level.happened.clear();
        level.strike(&mut stage, piece, vec3(0.0, -16.0, 0.0), 1.0);
        level.happened.iter().filter(|what| matches!(what, Happening::PlayedOneShot { .. })).count()
    };
    assert_eq!([heard_after(1, 29), heard_after(2, 2), heard_after(3, 28), heard_after(4, 3)], [0, 1, 0, 1]);
}

#[test]
fn a_timer_lights_a_fuse_that_goes_off_once_and_takes_its_object_along() {
    let calls = vec![Call { node: 1, action: CallAction::StartCounting }];
    let timer = Part::TimeEvent { seconds: 0.2, calls, repeat: true, disable_after: 9.0, once: false, enabled: true };
    let fuse = DelayedSpawn { seconds: 0.1, removes_self: true, waits_for_start: true, turned: None, makes: Some(3) };
    let barrel = node("Barrel", None, [0.0, 2.0, 0.0], vec![body(true), block(), Part::DelayedSpawn(fuse)]);
    let (mut stage, mut level) = level(vec![node("Clock", None, [0.0; 3], vec![timer]), barrel]);
    play(&mut stage, &mut level, 17);
    assert!(level.happened.is_empty());
    play(&mut stage, &mut level, 60);
    let made = |happening: &&Happening| matches!(happening, Happening::Make { effect: 3, by: 1, .. });
    assert_eq!(level.happened.iter().filter(made).count(), 1);
    assert!(level.happened.iter().any(|happening| matches!(happening, Happening::Gone { node: 1 })));
    assert_eq!(level.added.colliders_of(1), 0);
}

#[test]
fn an_object_is_spawned_at_every_call_unless_it_can_only_be_called_once() {
    let calls = vec![Call { node: 1, action: CallAction::SpawnObject }];
    let timer = Part::TimeEvent { seconds: 0.2, calls, repeat: true, disable_after: 9.0, once: false, enabled: true };
    let made = |can_only_be_called_once: bool| {
        let own = SpawnObject { obj: Some(3), can_only_be_called_once, identity_rotation: true, mirror_layers: false };
        let nest = Node { rotation: [1.0, 0.0, 0.0, 0.0], ..node("Nest", None, [0.0, 2.0, 0.0], vec![]) };
        let nest = Node { parts: vec![Part::SpawnObject(own)], ..nest };
        let (mut stage, mut level) = level(vec![node("Clock", None, [0.0; 3], vec![timer.clone()]), nest]);
        play(&mut stage, &mut level, 40);
        let turned = level.happened.iter().map(|happening| match happening {
            Happening::Make { effect: 3, place, by: 1, .. } => place.rotation.w,
            other => panic!("{other:?}"),
        });
        turned.collect::<Vec<_>>()
    };
    assert_eq!((made(false), made(true)), (vec![1.0; 3], vec![1.0]));
}

#[test]
fn a_spawner_waits_for_the_fight_and_stops_at_its_limit() {
    let (spawnable, start_delay, rate, random, limit) = (7, 0.5, 0.5, 0.0, 2);
    let spawner = Part::ObjectSpawner { spawnable, start_delay, rate, random, limit, sync_position: true };
    let (mut stage, mut level) = level(vec![node("Hatch", None, [0.0, 9.0, 0.0], vec![spawner])]);
    play(&mut stage, &mut level, 120);
    assert!(level.happened.is_empty());
    level.is_fight_on = true;
    let mut frames = vec![];
    for frame in 1..=240 {
        play(&mut stage, &mut level, 1);
        frames.extend(level.happened.drain(..).map(|_| frame));
    }
    assert_eq!(frames.len(), 2);
    assert!((58..=62).contains(&frames[0]) && (29..=32).contains(&(frames[1] - frames[0])), "{frames:?}");
}

#[test]
fn a_belt_carries_what_lies_on_it_and_keeps_it_awake() {
    let belt = node("Belt", None, [0.0; 3], vec![block(), Part::Treadmill]);
    let (mut stage, mut level) = level(vec![belt, node("Crate", None, [0.0, 1.0, 0.0], vec![body(false), block()])]);
    play(&mut stage, &mut level, 40);
    let on_it = &stage.scene.bodies[level.added.bodies[1].expect("a crate")];
    assert!(on_it.pose().position.z > 0.3 && !on_it.sleep.asleep, "{:?}", on_it.pose().position);
}

#[test]
fn the_spawner_that_comes_last_in_the_file_throws_first() {
    let hatch = |file_order: i64, spawnable: u16| {
        let (start_delay, rate, random, limit, sync_position) = (0.0, 0.5, 0.0, 1, false);
        let spawner = Part::ObjectSpawner { spawnable, start_delay, rate, random, limit, sync_position };
        Node { file_orders: vec![file_order], ..node("Hatch", Some(0), [0.0; 3], vec![spawner]) }
    };
    let map = node("Map", None, [0.0; 3], vec![]);
    let (mut stage, mut level) = level(vec![map, hatch(20, 1), hatch(30, 2), hatch(10, 3)]);
    for is_on in [false, true] {
        level.switch(&mut stage, 0, is_on);
    }
    level.is_in_the_menu = true;
    play(&mut stage, &mut level, 40);
    let thrown = level.happened.iter().filter_map(|happening| match happening {
        Happening::Spawn { spawnable, .. } => Some(*spawnable),
        _ => None,
    });
    assert_eq!(thrown.collect::<Vec<_>>(), [2, 1, 3]);
}

#[test]
fn a_random_size_is_drawn_before_the_thing_starts_to_shrink() {
    let key = |time: f32| Key { time, value: 1.0 + time, slope_in: 1.0, slope_out: 1.0 };
    let size = Part::RandomSize { between: [0.5, 1.0], curve: Curve { keys: vec![key(0.0), key(1.0)] } };
    let (mut stage, mut level) = level(vec![node("Ball", None, [0.0; 3], vec![Part::Shrinks { seconds: 2.0 }, size])]);
    assert!((level.tree.nodes[0].scale[0] - 1.5).abs() < 1e-6, "{:?}", level.tree.nodes[0].scale);
    play(&mut stage, &mut level, 60);
    assert!((level.tree.nodes[0].scale[0] - 0.75).abs() < 1e-3, "{:?}", level.tree.nodes[0].scale);
}

#[test]
fn a_body_that_shrinks_weighs_its_own_collider_again() {
    let turns_by = |scale: f32, seconds_of_shrinking: Option<f32>| {
        let block = Node { scale: [scale; 3], ..node("Block", None, [0.0; 3], vec![body(false), block()]) };
        let (mut stage, mut level) = level(vec![block]);
        if let Some(seconds) = seconds_of_shrinking {
            level.go_with_the_level();
            level.shrink_what_goes_with_the_level();
            level.go_on_shrinking(&mut stage, seconds);
        }
        stage.scene.bodies[level.added.bodies[0].expect("a body")].inverse_inertia
    };
    assert_eq!(turns_by(1.0, Some(0.5)), turns_by(0.5, None));
}

#[test]
fn a_body_whose_collider_comes_first_is_placed_after_it_is_weighed() {
    let lopsided = || {
        let Part::Collider(own) = block() else { panic!("a collider") };
        Part::Collider(Collider { shape: Shape::Box { center: [0.3, 0.1, 0.7], size: [1.0, 2.0, 3.0] }, ..own })
    };
    let block =
        Node { rotation: [0.6, 0.0, 0.0, 0.8], ..node("Block", None, [0.1, 7.3, 4.9], vec![lopsided(), body(false)]) };
    let (mut stage, mut level) = level(vec![block]);
    level.go_with_the_level();
    level.shrink_what_goes_with_the_level();
    level.go_on_shrinking(&mut stage, 0.3);
    let own = level.added.bodies[0].expect("a body");
    let center = stage.scene.bodies[own].center_to_world;
    stage.scene.place(own, &level.object_of(0).place());
    assert_eq!(stage.scene.bodies[own].center_to_world, center);
}

#[test]
fn what_gets_another_parent_tells_its_body_the_last_bits_of_its_new_place() {
    let (crate_x, group_x) = (-0.863_281_3, 0.690_625);
    let nodes = vec![
        Node { scale: [0.8; 3], ..node("Group", None, [group_x, 0.0, 0.0], vec![Part::GathersWhatIsBelow]) },
        node("Ice", Some(0), [crate_x, 0.0, 0.0], vec![]),
        node("Piece", Some(1), [0.0; 3], vec![body(true), block()]),
    ];
    let untouched = crate_x * 0.8 + group_x;
    let (stage, level) = level(nodes);
    let piece = stage.scene.bodies[level.added.bodies[2].expect("a body")].pose().position;
    assert_eq!(level.tree.nodes[2].parent, Some(0));
    assert_eq!(piece, level.place_of(2).position);
    assert_ne!(piece.x.to_bits(), untouched.to_bits());
}

#[test]
fn what_shrinks_starts_from_its_size_before_the_frame_ends() {
    let (mut stage, mut level) = level(vec![node("Barrel", None, [0.0; 3], vec![Part::RemovedOnLevelChange])]);
    level.shrink_what_goes_with_the_level();
    level.tree.nodes[0].scale = [3.0; 3];
    level.go_on_shrinking(&mut stage, 0.25);
    assert_eq!(level.tree.nodes[0].scale, [0.75; 3]);
    assert_eq!(level.scale_before_it_shrank(), Some(vec3(3.0, 3.0, 3.0)));
}
