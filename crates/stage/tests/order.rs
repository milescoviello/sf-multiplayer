#![allow(clippy::float_cmp)]

use sf_maps::{Body, Collider, Node, Part, PhysicsSettings, Shape, Surface, Tree};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::Local;
use sf_stage::{Added, Frame, Level, Luck, Stage};

const FREE: u8 = 0;
const FROZEN_ACROSS: u8 = 2;

fn node(parent: Option<u32>, constraints: u8) -> Node {
    let (rotation, scale) = ([0.0, 0.0, 0.0, 1.0], [1.0; 3]);
    let (file_order, mass, drag, angular_drag, gravity, kinematic, is_smoothed) =
        (0, 1.0, 0.0, 0.0, false, false, false);
    let body = Body {
        file_order,
        mass,
        drag,
        angular_drag,
        gravity,
        kinematic,
        is_smoothed,
        collides_continuously: false,
        constraints,
    };
    let position = [0.0, 0.0, parent.map_or(0.0, |_| 1.0)];
    Node {
        name: "Part".into(),
        parent,
        active: true,
        layer: 0,
        position,
        rotation,
        scale,
        parts: vec![Part::Body(body)],
        file_orders: vec![],
    }
}

fn whip(parts: usize, constraints: u8) -> Tree {
    let parts = (0..parts).map(|_| node(Some(0), constraints));
    Tree { name: "Whip".into(), nodes: std::iter::once(node(None, FREE)).chain(parts).collect() }
}

fn block(center: [f32; 3]) -> Part {
    let (file_order, trigger, enabled, surface, hazard) = (0, false, true, Surface::default(), None);
    let shape = Shape::Box { center, size: [1.0; 3] };
    Part::Collider(Collider { file_order, shape, trigger, enabled, surface, hazard })
}

fn numbers(added: &Added) -> Vec<usize> {
    added.bodies.iter().copied().flatten().collect()
}

#[test]
fn what_is_switched_on_or_off_goes_from_the_leaves_to_the_root() {
    let mut stage = Stage::new(&PhysicsSettings::default());
    let tree = whip(2, FREE);
    let added = stage.switch_on(&tree, Transform::IDENTITY);
    assert_eq!(numbers(&added), [2, 0, 1]);
    stage.switch_off(&tree, &added);
    stage.step();
    assert_eq!(numbers(&stage.switch_on(&tree, Transform::IDENTITY)), [0, 2, 1]);
}

#[test]
fn a_map_that_goes_gives_up_the_numbers_of_its_fixed_colliders_before_those_of_its_bodies() {
    let of_blocks = |blocks: [(f32, bool); 2]| {
        let blocks = blocks.map(|(along, is_free)| {
            let mut own = Node { position: [0.0, 0.0, along], ..node(Some(0), FREE) };
            own.parts.retain(|_| is_free);
            own.parts.push(block([0.0; 3]));
            own
        });
        let map = Node { parts: vec![], ..node(None, FREE) };
        Tree { name: "Map".into(), nodes: std::iter::once(map).chain(blocks).collect() }
    };
    let mut stage = Stage::new(&PhysicsSettings { layer_masks: vec![u32::MAX; 32], ..PhysicsSettings::default() });
    let _stays_in_use = stage.scene.add_a_passing_body();
    let mut first_of_a_pair_after = |blocks: [(f32, bool); 2]| {
        Level::new(&mut stage, &of_blocks(blocks), Luck::of(|_, [least, _]| least)).leave(&mut stage);
        stage.step();
        let pair = Level::new(&mut stage, &of_blocks([(0.0, true), (0.9, true)]), Luck::of(|_, [least, _]| least));
        stage.step();
        let first = stage.scene.shapes[stage.scene.touches()[0].shapes.0].body;
        let place = pair.added.bodies.iter().position(|body| *body == first);
        pair.leave(&mut stage);
        stage.step();
        place
    };
    let of_both_orders = [[(0.0, true), (5.0, false)], [(0.0, false), (5.0, true)]].map(&mut first_of_a_pair_after);
    assert_eq!(of_both_orders, [Some(1), Some(2)]);
}

#[test]
fn a_frozen_body_is_carried_along_by_the_body_it_hangs_from() {
    let mut stage = Stage::new(&PhysicsSettings::default());
    let numbers = numbers(&stage.switch_on(&whip(1, FROZEN_ACROSS), Transform::IDENTITY));
    let [above, below] = numbers[..] else { panic!("two bodies") };
    stage.scene.bodies[above].velocity = vec3(3.0, 0.0, 0.0);
    stage.scene.bodies[below].velocity = vec3(3.0, 0.0, 3.0);
    (0..10).for_each(|_| stage.step());
    let [above, below] = [above, below].map(|body| stage.scene.bodies[body].pose().position);
    assert!(above.x > 0.4 && below.x == above.x && below.z > 1.4, "{below:?} below {above:?}");
}

