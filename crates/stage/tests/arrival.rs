use sf_maps::{
    Body, Collider, ConstantForce, Destructible, Drive, Give, Joint, Motion, Node, Part, PhysicsSettings, Shape,
    Surface, Tree,
};
use sf_physics::Scene;
use sf_physics::math::{Quat, Transform, vec3};
use sf_stage::{Cue, Frame, Level, Luck, Stage};

const FALLS_WHILE_LOADING: f32 = 0.03;

fn node(name: &str, parent: Option<u32>, position: [f32; 3], parts: Vec<Part>) -> Node {
    let (rotation, scale) = ([0.0, 0.0, 0.0, 1.0], [1.0; 3]);
    Node { name: name.into(), parent, active: true, layer: 0, position, rotation, scale, parts, file_orders: vec![] }
}

fn body(is_smoothed: bool) -> [Part; 2] {
    let (drag, angular_drag, gravity, kinematic) = (0.0, 0.0, true, false);
    let own = Body {
        file_order: 0,
        mass: 10.0,
        drag,
        angular_drag,
        gravity,
        kinematic,
        is_smoothed,
        collides_continuously: false,
        constraints: 0,
    };
    let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
    let (trigger, enabled, surface, hazard) = (false, true, Surface::default(), None);
    [Part::Body(own), Part::Collider(Collider { file_order: 0, shape, trigger, enabled, surface, hazard })]
}

fn arrived(nodes: Vec<Node>) -> (Stage, Level) {
    let physics = PhysicsSettings { layer_masks: vec![u32::MAX; 32], ..PhysicsSettings::default() };
    let mut stage = Stage::new(&physics);
    let tree = Tree { name: "Map".into(), nodes };
    let mut level = Level::new(&mut stage, &tree, Luck::of(|_, [least, _]| least));
    level.arrive(&mut stage);
    (stage, level)
}

fn beside_the_screen(things: impl IntoIterator<Item = Node>) -> Vec<Node> {
    std::iter::once(node("Map", None, [0.0, 0.0, -40.0], vec![])).chain(things).collect()
}

#[test]
fn a_map_slides_in_and_lets_go_of_all_but_its_pieces() {
    let (index, threshold, middle) = (0, 8.0, [0.0; 3]);
    let piece =
        |simple| Part::Destructible(Destructible { index, threshold, simple, middle, ..Destructible::default() });
    let with = |name, z, part| node(name, Some(0), [0.0, 5.0, z], body(false).into_iter().chain([part]).collect());
    let none = [0.0; 3];
    let pushed = ConstantForce { force: [0.0, 500.0, 0.0], relative_force: none, torque: none, relative_torque: none };
    let things = [
        with("Pushed", 0.0, Part::ConstantForce(pushed)),
        with("Ice", 3.0, piece(false)),
        with("Chain", 6.0, piece(true)),
        with("Rock", 9.0, Part::StaysKinematic),
        node("Link", Some(0), [0.0, 5.0, 12.0], body(false).into_iter().chain([true, false].map(piece)).collect()),
    ];
    let (stage, level) = arrived(beside_the_screen(things));
    let is_held = |node: usize| stage.scene.bodies[level.added.bodies[node].expect("a body")].is_kinematic;
    assert_eq!([1, 2, 3, 4, 5].map(is_held), [false, true, false, true, false]);
    let places = [1, 2, 3, 4].map(|node| level.place_of(node).position);
    assert_eq!(places.map(|place| place.z), [0.0, 3.0, 6.0, 9.0]);
    let moved = places.map(|place| (place.y - 5.0).abs());
    assert!(moved.iter().all(|moved| *moved < 2.0 * FALLS_WHILE_LOADING), "a push saved up while held: {moved:?}");
}

