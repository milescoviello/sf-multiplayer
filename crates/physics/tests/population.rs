mod crates;

use crates::{HALF, SURFACE, at, crate_at, floor, height, run};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::pose_rotation;
use sf_physics::{Balance, Body, BodyId, Cast, Form, Locks, Push, Scene, Settings, Shape, Shown};

#[test]
fn what_rested_on_a_removed_crate_wakes_and_falls() {
    let mut scene = floor();
    let [low, high] = [0.5, 1.5].map(|y| crate_at(&mut scene, 0.0, y));
    run(&mut scene, 120);
    assert!(scene.bodies[high].sleep.asleep);
    scene.remove(low);
    run(&mut scene, 60);
    assert!(!scene.is_here(low));
    assert!((height(&scene, high) - 0.5).abs() < 0.02, "it hangs at {}", height(&scene, high));
}

#[test]
fn a_reference_ends_with_its_body_although_another_takes_the_number() {
    let mut scene = floor();
    let gone = crate_at(&mut scene, 0.0, 2.0);
    let reference = scene.reference_to(gone);
    assert_eq!(scene.referred(reference), Some(gone));
    scene.remove(gone);
    assert_eq!(scene.referred(reference), None);
    run(&mut scene, 1);
    let next = crate_at(&mut scene, 0.0, 2.0);
    assert_eq!((next, scene.referred(reference)), (gone, None));
}

#[test]
fn a_touch_is_told_until_the_step_in_which_its_body_falls_asleep() {
    let mut scene = floor();
    let own = crate_at(&mut scene, 0.0, 0.5);
    while !scene.bodies[own].sleep.asleep {
        run(&mut scene, 1);
        assert_eq!(scene.touches().len(), 1);
    }
    run(&mut scene, 1);
    assert!(scene.touches().is_empty());
}

#[test]
fn a_shape_that_grows_where_it_is_touches_what_it_reaches() {
    let mut scene = floor();
    crate_at(&mut scene, 0.0, 1.2);
    run(&mut scene, 2);
    assert!(scene.touches().is_empty());
    scene.resize_shape(0, Form::Box { half: vec3(20.0, 1.4, 20.0) });
    run(&mut scene, 1);
    assert_eq!(scene.touches().len(), 1);
}

#[test]
fn for_one_step_a_body_touches_from_where_its_center_was_before_it_was_weighed() {
    let deepest = |scene: &Scene| {
        let depths = scene.touches().iter().flat_map(|touched| &touched.contacts).map(|contact| contact.separation);
        depths.min_by(f32::total_cmp)
    };
    let mut scene = floor();
    let body = crate_at(&mut scene, 0.0, 0.5);
    scene.bodies[body].gravity = false;
    run(&mut scene, 2);
    assert!(deepest(&scene).is_some_and(|depth| depth.abs() < 1e-3));
    let centered = Balance::of(20.0, [(&Form::Box { half: HALF }, Transform::IDENTITY)]);
    let above = Balance { center: at(0.0, 0.2), ..centered };
    scene.bodies[body].set_balance(&above);
    run(&mut scene, 1);
    assert_eq!(deepest(&scene), None);
    run(&mut scene, 1);
    assert!(deepest(&scene).is_some_and(|depth| depth.abs() < 1e-3));
    scene.bodies[body].set_balance(&centered);
    scene.bodies[body].set_balance(&above);
    scene.bodies[body].set_balance(&centered);
    run(&mut scene, 1);
    assert!(deepest(&scene).is_some_and(|depth| (depth + 0.2).abs() < 1e-3), "{:?}", deepest(&scene));
}

#[test]
fn a_body_that_is_let_go_touches_from_its_center_before_only_while_one_of_its_pairs_is_left() {
    let touches_the_floor_when = |the_pair_is_left: bool| {
        let mut scene = floor();
        let [body, above] = [0.5, 1.495].map(|up| crate_at(&mut scene, 0.0, up));
        scene.set_kinematic(body, true);
        run(&mut scene, 1);
        assert!(!scene.touches().is_empty());
        if !the_pair_is_left {
            scene.remove(above);
        }
        scene.set_kinematic(body, false);
        let centered = Balance::of(20.0, [(&Form::Box { half: HALF }, Transform::IDENTITY)]);
        scene.bodies[body].set_balance(&Balance { center: at(0.0, 0.2), ..centered });
        run(&mut scene, 1);
        scene.touches().iter().any(|touched| scene.shapes[touched.shapes.1].body.is_none())
    };
    assert_eq!([true, false].map(touches_the_floor_when), [false, true]);
}