#[test]
fn a_frozen_body_goes_back_to_its_place_while_what_it_hangs_from_is_still_shown_behind_its_own() {
    const ALONG_IN_A_STEP: f32 = 3.0 / 60.0;
    let mut stage = Stage::new(&PhysicsSettings::default());
    let numbers = numbers(&stage.switch_on(&whip(1, FROZEN_ACROSS), Transform::IDENTITY));
    let [above, below] = numbers[..] else { panic!("two bodies") };
    stage.scene.bodies[above].velocity = vec3(3.0, 0.0, 0.0);
    stage.scene.bodies[below].velocity = vec3(0.0, 0.0, 3.0);
    stage.scene.smooth_every_object();
    let mut ahead_after = |share: f32| {
        stage.scene.show_objects_between_steps(share);
        stage.scene.put_objects_back_to_their_bodies();
        stage.step();
        let [above, below] = [above, below].map(|body| stage.scene.bodies[body].pose().position.x);
        below - above
    };
    let ahead = [1.0, 0.75, 1.0, 0.5].map(&mut ahead_after);
    let wanted = [0.0, 0.25, 0.25, 0.75].map(|steps| steps * ALONG_IN_A_STEP);
    assert!(ahead.iter().zip(wanted).all(|(ahead, wanted)| (ahead - wanted).abs() < 1e-5), "{ahead:?}");
}

#[test]
fn a_body_that_comes_back_takes_its_own_collider_before_those_below_it() {
    let mut tree = whip(1, FREE);
    tree.nodes[0].parts.push(block([0.0; 3]));
    tree.nodes[1].parts = vec![block([0.0; 3])];
    let mut stage = Stage::new(&PhysicsSettings::default());
    stage.switch_on(&tree, Transform::IDENTITY);
    assert_eq!(stage.scene.shapes.iter().map(|own| own.place.position.z).collect::<Vec<_>>(), [0.0, 1.0]);
}

#[test]
fn a_body_that_comes_back_keeps_its_speed_without_the_locked_axes_of_the_world_but_not_its_place() {
    const FROZEN_TURNS_Y_AND_Z: u8 = 32 | 64;
    let tree = Tree { name: "Shield".into(), nodes: vec![node(None, FROZEN_TURNS_Y_AND_Z)] };
    let mut stage = Stage::new(&PhysicsSettings::default());
    let added = stage.switch_on(&tree, Transform::IDENTITY);
    let mut before = stage.scene.bodies[added.bodies[0].expect("a body")];
    let tilted = Quat { x: 0.0, y: 0.6, z: 0.0, w: 0.8 };
    before.set_pose(&Transform { rotation: tilted, position: vec3(0.0, 9.0, 0.0) });
    (before.velocity, before.spin) = (vec3(4.0, 5.0, 6.0), vec3(1.0, 2.0, 3.0));
    stage.switch_off(&tree, &added);
    let added = stage.switch_on_again(&tree, Transform::IDENTITY, &[Some(before)]);
    let back = stage.scene.bodies[added.bodies[0].expect("a body")];
    assert_eq!((back.velocity, back.spin), (vec3(4.0, 5.0, 6.0), vec3(1.0, 0.0, 0.0)));
    assert_eq!((back.pose().position, back.pose().rotation), (Vec3::ZERO, Quat::IDENTITY));
}

#[test]
fn a_body_goes_along_with_the_one_it_hangs_from_only_in_the_step_in_which_it_sleeps() {
    let mut stage = Stage::new(&PhysicsSettings::default());
    let [above, below] = numbers(&stage.switch_on(&whip(1, FREE), Transform::IDENTITY))[..] else { panic!("two") };
    stage.scene.bodies[above].velocity = vec3(3.0, 0.0, 0.0);
    let mut moved_in = Vec::new();
    for step in 0..60 {
        let before = stage.scene.bodies[below].pose().position.x;
        stage.step();
        let along = stage.scene.bodies[below].pose().position.x - before;
        assert!(along == 0.0 || (along - 0.05).abs() < 1e-4, "{along}");
        moved_in.extend((along != 0.0).then_some(step));
    }
    assert!(moved_in.len() == 2 && moved_in[1] - moved_in[0] > 20, "{moved_in:?}");
}

#[test]
fn a_held_body_whose_parent_moves_goes_through_its_center_of_mass_twice() {
    [FREE, FROZEN_ACROSS].into_iter().for_each(goes_through_its_center_of_mass_twice);
}