#[test]
fn a_smoothed_body_goes_away_between_its_last_two_places() {
    let two = [(false, 0.0), (true, 5.0)];
    let two = two.map(|(is_smoothed, z)| node("Crate", Some(0), [0.0, 5.0, z], body(is_smoothed).into()));
    let (_, level) = arrived(beside_the_screen(two));
    let [plain, smoothed] = [1, 2].map(|node| level.place_of(node).position.y);
    assert!(plain < smoothed && smoothed < 5.0, "{plain} {smoothed}");
}

#[test]
fn a_body_comes_back_as_smoothed_as_it_was_when_it_went() {
    let crates = [(false, 0.0), (true, 5.0)];
    let crates = crates.map(|(is_smoothed, z)| node("Crate", Some(0), [0.0, 5.0, z], body(is_smoothed).into()));
    let tree = Tree { name: "Map".into(), nodes: beside_the_screen(crates) };
    let mut stage = Stage::new(&PhysicsSettings::default());
    let mut level = Level::new(&mut stage, &tree, Luck::of(|_, [least, _]| least));
    let mut smoothed_after = |change: fn(&mut Scene)| {
        change(&mut stage.scene);
        level.switch(&mut stage, 0, false);
        level.switch(&mut stage, 0, true);
        [1, 2].map(|node| stage.scene.smooths(level.added.bodies[node].expect("a body")))
    };
    assert_eq!(smoothed_after(|_| ()), [false, true]);
    assert_eq!(smoothed_after(Scene::smooth_every_object), [true, true]);
    assert_eq!(smoothed_after(Scene::stop_smoothing), [false, false]);
}

#[test]
fn a_map_that_leaves_keeps_its_turn_and_one_that_comes_goes_last() {
    let tree = Tree { name: "Map".into(), nodes: beside_the_screen([]) };
    let mut stage = Stage::new(&PhysicsSettings::default());
    let mut turns_of = |is_on: bool| {
        let mut level = Level::new(&mut stage, &tree, Luck::of(|_, [least, _]| least));
        level.switch(&mut stage, 0, is_on);
        let before = level.turn;
        level.cues.push(Cue::SlideIn);
        level.update(&mut stage, Frame::of(1.0 / 60.0));
        level.turn > before
    };
    assert_eq!([true, false].map(&mut turns_of), [false, true]);
}

fn rope() -> Joint {
    let still = Drive { spring: 0.0, damper: 0.0, max_force: f32::MAX };
    Joint {
        file_order: 0,
        connected: None,
        anchor: [0.0; 3],
        connected_anchor: [0.0; 3],
        finds_connected_anchor: true,
        axis: [1.0, 0.0, 0.0],
        secondary_axis: [0.0, 1.0, 0.0],
        linear: [Motion::Locked; 3],
        angular: [Motion::Free; 3],
        linear_limit: 0.0,
        twist_limits: [0.0; 2],
        swing_limits: [0.0; 2],
        linear_give: Give::default(),
        twist_give: Give::default(),
        swing_give: Give::default(),
        linear_drives: [still; 3],
        twist_drive: still,
        swing_drive: still,
        target_position: [0.0; 3],
        collide_connected: false,
        projection_distance: None,
        break_force: None,
    }
}

#[test]
fn a_copy_without_a_body_stands_in_for_what_hangs_while_the_map_slides() {
    let hanging = body(false).into_iter().chain([Part::Joint(rope())]).collect();
    let tree = Tree {
        name: "Map".into(),
        nodes: vec![node("Map", None, [0.0; 3], vec![]), node("Lamp", Some(0), [0.0, 5.0, 0.0], hanging)],
    };
    let mut stage = Stage::new(&PhysicsSettings { layer_masks: vec![u32::MAX; 32], ..PhysicsSettings::default() });
    let mut level = Level::new(&mut stage, &tree, Luck::of(|_, [least, _]| least));
    let frame = Frame::of(stage.scene.settings.step_seconds);
    let mut seen = |level: &mut Level, cue: Cue| {
        level.cues.push(cue);
        level.update(&mut stage, frame);
        level.step(&mut stage);
        let met = stage.scene.nearest_on_a_ray(vec3(0.0, 9.0, 0.0), vec3(0.0, -1.0, 0.0), 9.0, |_| true);
        let has_a_body = met.map(|(shape, _)| stage.scene.shapes[shape].body.is_some());
        (has_a_body, [&level.tree.nodes, level.nodes_that_show(1)].map(|nodes| nodes[0].active && nodes[1].active))
    };
    let cues = [Cue::Hide { share_of_a_step: 0.5 }, Cue::SlideIn, Cue::LetGo];
    let wanted = [(None, [false; 2]), (Some(false), [false, true]), (Some(true), [true; 2])];
    assert_eq!(cues.map(|cue| seen(&mut level, cue)), wanted);
}

