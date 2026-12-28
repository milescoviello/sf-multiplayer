#![allow(clippy::float_cmp)]

use sf_maps::{Body, Node, Part, PhysicsSettings, Tree};
use sf_physics::math::{Transform, vec3};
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
    }
}

fn whip(parts: usize, constraints: u8) -> Tree {
    let parts = (0..parts).map(|_| node(Some(0), constraints));
    Tree { name: "Whip".into(), nodes: std::iter::once(node(None, FREE)).chain(parts).collect() }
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
