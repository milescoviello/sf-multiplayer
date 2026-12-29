#![allow(clippy::float_cmp)]

use sf_maps::{Body, Collider, Node, Part, PhysicsSettings, Shape, Surface, Tree};
use sf_physics::math::{Quat, Transform, vec3};
use sf_physics::unity::Local;
use sf_stage::{Added, Stage};

const FREE: u8 = 0;
const FROZEN_ACROSS: u8 = 2;

fn node(parent: Option<u32>, constraints: u8) -> Node {
    let (rotation, scale) = ([0.0, 0.0, 0.0, 1.0], [1.0; 3]);
    let (file_order, mass, drag, angular_drag, gravity, kinematic, is_smoothed) =
        (0, 1.0, 0.0, 0.0, false, false, false);
    let body = Body { file_order, mass, drag, angular_drag, gravity, kinematic, is_smoothed, constraints };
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
fn a_body_that_comes_back_takes_its_own_collider_before_those_below_it() {
    let mut tree = whip(1, FREE);
    tree.nodes[0].parts.push(block([0.0; 3]));
    tree.nodes[1].parts = vec![block([0.0; 3])];
    let mut stage = Stage::new(&PhysicsSettings::default());
    stage.switch_on(&tree, Transform::IDENTITY);
    assert_eq!(stage.scene.shapes.iter().map(|own| own.place.position.z).collect::<Vec<_>>(), [0.0, 1.0]);
}

#[test]
fn a_held_body_whose_parent_moves_goes_through_its_center_of_mass_twice() {
    let mut stage = Stage::new(&PhysicsSettings::default());
    let mut tree = whip(1, FREE);
    tree.nodes[1].rotation = [0.6, 0.0, 0.0, 0.8];
    tree.nodes[1].parts.extend([block([0.3, 0.0, 0.7]), block([0.0, 1.1, 0.2])]);
    let mut added = stage.switch_on(&tree, Transform::IDENTITY);
    stage.set_kinematic(&mut tree, None, &mut added, (1, true));
    let body = added.bodies[1].expect("a body");
    let own = stage.scene.bodies[body];
    let there = Local { position: vec3(0.0, 0.0, 2.0), rotation: Quat::IDENTITY, scale: vec3(1.0, 1.0, 1.0) };
    stage.put(&mut tree, None, &added, (0, there));

    let through_the_center = |rotation: Quat| {
        let mut body = own;
        body.set_pose(&Transform { rotation, position: vec3(0.0, 0.0, 3.0) });
        body.pose().rotation
    };
    let once = through_the_center(own.pose().rotation.normalized().normalized());
    let twice = through_the_center(once.normalized());
    let found = stage.scene.bodies[body].pose();
    assert_eq!((found.rotation, found.position.z), (twice, 3.0));
    assert_ne!(once, twice);
}