fn with_a_lamp(others: Vec<Node>) -> (Stage, Level) {
    let hanging = body(false).into_iter().chain([Part::Joint(rope())]).collect();
    let lamp = node("Lamp", Some(0), [0.0, 5.0, 0.0], hanging);
    let nodes = [node("Map", None, [0.0; 3], vec![]), lamp].into_iter().chain(others).collect();
    let mut stage = Stage::new(&PhysicsSettings { layer_masks: vec![u32::MAX; 32], ..PhysicsSettings::default() });
    let level = Level::new(&mut stage, &Tree { name: "Map".into(), nodes }, Luck::of(|_, [least, _]| least));
    (stage, level)
}

fn follow(stage: &mut Stage, level: &mut Level, cue: Cue) {
    level.cues.push(cue);
    level.update(stage, Frame::of(stage.scene.settings.step_seconds));
    level.step(stage);
}

#[test]
fn a_copy_does_not_know_the_scale_of_what_it_hangs_on() {
    let hanging = body(false).into_iter().chain([Part::Joint(rope())]).collect();
    let half = Node { scale: [0.5; 3], ..node("Chain", Some(0), [0.0; 3], vec![]) };
    let nodes = vec![node("Map", None, [0.0; 3], vec![]), half, node("Lamp", Some(1), [0.0, 10.0, 0.0], hanging)];
    let mut stage = Stage::new(&PhysicsSettings { layer_masks: vec![u32::MAX; 32], ..PhysicsSettings::default() });
    let mut level = Level::new(&mut stage, &Tree { name: "Map".into(), nodes }, Luck::of(|_, [least, _]| least));
    let mut lamp = |cue| {
        follow(&mut stage, &mut level, cue);
        let each = level.nodes_that_show_each();
        assert!((0..3).all(|node| std::ptr::eq(each[node], level.nodes_that_show(node))));
        let own = &level.nodes_that_show(2)[2];
        (own.position, own.scale)
    };
    lamp(Cue::Hide { share_of_a_step: 0.5 });
    assert_eq!(lamp(Cue::SlideIn), ([0.0, 10.0, 0.0], [2.0; 3]));
    assert_eq!(lamp(Cue::LetGo), ([0.0, 10.0, 0.0], [1.0; 3]));
}

#[test]
fn a_copy_is_made_before_what_hangs_is_switched_off() {
    let (mut stage, mut level) = with_a_lamp(vec![]);
    let numbers = [Cue::Hide { share_of_a_step: 0.5 }, Cue::SlideIn, Cue::LetGo].map(|cue| {
        follow(&mut stage, &mut level, cue);
        level.added.shapes_at(1).collect::<Vec<_>>()
    });
    assert_eq!(numbers, [vec![], vec![], vec![0]]);
}

#[test]
fn a_copy_leaves_behind_the_fixed_colliders_of_its_map() {
    let [_, collider] = body(false);
    let (mut stage, mut level) = with_a_lamp(vec![node("Ground", Some(0), [0.0; 3], vec![collider])]);
    follow(&mut stage, &mut level, Cue::Hide { share_of_a_step: 0.5 });
    follow(&mut stage, &mut level, Cue::SlideIn);
    level.leave(&mut stage);
    stage.step();
    let [of_the_copy, of_the_ground] = [(); 2].map(|()| stage.scene.add_a_passing_body().number);
    assert!(of_the_copy < of_the_ground, "{of_the_copy} {of_the_ground}");
}