#[test]
fn what_is_held_keeps_its_new_place_and_its_turn_when_it_gets_both_at_once() {
    let mut stage = Stage::new(&PhysicsSettings::default());
    let mut tree = whip(1, FREE);
    let mut added = stage.switch_on(&tree, Transform::IDENTITY);
    for node in [0, 1] {
        stage.set_kinematic(&mut tree, None, &mut added, (node, true));
    }
    let quarter = Quat { x: 0.5_f32.sqrt(), y: 0.0, z: 0.0, w: 0.5_f32.sqrt() };
    let there = Local { position: vec3(0.0, 0.0, 2.0), rotation: quarter, scale: vec3(1.0, 1.0, 1.0) };
    stage.put(&mut tree, None, &added, (0, there));
    stage.step();
    let found = numbers_of_both(&added).map(|body| stage.scene.bodies[body].pose());
    let is_near = |found: f32, wanted: f32| (found - wanted).abs() < 1e-6;
    assert!(found.iter().all(|pose| is_near(pose.rotation.x, quarter.x) && is_near(pose.rotation.w, quarter.w)));
    let places = found.map(|pose| pose.position);
    assert!(is_near(places[0].z, 2.0) && is_near(places[1].y, -1.0) && is_near(places[1].z, 2.0), "{places:?}");
}

fn numbers_of_both(added: &Added) -> [usize; 2] {
    [0, 1].map(|node| added.bodies[node].expect("a body"))
}

fn goes_through_its_center_of_mass_twice(constraints: u8) {
    let mut stage = Stage::new(&PhysicsSettings::default());
    let mut tree = whip(1, constraints);
    tree.nodes[1].rotation = [0.6, 0.0, 0.0, 0.8];
    tree.nodes[1].parts.extend([block([0.3, 0.0, 0.7]), block([0.0, 1.1, 0.2])]);
    let mut added = stage.switch_on(&tree, Transform::IDENTITY);
    stage.set_kinematic(&mut tree, None, &mut added, (1, true));
    let body = added.bodies[1].expect("a body");
    let own = stage.scene.bodies[body];
    let there = Local { position: vec3(0.0, 0.0, 2.0), rotation: Quat::IDENTITY, scale: vec3(1.0, 1.0, 1.0) };
    stage.put(&mut tree, None, &added, (0, there));
    stage.step();

    let through_the_center = |rotation: Quat| {
        let mut body = own;
        body.set_pose(&Transform { rotation, position: vec3(0.0, 0.0, 3.0) });
        body
    };
    let once = through_the_center(own.pose().rotation.normalized().normalized()).pose().rotation;
    let mut twice = through_the_center(once.normalized());
    assert_ne!(once, twice.pose().rotation);
    if constraints != FREE {
        twice.keep_locked(twice.center_to_world.position);
    }
    let found = stage.scene.bodies[body].pose();
    assert_eq!((found.rotation, found.position.z), (twice.pose().rotation, 3.0));
}

#[test]
fn a_body_that_grows_weighs_each_block_before_the_next_one_grows() {
    const SCALE: f32 = 1.1;
    let side = |along: f32| Node { parts: vec![block([0.0, 0.0, along])], ..node(Some(0), FREE) };
    let mut tree = Tree { name: "Pair".into(), nodes: vec![node(None, FREE), side(-3.0), side(1.0)] };
    let mut stage = Stage::new(&PhysicsSettings::default());
    let added = stage.load(&tree, None);
    let body = added.bodies[0].expect("a body");
    assert_eq!(stage.scene.bodies[body].center_in_body.position.z, 0.0);
    stage.stretch(&mut tree, None, &added, (0, vec3(SCALE, SCALE, SCALE)));
    let grown = SCALE.powi(3);
    let with_one_grown = (2.0 - 2.0 * SCALE * grown) / (1.0 + grown);
    let before = stage.scene.bodies[body].center_before.expect("the center before").position.z;
    assert!((before - with_one_grown).abs() < 1e-5, "{before} for {with_one_grown}");
}