#[test]
fn a_held_body_ignores_what_pushes_it_and_keeps_its_center() {
    let mut scene = Scene::new(Settings::default());
    let body = crate_at(&mut scene, 0.0, 5.0);
    let form = Form::Box { half: HALF };
    let off_center = Balance::of(20.0, [(&form, at(0.3, 0.0))]);
    scene.set_kinematic(body, true);
    let center = scene.bodies[body].center_in_body;
    scene.bodies[body].shove(vec3(0.0, 9000.0, 0.0), Push::Force);
    scene.bodies[body].twist(vec3(0.0, 0.0, 9000.0), Push::Impulse);
    scene.weigh(body, &off_center, &at(0.0, 5.0));
    assert_eq!(scene.bodies[body].center_in_body, center);
    run(&mut scene, 2);
    scene.set_kinematic(body, false);
    run(&mut scene, 1);
    let Body { velocity, spin, .. } = &scene.bodies[body];
    assert!(velocity.y < 0.0 && *spin == Vec3::ZERO, "{velocity:?} {spin:?}");
}

#[test]
fn a_held_body_sleeps_on_when_its_shape_gets_another_size() {
    let mut scene = Scene::new(Settings::default());
    let body = crate_at(&mut scene, 0.0, 5.0);
    scene.set_kinematic(body, true);
    scene.smooth(body);
    run(&mut scene, 2);
    let shape = scene.shapes_of(body)[0];
    scene.resize_shape(shape, Form::Box { half: HALF * 2.0 });
    run(&mut scene, 1);
    assert!(scene.place_shown(body, Shown::BetweenSteps { share: 0.5 }).is_none());
}

#[test]
fn a_shape_that_gets_another_size_loses_its_grip() {
    let slides_on = |is_resized: bool| {
        let mut scene = floor();
        let body = crate_at(&mut scene, 0.0, 0.5);
        run(&mut scene, 10);
        scene.bodies[body].velocity.x = 0.3;
        for _ in 0..3 {
            if is_resized {
                scene.resize_shape(0, scene.shapes[0].form.clone());
            }
            run(&mut scene, 1);
        }
        scene.bodies[body].pose().position.x
    };
    assert!(slides_on(true) > slides_on(false), "{} {}", slides_on(true), slides_on(false));
}

#[test]
fn a_touch_that_goes_on_is_told_only_to_who_hears_of_it() {
    let mut scene = floor();
    let [_, hearer] = [-2.0, 2.0].map(|x| crate_at(&mut scene, x, 0.5));
    let own = scene.shapes_of(hearer)[0];
    for (id, shape) in scene.shapes.iter_mut().enumerate() {
        shape.hears_lasting_touches = id == own;
    }
    run(&mut scene, 1);
    assert_eq!(scene.touches().len(), 2);
    run(&mut scene, 1);
    let told: Vec<_> = scene.touches().iter().map(|touch| touch.shapes.0.max(touch.shapes.1)).collect();
    assert_eq!(told, [own]);
}

#[test]
fn a_move_too_small_for_a_normal_number_is_none() {
    let mut scene = Scene::new(Settings::default());
    let door = crate_at(&mut scene, 0.0, 5.0);
    scene.bodies[door].velocity.x = 4e-37;
    run(&mut scene, 1);
    let Body { velocity, center_to_world, .. } = scene.bodies[door];
    assert_eq!([velocity.x, center_to_world.position.x], [4e-37, 0.0]);
}

#[test]
fn a_script_is_told_the_mass_that_is_left_of_its_inverse() {
    let mut scene = Scene::new(Settings::default());
    let body = crate_at(&mut scene, 0.0, 0.0);
    let told = |mass: f32| Body { mass, inverse_mass: 1.0 / mass, ..scene.bodies[body] }.told_mass();
    assert_eq!([told(60.0), told(100.0)].map(f32::to_bits), [59.999_996_f32, 100.0].map(f32::to_bits));
}

