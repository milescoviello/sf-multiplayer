mod crates;

use crates::{at, crate_at, floor, height, run};
use sf_physics::math::Quat;
use sf_physics::{BodyId, Drive, Freedom, Give, Joint, JointId, Scene, Settings};

fn hold(scene: &mut Scene, bodies: [BodyId; 2], change: impl FnOnce(&mut Joint)) -> JointId {
    let mut joint = Joint {
        bodies: bodies.map(Some),
        bodies_collide: false,
        frames_in_body: [at(-0.5, 0.0), at(0.5, 0.0)],
        linear: [Freedom::Locked; 3],
        twist: Freedom::Locked,
        swing: [Freedom::Locked; 2],
        linear_limit: 0.0,
        twist_limits: [0.0; 2],
        swing_limits: [0.0; 2],
        linear_give: Give::default(),
        twist_give: Give::default(),
        swing_give: Give::default(),
        twist_drive: Drive::default(),
        swing_drive: Drive::default(),
        target: Quat::IDENTITY,
        projection_distance: None,
        break_force: None,
    };
    change(&mut joint);
    scene.add_joint(joint)
}

#[test]
fn a_joint_holds_until_it_is_removed() {
    let mut scene = floor();
    let bodies = [1.0, 0.0].map(|x| crate_at(&mut scene, x, 5.0));
    scene.bodies[bodies[1]].is_kinematic = true;
    let joint = hold(&mut scene, bodies, |_| ());
    run(&mut scene, 30);
    assert!((height(&scene, bodies[0]) - 5.0).abs() < 0.05);
    scene.remove_joint(joint);
    assert!(scene.joint(joint).is_none());
    run(&mut scene, 60);
    assert!((height(&scene, bodies[0]) - 0.5).abs() < 0.1);
}

#[test]
fn what_hangs_together_is_held_carried_and_let_go_again() {
    let mut scene = floor();
    let row = [0.0, 1.0, 2.0].map(|x| crate_at(&mut scene, x, 0.5));
    let other = crate_at(&mut scene, 3.05, 0.5);
    row.windows(2).for_each(|pair| {
        hold(&mut scene, [pair[1], pair[0]], |_| ());
    });
    for up in [3.5, 2.5, 4.5] {
        run(&mut scene, 40);
        for body in row {
            scene.set_kinematic(body, true);
        }
        run(&mut scene, 3);
        for (x, body) in [0.0, 1.0, 2.0].into_iter().zip(row) {
            scene.place(body, &at(x, up));
        }
        run(&mut scene, 3);
        for body in row {
            scene.set_kinematic(body, false);
        }
        run(&mut scene, 90);
        let heights = row.map(|body| height(&scene, body));
        assert!(heights.iter().all(|height| (height - 0.5).abs() < 0.05), "after {up}: {heights:?}");
        assert!((height(&scene, other) - 0.5).abs() < 0.05);
    }
}

#[test]
fn a_joint_that_breaks_in_a_step_pulls_nobody_back_in_it() {
    let place_after = |projection_distance: Option<f32>, break_force: Option<f32>| {
        let mut scene = Scene::new(Settings::default());
        let row = [0.0, 1.0, 2.0].map(|x| crate_at(&mut scene, x, 5.0));
        scene.bodies[row[0]].is_kinematic = true;
        scene.bodies[row[2]].velocity.x = 300.0;
        hold(&mut scene, [row[1], row[0]], |_| ());
        hold(&mut scene, [row[2], row[1]], |joint| {
            (joint.projection_distance, joint.break_force) = (projection_distance, break_force);
        });
        scene.step();
        scene.bodies[row[2]].pose().position
    };
    let [free, pulled] = [None, Some(0.01)].map(|distance| place_after(distance, None));
    assert!(pulled.x < free.x - 0.01, "{pulled:?} {free:?}");
    assert_eq!([1.0, f32::MAX].map(|force| place_after(Some(0.01), Some(force))), [free, pulled]);
}

#[test]
fn two_that_touch_still_do_when_a_joint_ties_them() {
    let touches_after = |is_tied: bool| {
        let mut scene = floor();
        let row = [0.0, 1.0].map(|x| crate_at(&mut scene, x, 0.5));
        run(&mut scene, 2);
        if is_tied {
            hold(&mut scene, [row[1], row[0]], |_| ());
        }
        run(&mut scene, 1);
        scene.touches().len()
    };
    assert_eq!(touches_after(true), touches_after(false));
}