#[test]
fn a_varied_part_grows_first_then_turns_and_moves_last() {
    let varied = Part::RandomVariation { scale: 0.3, position: 0.4, rotation: 70.0 };
    let place = Transform { position: vec3(0.3, 4.1, -20.7), rotation: Quat { x: 0.6, y: 0.0, z: 0.0, w: 0.8 } };
    let own = |parts: Vec<Part>| {
        let below = Node { parts, position: [0.3, 0.7, 1.9], ..node(Some(0), FREE) };
        let nodes = vec![Node { parts: vec![node(None, FREE).parts[0].clone()], ..node(None, FREE) }, below];
        Tree { name: "Pusher".into(), nodes }
    };
    let mut stage = Stage::new(&PhysicsSettings::default());
    let luck = Luck::of(|_, [low, high]| low + (high - low) * 0.8);
    let mut level = Level::build_at(&mut stage, &own(vec![block([0.2, 0.1, 0.4]), varied]), &place, luck);
    level.begin(&mut stage, Frame::of(0.0));
    let mut by_hand = own(vec![block([0.2, 0.1, 0.4])]);
    let Transform { position, rotation: Quat { x, y, z, w } } = place;
    (by_hand.nodes[0].position, by_hand.nodes[0].rotation) = (position.to_array(), [x, y, z, w]);
    let added = stage.load(&by_hand, None);
    let grown = 1.0 - 0.3 + ((1.0 + 0.3) - (1.0 - 0.3)) * 0.8;
    stage.stretch(&mut by_hand, None, &added, (1, vec3(1.0, 1.0, 1.0) * grown));
    let now = level.tree.nodes[1].clone();
    let [x, y, z, w] = now.rotation;
    let was = vec3(0.3, 0.7, 1.9);
    stage.put(&mut by_hand, None, &added, (1, Local { position: was, rotation: Quat { x, y, z, w }, scale: was }));
    let to = Vec3::from_array(now.position);
    stage.put(&mut by_hand, None, &added, (1, Local { position: to, rotation: Quat { x, y, z, w }, scale: was }));
    let pose = |added: &Added| {
        let Transform { position, rotation } = stage.scene.bodies[added.bodies[0].expect("a body")].center_to_world;
        [position.x, position.y, position.z, rotation.x, rotation.y, rotation.z, rotation.w].map(f32::to_bits)
    };
    assert_eq!(pose(&level.added), pose(&added));
}

#[test]
fn what_a_group_gathers_goes_behind_what_stands_in_it_already() {
    let empty = |parent: Option<u32>, parts: Vec<Part>| Node { parts, ..node(parent, FREE) };
    let nodes = vec![
        empty(None, vec![Part::GathersWhatIsBelow]),
        empty(Some(0), vec![]),
        node(Some(1), FREE),
        node(Some(0), FREE),
    ];
    let mut stage = Stage::new(&PhysicsSettings::default());
    let tree = Tree { name: "Group".into(), nodes };
    let level = Level::new(&mut stage, &tree, Luck::of(|_, [least, _]| least));
    let [gathered, stood_there] = [2, 3].map(|node| level.added.bodies[node].expect("a body"));
    level.leave(&mut stage);
    stage.step();
    let pair = Tree { name: "Pair".into(), nodes: vec![node(None, FREE), node(None, FREE)] };
    assert_eq!(numbers(&stage.load(&pair, None)), [gathered, stood_there]);
}

#[test]
fn two_trees_of_one_scene_are_made_in_the_order_of_their_file() {
    let at = |order: i64| {
        let mut own = node(None, FREE);
        own.parts.push(block([0.0; 3]));
        for part in &mut own.parts {
            match part {
                Part::Body(body) => body.file_order = order,
                Part::Collider(collider) => collider.file_order = 10 - order,
                _ => {}
            }
        }
        Tree { name: "Tree".into(), nodes: vec![own] }
    };
    let mut stage = Stage::new(&PhysicsSettings::default());
    let (level, beside) = Level::new_with(&mut stage, &at(2), &at(1), Luck::of(|_, [least, _]| least));
    let (own, beside) = (level.added.bodies[0].expect("a body"), beside[0].expect("a body"));
    assert_eq!([beside, own], [0, 1]);
    assert_eq!([own, beside].map(|body| stage.scene.shapes_of(body).to_vec()), [[0], [1]]);
}

#[test]
fn what_is_hung_on_a_body_takes_the_place_of_everything_below_it() {
    let own = |parent, block| Node { parts: vec![block], ..node(parent, FREE) };
    let mut stage = Stage::new(&PhysicsSettings::default());
    let mut root = node(None, FREE);
    root.parts.push(block([0.0; 3]));
    let mut gun = Tree { name: "Gun".into(), nodes: vec![root, own(Some(0), block([0.0; 3]))] };
    let present = Tree { name: "Present".into(), nodes: vec![own(None, block([0.0, 2.0, 0.0]))] };
    let mut added = stage.load(&gun, Some(Transform::IDENTITY));
    let body = added.bodies[0].expect("the body");
    stage.hang_in_place_of_everything_below((&mut gun, Transform::IDENTITY), &mut added, &present);
    let shapes = stage.scene.shapes_of(body);
    let heights: Vec<f32> = shapes.iter().map(|shape| stage.scene.shapes[*shape].place.position.y).collect();
    assert_eq!(heights, [0.0, 2.0]);
    assert_eq!([1, 2].map(|node| added.colliders_of(node)), [0, 1]);
    assert!(!gun.nodes[1].active && gun.nodes[2].parent == Some(0));
}
