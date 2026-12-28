use sf_maps::{Body, Collider, Combine, Direction, Node, Part, PathMover, PhysicsSettings, Shape, Surface, Tree};
use sf_stage::{Level, Stage};

const FRAME_SECONDS: f32 = 1.0 / 60.0;

fn node(name: &str, at: [f32; 3], parts: Vec<Part>) -> Node {
    let (rotation, scale) = ([0.0, 0.0, 0.0, 1.0], [1.0; 3]);
    Node { name: name.into(), parent: None, active: true, layer: 0, position: at, rotation, scale, parts }
}

fn body(gravity: bool) -> Part {
    let (drag, angular_drag, constraints) = (0.0, 0.0, 0);
    Part::Body(Body { file_order: 0, mass: 10.0, drag, angular_drag, gravity, kinematic: false, constraints })
}

fn block(size: [f32; 3], enabled: bool) -> Part {
    let (friction_combine, bounce_combine) = (Combine::Average, Combine::Average);
    let surface =
        Surface { dynamic_friction: 0.6, static_friction: 0.6, bounciness: 0.0, friction_combine, bounce_combine };
    let shape = Shape::Box { center: [0.0; 3], size };
    Part::Collider(Collider { file_order: 0, shape, trigger: false, enabled, surface, hazard: None })
}

fn level(nodes: Vec<Node>) -> (Stage, Level) {
    let settings =
        PhysicsSettings { gravity: -20.0, step_seconds: 0.01666, layer_masks: vec![u32::MAX; 32], player_mass: 1.0 };
    let mut stage = Stage::new(&settings);
    let level = Level::new(&mut stage, &Tree { name: "Level".into(), nodes }, None);
    (stage, level)
}

fn play(stage: &mut Stage, level: &mut Level, frames: usize) {
    for _ in 0..frames {
        level.step(stage);
        level.update(stage, FRAME_SECONDS);
    }
}

#[test]
fn a_gun_hovers_over_the_ground_and_turns_solid_after_its_hollow_time() {
    let gun = Part::WeaponPickup { id: 1, up_force: 7.0, fly_up_after: 0.0, unending: false };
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