#[test]
fn only_what_collides_continuously_stops_at_what_it_would_fly_through() {
    let height_after_a_step = |is_continuous: bool| {
        let mut scene = floor();
        let own = crate_at(&mut scene, 0.0, 3.0);
        if is_continuous {
            scene.collide_continuously(own);
        }
        scene.bodies[own].velocity = vec3(0.0, -400.0, 0.0);
        run(&mut scene, 1);
        scene.bodies[own].pose().position.y
    };
    let [through, stopped] = [false, true].map(height_after_a_step);
    assert!(through < -3.0 && (stopped - 0.5).abs() < 0.01, "{through} {stopped}");
}

#[test]
fn what_is_hit_in_flight_takes_half_the_speed_of_its_equal_and_hears_of_it() {
    let mut scene = floor();
    let [own, met] = [-6.0, 0.0].map(|x| crate_at(&mut scene, x, 9.0));
    scene.collide_continuously(own);
    scene.bodies[own].velocity = vec3(400.0, 0.0, 0.0);
    run(&mut scene, 1);
    let [slowed, pushed] = [own, met].map(|body| scene.bodies[body].velocity.x);
    assert!((slowed - 200.0).abs() < 0.01 && (pushed - 200.0).abs() < 0.01, "{slowed} {pushed}");
    assert!((scene.bodies[own].pose().position.x + 1.0).abs() < 0.01);
    assert_eq!(scene.touches().iter().filter(|touch| touch.is_new).count(), 1);
}

#[test]
fn contacts_end_in_whatever_way_a_held_body_goes_before_the_next_step() {
    type Goes = fn(&mut Scene, BodyId, BodyId);
    let ways: [Goes; 4] = [
        |scene, below, _| scene.remove(below),
        |scene, below, above| {
            scene.place(below, &at(9.0, 9.0));
            scene.bodies[above].sleep.disturb();
        },
        |scene, below, above| {
            scene.set_kinematic(above, true);
            scene.remove(below);
        },
        |scene, _, above| {
            scene.set_kinematic(above, true);
            scene.step();
            scene.set_kinematic(above, false);
        },
    ];
    for (way, goes) in ways.into_iter().enumerate() {
        let mut scene = floor();
        let [below, above] = [0.5, 1.5].map(|up| crate_at(&mut scene, 0.0, up));
        run(&mut scene, 30);
        scene.set_kinematic(below, true);
        goes(&mut scene, below, above);
        run(&mut scene, 200);
        let up = scene.bodies[above].pose().position.y;
        let lies_at = if way == 3 || scene.bodies[above].is_kinematic { 1.5 } else { 0.5 };
        assert!((up - lies_at).abs() < 0.05 && scene.bodies[above].sleep.asleep, "way {way}: {up}");
    }
}

#[test]
fn a_held_body_forgets_the_forces_it_got_before() {
    let mut scene = Scene::new(Settings { gravity: Vec3::ZERO, ..Settings::default() });
    let own = crate_at(&mut scene, 0.0, 0.0);
    scene.bodies[own].shove(vec3(0.0, 500.0, 0.0), Push::Force);
    scene.bodies[own].twist(vec3(0.0, 0.0, 500.0), Push::Impulse);
    scene.set_kinematic(own, true);
    run(&mut scene, 2);
    scene.set_kinematic(own, false);
    run(&mut scene, 2);
    assert_eq!((scene.bodies[own].velocity, scene.bodies[own].spin), (Vec3::ZERO, Vec3::ZERO));
}

#[test]
fn a_held_body_that_is_let_go_keeps_the_speed_with_which_it_was_led() {
    let mut scene = Scene::new(Settings { gravity: Vec3::ZERO, ..Settings::default() });
    let own = crate_at(&mut scene, 0.0, 0.0);
    scene.bodies[own].velocity = vec3(0.0, 9.0, 0.0);
    scene.set_kinematic(own, true);
    assert_eq!(scene.bodies[own].velocity, Vec3::ZERO);
    scene.lead(own, vec3(0.0, 0.0, 0.5));
    run(&mut scene, 1);
    let led = scene.bodies[own].velocity;
    scene.set_kinematic(own, false);
    assert!(led.z > 1.0);
    assert_eq!(scene.bodies[own].velocity, led);
}