#[test]
fn a_copied_joint_takes_who_it_holds_to_where_its_object_is_shown() {
    let tied = Part::Joint(Joint { connected: Some(1), ..rope() });
    let hanging = body(false).into_iter().chain([tied]).collect();
    let nodes = [
        node("Map", None, [0.0; 3], vec![]),
        node("Platform", Some(0), [0.0, 9.0, 0.0], body(false).into()),
        node("Lamp", Some(0), [0.0, 5.0, 0.0], hanging),
    ];
    let mut stage = Stage::new(&PhysicsSettings { layer_masks: vec![u32::MAX; 32], ..PhysicsSettings::default() });
    let mut level = Level::new(&mut stage, &Tree { name: "Map".into(), nodes: nodes.into() }, Luck::default());
    let platform = level.added.bodies[1].expect("a body");
    level.hold_everything(&mut stage);
    level.tree.nodes[1].position = [0.0, 9.25, 0.0];
    level.tree.nodes[1].rotation = [0xba30_a042, 0x3902_f23c, 0x39eb_69ec, 0x3f7f_fffa].map(f32::from_bits);
    follow(&mut stage, &mut level, Cue::SlideIn);
    let Transform { position, rotation: Quat { x, y, z, w } } = stage.scene.bodies[platform].pose();
    assert_eq!(position, vec3(0.0, 9.25, 0.0));
    assert_eq!([x, y, z, w].map(f32::to_bits), [0xba30_a043, 0x3902_f23d, 0x39eb_69ee, 0x3f7f_fffc]);
}

#[test]
fn a_copy_of_what_hangs_from_something_switched_off_has_a_body_until_it_hangs_there_too() {
    let next_number_when_off = |off: usize| {
        let hanging = body(false).into_iter().chain([Part::Joint(rope())]).collect();
        let mut nodes = vec![
            node("Map", None, [0.0; 3], vec![]),
            node("Chain", Some(0), [0.0; 3], vec![]),
            node("Lamp", Some(1), [0.0, 5.0, 0.0], hanging),
        ];
        nodes[off].active = false;
        let mut stage = Stage::new(&PhysicsSettings::default());
        let mut level = Level::new(&mut stage, &Tree { name: "Map".into(), nodes }, Luck::default());
        level.cues.push(Cue::SlideIn);
        level.update(&mut stage, Frame::of(0.02));
        stage.scene.add_a_passing_body().number
    };
    assert_eq!(next_number_when_off(1) + 1, next_number_when_off(2), "its number is free again");
}

#[test]
fn a_copy_under_something_switched_off_gives_its_number_back_before_those_that_stay_until_the_frame_ends() {
    let lamp = |above| {
        node("Lamp", Some(above), [0.0, 5.0, 0.0], body(false).into_iter().chain([Part::Joint(rope())]).collect())
    };
    let off = Node { active: false, ..node("Chain", Some(0), [0.0; 3], vec![]) };
    let nodes = vec![node("Map", None, [0.0; 3], vec![]), lamp(0), off, lamp(2)];
    let mut stage = Stage::new(&PhysicsSettings { layer_masks: vec![u32::MAX; 32], ..PhysicsSettings::default() });
    let mut level = Level::new(&mut stage, &Tree { name: "Map".into(), nodes }, Luck::default());
    let own = stage.scene.add_a_passing_body().number + 1;
    follow(&mut stage, &mut level, Cue::SlideIn);
    stage.step();
    assert_eq!([(); 2].map(|()| stage.scene.add_a_passing_body().number), [own - 2, own - 3]);
}