#[test]
fn objects_show_between_two_steps_while_their_bodies_stay_true() {
    let mut scene = Scene::new(Settings { gravity: Vec3::ZERO, ..Settings::default() });
    let own = crate_at(&mut scene, 0.0, 0.0);
    scene.bodies[own].velocity = vec3(1.0, 0.0, 0.0);
    let along = |scene: &Scene| scene.place_of_the_object(own).position.x;
    let is_near = |found: f32, wanted: f32| (found - wanted).abs() < 1e-6;
    scene.smooth_every_object();
    scene.show_objects_between_steps(0.25);
    assert!(is_near(along(&scene), 0.0), "nothing is known before the first step");
    run(&mut scene, 1);
    let step = scene.bodies[own].pose().position.x;
    scene.show_objects_between_steps(0.25);
    assert!(is_near(along(&scene), step * 0.25) && is_near(scene.bodies[own].pose().position.x, step));
    scene.put_objects_back_to_their_bodies();
    assert!(is_near(along(&scene), step));
    scene.place(own, &at(5.0, 0.0));
    scene.show_objects_between_steps(0.25);
    assert!(is_near(along(&scene), 5.0), "what a script moves starts over");
    assert!(scene.place_shown(own, Shown::BetweenSteps { share: 0.25 }).is_none());
    assert!(scene.place_shown(own, Shown::WhereTheBodyIs).is_some(), "but it goes back to its body all the same");
    run(&mut scene, 1);
    scene.show_objects_between_steps(0.25);
    scene.stop_smoothing();
    assert!(is_near(along(&scene), 5.0 + step * 0.25), "an object stays where it was shown until the next step");
    run(&mut scene, 1);
    assert!(is_near(along(&scene), 5.0 + step * 2.0));
}

#[test]
fn a_held_body_that_is_led_turns_by_what_rounding_makes_of_its_rotation() {
    const IN_TURN: [[u32; 4]; 2] =
        [[0x3dff_0b0d, 0x3ed2_7bab, 0xbf46_1120, 0xbeee_7087], [0x3dff_0b0f, 0x3ed2_7bad, 0xbf46_1122, 0xbeee_7089]];
    const SPINS: [[u32; 3]; 2] = [[0, 0xb570_1899, 0xb670_1899], [0, 0x3570_1899, 0x3670_1899]];
    let step_seconds = f32::from_bits(0x3c88_7a8d);
    let mut scene = Scene::new(Settings { step_seconds, ..Settings::default() });
    let own = crate_at(&mut scene, 0.0, 0.0);
    scene.set_kinematic(own, true);
    let [x, y, z, w] = IN_TURN[0].map(f32::from_bits);
    scene.place(own, &Transform { rotation: Quat { x, y, z, w }, position: Vec3::ZERO });
    for step in 1..5 {
        let there = vec3(0.0, 0.0, step as f32);
        let rotation = pose_rotation(scene.bodies[own].pose().rotation);
        scene.place(own, &Transform { rotation, position: there });
        scene.lead(own, there);
        scene.step();
        let Body { velocity, spin, .. } = scene.bodies[own];
        let Transform { rotation: Quat { x, y, z, w }, position } = scene.bodies[own].pose();
        assert_eq!([x, y, z, w].map(f32::to_bits), IN_TURN[step % 2], "step {step}");
        assert_eq!(spin.to_array().map(|part| (part + 0.0).to_bits()), SPINS[step % 2], "step {step}");
        assert_eq!((velocity, position), (Vec3::ZERO, there));
    }
    scene.step();
    assert_eq!(scene.bodies[own].spin, Vec3::ZERO);
}

#[test]
fn a_script_that_sets_the_speed_of_a_held_body_brings_its_object_back() {
    let mut scene = floor();
    let own = crate_at(&mut scene, 0.0, 0.5);
    run(&mut scene, 1);
    scene.set_kinematic(own, true);
    let shown = scene.local_of(own, &at(0.0, 0.75));
    scene.stored_places.insert(own, shown);
    let height = |scene: &Scene| scene.place_of_the_object(own).position.y;
    run(&mut scene, 2);
    assert_eq!(height(&scene), 0.75, "it sleeps, so its object stays where it was shown last");
    scene.slow_down(own, 0.0);
    run(&mut scene, 1);
    assert!((height(&scene) - scene.bodies[own].pose().position.y).abs() < 1e-5);
}

#[test]
fn a_sleeping_body_that_a_script_wakes_takes_its_object_along_in_the_next_step() {
    let mut scene = floor();
    let own = crate_at(&mut scene, 0.0, 0.5);
    while !scene.bodies[own].sleep.asleep {
        run(&mut scene, 1);
    }
    let shown = scene.local_of(own, &at(0.0, 0.75));
    scene.stored_places.insert(own, shown);
    scene.bodies[own].sleep.disturb();
    run(&mut scene, 1);
    assert_eq!(scene.place_of_the_object(own).position, scene.bodies[own].pose().position);
}

#[test]
fn a_trigger_stops_nothing_and_no_ray_finds_it() {
    let mut scene = floor();
    let form = Form::Box { half: HALF };
    let place = at(0.0, 2.0);
    scene.add_shape(Shape {
        body: None,
        layer: 0,
        place,
        form,
        surface: SURFACE,
        is_trigger: true,
        hears_lasting_touches: true,
    });
    let body = crate_at(&mut scene, 0.0, 4.0);
    assert!(scene.nearest_on_a_ray(vec3(3.0, 2.0, 0.0), vec3(-1.0, 0.0, 0.0), 9.0, |_| true).is_none());
    run(&mut scene, 90);
    assert!((height(&scene, body) - 0.5).abs() < 0.05);
}

#[test]
fn a_shape_that_leaves_its_layer_and_comes_back_before_a_step_touches_once() {
    let mut scene = floor();
    let body = crate_at(&mut scene, 0.0, 0.5);
    scene.layers_met[1] = 0;
    run(&mut scene, 2);
    let own = scene.shapes_of(body)[0];
    for layer in [1, 0, 1, 0] {
        scene.set_layer(own, layer);
    }
    run(&mut scene, 1);
    assert_eq!(scene.touches().len(), 1);
    assert!((height(&scene, body) - 0.5).abs() < 0.05);
}

#[test]
fn a_body_that_is_weighed_all_the_time_slips_where_another_holds_on() {
    let slides = |is_weighed: bool| {
        let mut scene = floor();
        let body = crate_at(&mut scene, 0.0, 0.5);
        let balance = Balance::of(20.0, [(&Form::Box { half: HALF }, Transform::IDENTITY)]);
        run(&mut scene, 10);
        let start = scene.bodies[body].pose().position.x;
        for _ in 0..120 {
            if is_weighed {
                let place = scene.bodies[body].pose();
                scene.weigh(body, &balance, &place);
            }
            scene.bodies[body].shove(vec3(60.0, 0.0, 0.0), Push::Force);
            scene.step();
        }
        scene.bodies[body].pose().position.x - start
    };
    let [held, slipped] = [slides(false), slides(true)];
    assert!(held.abs() * 2.0 < slipped, "{held} {slipped}");
}

#[test]
fn a_cast_meets_new_shapes_in_the_order_of_the_game_before_and_after_a_gun_is_thrown() {
    const LIES_AT_X: [f32; 5] = [37.0, 26.0, 64.0, 32.0, 51.0];
    const RECORDED_BEFORE_THE_THROW: [[f32; 4]; 3] =
        [[26.0, 37.0, 64.0, 32.0], [64.0, 26.0, 37.0, 32.0], [37.0, 64.0, 26.0, 32.0]];
    const STEPS_UNTIL_THE_GUN_IN_THE_HAND_LEFT_THE_LIST: usize = 3;
    const RECORDED_AFTER_THE_THROW: [[f32; 5]; 5] = [
        [37.0, 64.0, 26.0, 32.0, 51.0],
        [32.0, 37.0, 64.0, 26.0, 51.0],
        [26.0, 32.0, 37.0, 64.0, 51.0],
        [64.0, 26.0, 32.0, 37.0, 51.0],
        [37.0, 64.0, 26.0, 32.0, 51.0],
    ];
    let mut scene = Scene::new(Settings { gravity: Vec3::ZERO, ..Settings::default() });
    scene.add_shapes_elsewhere(400);
    (0..2).for_each(|_| scene.index_after_a_step());
    let locked = Locks { movement: [true, false, false], ..Locks::default() };
    let gun_in_the_hand = crate_at(&mut scene, 0.0, 50.0);
    let shape_in_the_hand = scene.shapes.len() - 1;
    for x in &LIES_AT_X[..4] {
        let gun = crate_at(&mut scene, *x, 0.0);
        scene.bodies[gun].locks = locked;
    }
    let met = |scene: &mut Scene| {
        let along = Cast { from: Vec3::ZERO, along: vec3(1.0, 0.0, 0.0), reach: 100.0, radius: 0.0 };
        let hits = scene.all_in_the_way(&along, |_| true);
        hits.iter().map(|(_, hit)| (hit.point.x + HALF.x).round()).collect::<Vec<_>>()
    };
    met(&mut scene);
    for _ in 0..STEPS_UNTIL_THE_GUN_IN_THE_HAND_LEFT_THE_LIST {
        scene.step();
        met(&mut scene);
    }
    scene.remove_shape(shape_in_the_hand);
    assert_eq!(met(&mut scene), RECORDED_BEFORE_THE_THROW[0]);
    for recorded in &RECORDED_BEFORE_THE_THROW[1..] {
        scene.step();
        assert_eq!(met(&mut scene), recorded);
    }
    let thrown = crate_at(&mut scene, LIES_AT_X[4], 0.0);
    scene.bodies[thrown].locks = locked;
    scene.remove(gun_in_the_hand);
    assert_eq!(met(&mut scene), RECORDED_AFTER_THE_THROW[0]);
    for recorded in &RECORDED_AFTER_THE_THROW[1..] {
        scene.step();
        assert_eq!(met(&mut scene), recorded);
    }
}

#[test]
fn new_still_shapes_are_met_in_the_order_they_came_until_a_script_writes_a_place() {
    const STANDS_AT_X: [f32; 4] = [37.0, 26.0, 64.0, 32.0];
    const STOOD_BEFORE_AT_X: f32 = 51.0;
    let mut scene = Scene::new(Settings::default());
    let stand = |scene: &mut Scene, x: f32| {
        let form = Form::Box { half: HALF };
        scene.add_shape(Shape {
            body: None,
            layer: 0,
            place: at(x, 0.0),
            form,
            surface: SURFACE,
            is_trigger: false,
            hears_lasting_touches: true,
        })
    };
    let met = |scene: &mut Scene| {
        let along = Cast { from: Vec3::ZERO, along: vec3(1.0, 0.0, 0.0), reach: 100.0, radius: 0.0 };
        let hits = scene.all_in_the_way(&along, |_| true);
        hits.iter().map(|(_, hit)| (hit.point.x + HALF.x).round()).collect::<Vec<_>>()
    };
    stand(&mut scene, STOOD_BEFORE_AT_X);
    assert_eq!(met(&mut scene), [STOOD_BEFORE_AT_X]);
    let shapes = STANDS_AT_X.map(|x| stand(&mut scene, x));
    assert_eq!(met(&mut scene), [37.0, 26.0, 64.0, 32.0, 51.0]);
    scene.shape_was_placed(shapes[0]);
    assert_eq!(met(&mut scene), [32.0, 26.0, 64.0, 37.0, 51.0]);
}

#[test]
fn a_hit_on_a_part_of_a_body_tells_the_layer_of_the_body() {
    const HOLLOW: u8 = 20;
    let mut scene = floor();
    let body = crate_at(&mut scene, 0.0, 3.0);
    let shape = scene.shapes_of(body)[0];
    scene.shapes[shape].layer = HOLLOW;
    scene.bodies[body].layer = 8;
    assert_eq!(scene.layer_of_the_object_hit(shape), 8);
    let ground = scene.shapes.iter().position(|shape| shape.body.is_none()).expect("the ground");
    scene.shapes[ground].layer = HOLLOW;
    assert_eq!(scene.layer_of_the_object_hit(ground), HOLLOW);
}

#[test]
fn a_held_body_pushes_with_its_own_speed() {
    let mut scene = Scene::new(Settings::default());
    let [low, high] = [0.5, 1.5].map(|y| crate_at(&mut scene, 0.0, y));
    scene.set_kinematic(low, true);
    run(&mut scene, 10);
    scene.lead_to(low, &at(0.0, 0.51));
    scene.step();
    let (speed, wanted) = (scene.bodies[high].velocity.y, 0.01 / scene.settings.step_seconds);
    assert!((speed - wanted).abs() < 0.05, "{speed} for {wanted}");
}

#[test]
fn what_is_led_with_locked_axes_gives_no_grip() {
    let slides = |is_locked: bool| {
        let mut scene = Scene::new(Settings::default());
        let [low, high] = [0.5, 1.5].map(|y| crate_at(&mut scene, 0.0, y));
        scene.set_kinematic(low, true);
        scene.bodies[low].locks.rotation = [is_locked; 3];
        for _ in 0..60 {
            scene.lead_to(low, &at(0.0, 0.5));
            scene.bodies[high].shove(vec3(20.0, 0.0, 0.0), Push::Force);
            scene.step();
        }
        scene.bodies[high].pose().position.x
    };
    let [free, locked] = [false, true].map(slides);
    assert!(free.abs() < locked.abs() / 2.0, "{free} {locked}");
}

#[test]
fn a_held_body_without_a_new_target_pushes_no_more() {
    let mut scene = Scene::new(Settings::default());
    let low = crate_at(&mut scene, 0.0, 0.5);
    scene.set_kinematic(low, true);
    let speeds = [Some(0.6), None].map(|height| {
        if let Some(height) = height {
            scene.lead_to(low, &at(0.0, height));
        }
        scene.step();
        scene.bodies[low].velocity.y
    });
    assert!(speeds[0] > 4.0 && speeds[1] == 0.0, "{speeds:?}");
}

#[test]
fn a_held_body_that_was_led_is_left_alone_in_the_next_step() {
    let off_center = Balance::of(20.0, [(&Form::Box { half: HALF }, at(0.3, 0.2))]);
    for sixteenths in 1_u8..16 {
        let (sin, cos) = (f32::from(sixteenths) * std::f32::consts::PI / 16.0).sin_cos();
        let (turned, up) = (Quat { x: sin * 0.6, y: sin * 0.8, z: 0.0, w: cos }, vec3(0.0, -4.5, 7.3));
        let mut scene = Scene::new(Settings::default());
        let wheel = crate_at(&mut scene, 0.0, 0.0);
        scene.bodies[wheel].set_balance(&off_center);
        scene.bodies[wheel].locks.movement = [true, false, false];
        scene.place(wheel, &Transform { position: up, rotation: pose_rotation(turned) });
        scene.set_kinematic(wheel, true);
        scene.lead(wheel, up * 1.37);
        let places = [(); 2].map(|()| {
            run(&mut scene, 1);
            scene.bodies[wheel].pose()
        });
        assert_eq!(places[0], places[1], "{sixteenths}");
    }
}

#[test]
fn a_held_body_stays_on_its_locked_axes_when_it_is_led() {
    let mut scene = Scene::new(Settings::default());
    let own = crate_at(&mut scene, 0.0, 0.5);
    scene.bodies[own].locks.movement = [true, false, false];
    scene.set_kinematic(own, true);
    scene.lead_to(own, &at(0.25, 0.75));
    scene.step();
    assert_eq!(scene.bodies[own].pose().position, vec3(0.0, 0.75, 0.0));
}

#[test]
fn a_touch_that_is_only_found_while_its_bodies_wake_pushes_from_the_next_step_on() {
    let mut scene = floor();
    let [hit, beside] = [0.0, 3.0].map(|x| crate_at(&mut scene, x, 0.5));
    let turned = Quat { x: 0.0, y: 0.382_683_43, z: 0.0, w: 0.923_879_5 };
    scene.place(beside, &Transform { position: vec3(1.0, 0.5, 1.0), rotation: turned });
    while !scene.bodies[beside].sleep.asleep {
        run(&mut scene, 1);
    }
    run(&mut scene, 1);
    let shape = scene.shapes_of(hit)[0];
    scene.resize_shape(shape, Form::Box { half: HALF * 1.32 });
    crate_at(&mut scene, 0.0, 1.65);
    let pushed = [(); 2].map(|()| {
        run(&mut scene, 1);
        scene.bodies[beside].velocity.x > 0.0
    });
    assert_eq!(pushed, [false, true]);
}
