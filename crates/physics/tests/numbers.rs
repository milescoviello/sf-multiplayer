mod crates;

use std::collections::BTreeSet;

use crates::{HALF, SURFACE, at, box_of, crate_at, floor, height, run};
use sf_physics::math::{Transform, vec3};
use sf_physics::{BodyId, Form, Scene, Settings, Shape, Zone};

#[test]
fn a_new_crate_takes_the_number_of_a_removed_one_and_lands() {
    let mut scene = floor();
    let [first, second] = [0.0, 3.0].map(|x| crate_at(&mut scene, x, 0.5));
    run(&mut scene, 10);
    scene.remove(first);
    run(&mut scene, 1);
    let new = crate_at(&mut scene, 6.0, 2.0);
    assert_eq!(new, first);
    let mut landed = BTreeSet::new();
    for _ in 0..90 {
        run(&mut scene, 1);
        let shapes = scene.touches().iter().flat_map(|touched| [touched.shapes.0, touched.shapes.1]);
        landed.extend(shapes.filter_map(|shape| scene.shapes[shape].body));
    }
    assert_eq!(landed, [second, new].into());
    assert!([second, new].iter().all(|body| (height(&scene, *body) - 0.5).abs() < 0.02));
}

#[test]
fn numbers_of_shapes_that_left_together_come_back_highest_first() {
    let mut scene = floor();
    let bodies: Vec<BodyId> = (0..4_u8).map(|place| crate_at(&mut scene, f32::from(place) * 3.0, 5.0)).collect();
    run(&mut scene, 1);
    for left in [2, 0, 3, 1] {
        scene.remove(bodies[left]);
    }
    run(&mut scene, 1);
    let form = || Form::Box { half: HALF };
    let mut again = || {
        scene.add_shape(Shape {
            body: None,
            layer: 0,
            place: at(0.0, 9.0),
            form: form(),
            surface: SURFACE,
            is_trigger: false,
            hears_lasting_touches: true,
        })
    };
    assert_eq!([again(), again(), again(), again(), again()], [4, 3, 2, 1, 5]);
}

fn add_a_foot(scene: &mut Scene, body: BodyId, x: f32) -> usize {
    let form = Form::Box { half: vec3(0.1, 0.5, 0.1) };
    let place = at(x, 0.0);
    scene.add_shape(Shape {
        body: Some(body),
        layer: 0,
        place,
        form,
        surface: SURFACE,
        is_trigger: false,
        hears_lasting_touches: true,
    })
}

#[test]
fn a_shape_that_goes_before_the_step_gives_its_number_back_at_once() {
    let mut scene = floor();
    let body = crate_at(&mut scene, 0.0, 1.0);
    let [passing, lasting] = [0.0, 0.2].map(|x| add_a_foot(&mut scene, body, x));
    scene.remove_shape(passing);
    assert_eq!(add_a_foot(&mut scene, body, 0.0), passing);
    run(&mut scene, 1);
    scene.remove_shape(lasting);
    assert!(add_a_foot(&mut scene, body, 0.4) > lasting);
    run(&mut scene, 1);
    assert_eq!(add_a_foot(&mut scene, body, 0.2), lasting);
}

#[test]
fn shapes_go_by_the_order_they_were_made_in_also_when_they_take_old_numbers() {
    let mut scene = floor();
    let gone = crate_at(&mut scene, 0.0, 9.0);
    add_a_foot(&mut scene, gone, 0.4);
    scene.remove(gone);
    run(&mut scene, 1);
    let own = crate_at(&mut scene, 0.0, 9.0);
    let foot = add_a_foot(&mut scene, own, 0.4);
    let shapes = scene.shapes_of(own);
    assert!(shapes[1] == foot && shapes[0] > foot, "{shapes:?}");
    let zone = Zone { body: None, place: at(0.0, 9.0), half: vec3(9.0, 1.0, 1.0), layer: 0 };
    assert_eq!(scene.shapes_inside(&zone), shapes);
}

#[test]
fn all_that_two_bodies_share_is_told_at_once() {
    let mut scene = floor();
    let [one, other] = [-2.0, 2.0].map(|x| crate_at(&mut scene, x, 0.5));
    for x in [-0.4, 0.4] {
        for body in [one, other] {
            add_a_foot(&mut scene, body, x);
        }
    }
    run(&mut scene, 2);
    let mut told: Vec<Option<BodyId>> = scene.touches().iter().map(|own| scene.shapes[own.shapes.0].body).collect();
    assert_eq!(told.len(), 6);
    told.dedup();
    assert_eq!(told.len(), 2, "{told:?}");
}

#[test]
fn a_pair_starts_with_the_older_body_whichever_shape_came_first() {
    let mut scene = floor();
    let [older, newer] = [crate_at(&mut scene, 0.0, 5.0), crate_at(&mut scene, 0.6, 5.6)];
    let own = scene.shapes.iter().position(|shape| shape.body == Some(older)).expect("a crate");
    let shape = scene.shapes[own].clone();
    scene.remove_shape(own);
    run(&mut scene, 1);
    scene.add_shape(Shape { layer: 1, ..shape.clone() });
    scene.add_shape(shape);
    run(&mut scene, 1);
    let owners = |shape: usize| scene.shapes[shape].body;
    let pairs: Vec<_> = scene.touches().iter().map(|touch| [owners(touch.shapes.0), owners(touch.shapes.1)]).collect();
    assert!(!pairs.is_empty() && pairs.iter().all(|pair| *pair == [Some(older), Some(newer)]), "{pairs:?}");
}

#[test]
fn the_highest_number_is_counted_back_and_not_kept_as_a_free_one() {
    let mut scene = Scene::new(Settings::default());
    let [highest, _stays, lowest] = [(); 3].map(|()| scene.add_a_passing_body());
    let number = lowest.number;
    for body in [lowest, highest] {
        scene.remove_a_passing_body(body);
    }
    run(&mut scene, 1);
    assert_eq!([(); 2].map(|()| scene.add_a_passing_body().number), [number, number - 1]);
}

#[test]
fn a_pair_starts_with_the_body_whose_number_is_higher_also_when_both_come_back() {
    let mut scene = Scene::new(Settings::default());
    let [one, other, _stays_in_use] = [(); 3].map(|()| scene.add_a_passing_body());
    for body in [one, other] {
        scene.remove_a_passing_body(body);
    }
    run(&mut scene, 1);
    let starts_with_the_lower_crate = |scene: &mut Scene| {
        let [lower, upper] = [0.0, 0.99].map(|y| crate_at(scene, 0.0, y));
        run(scene, 1);
        let first = scene.shapes[scene.touches()[0].shapes.0].body;
        scene.remove(lower);
        scene.remove(upper);
        run(scene, 1);
        first == Some(lower)
    };
    assert_eq!([(); 3].map(|()| starts_with_the_lower_crate(&mut scene)), [true, false, true]);
}

#[test]
fn counted_from_zero_the_body_made_last_has_the_highest_number() {
    let mut scene = Scene::new(Settings::default());
    scene.number_from_zero();
    let [_, upper] = [0.0, 0.99].map(|y| crate_at(&mut scene, 0.0, y));
    run(&mut scene, 1);
    assert_eq!(scene.shapes[scene.touches()[0].shapes.0].body, Some(upper));
}

#[test]
fn bodies_elsewhere_keep_a_number_each_and_give_that_of_their_collider_back() {
    let mut scene = Scene::new(Settings::default());
    scene.number_from_zero();
    scene.count_bodies_elsewhere(2);
    scene.number_the_bodies_elsewhere();
    let before = scene.add_a_passing_body().number;
    run(&mut scene, 1);
    assert_eq!(before, 4);
    assert_eq!([(); 3].map(|()| scene.add_a_passing_body().number), [2, 0, 5]);
}

#[test]
fn pairs_get_their_numbers_in_the_order_in_which_layers_and_bodies_were_written() {
    let order_after = |before: Option<usize>, after: Option<usize>| {
        let mut scene = Scene::new(Settings::default());
        let tower = [0.0, 1.0, 2.0].map(|y| crate_at(&mut scene, 0.0, y));
        for body in tower {
            scene.set_kinematic(body, true);
        }
        run(&mut scene, 2);
        if let Some(shape) = before {
            scene.set_layer(shape, 0);
        }
        for body in tower {
            scene.set_kinematic(body, false);
        }
        if let Some(shape) = after {
            scene.set_layer(shape, 0);
        }
        scene.step();
        scene.touches().iter().map(|touch| touch.shapes.0.max(touch.shapes.1)).collect::<Vec<_>>()
    };
    assert_eq!(
        [(None, None), (Some(2), None), (None, Some(2))].map(|(a, b)| order_after(a, b)),
        [[1, 2], [2, 1], [1, 2]]
    );
}

#[test]
fn a_pair_that_a_new_layer_ends_gives_its_number_to_the_next_in_the_list() {
    const WITH_THE_MIDDLE: u8 = 1;
    const WITH_THE_OTHERS: u8 = 2;
    let mut scene = Scene::new(Settings::default());
    let blocks = [0.0, 2.0, 4.0].map(|x| box_of(&mut scene, None, at(x, -0.5), HALF));
    let [left, middle, right] = blocks;
    scene.set_layer(middle, 3);
    scene.layers_met[0] = 1 << WITH_THE_OTHERS;
    scene.layers_met[usize::from(WITH_THE_MIDDLE)] = 1 << 3;
    scene.layers_met[usize::from(WITH_THE_OTHERS)] = 1;
    scene.layers_met[3] = 1 << WITH_THE_MIDDLE;
    let long = crate_at(&mut scene, 2.0, 0.5);
    let plank = box_of(&mut scene, Some(long), Transform::IDENTITY, vec3(3.0, 0.5, 0.5));
    scene.remove_shape(scene.shapes_of(long)[0]);
    scene.set_layer(plank, WITH_THE_MIDDLE);
    run(&mut scene, 2);
    assert_eq!(who_touches(&scene), [middle]);
    scene.set_layer(plank, WITH_THE_OTHERS);
    run(&mut scene, 1);
    assert_eq!(who_touches(&scene), [right, left]);
}

#[test]
fn what_falls_asleep_gives_its_numbers_to_what_wakes_in_the_same_step() {
    let mut scene = floor();
    let sleeper = crate_at(&mut scene, 9.0, 0.5);
    let tower = [0.5, 1.5].map(|y| crate_at(&mut scene, 0.0, y));
    while !scene.bodies[tower[0]].sleep.asleep {
        scene.bodies[sleeper].sleep.disturb();
        run(&mut scene, 1);
    }
    let mut before = scene.clone();
    while !scene.bodies[sleeper].sleep.asleep {
        before = scene.clone();
        run(&mut scene, 1);
    }
    let order_after = |mut scene: Scene| {
        crate_at(&mut scene, 0.0, 2.5);
        scene.step();
        let upper = scene.touches().iter().map(|touch| touch.shapes.0.max(touch.shapes.1));
        upper.filter(|shape| [2, 3].contains(shape)).collect::<Vec<_>>()
    };
    assert_eq!([order_after(before), order_after(scene)], [[3, 2], [3, 2]]);
}

#[test]
fn a_new_touch_fills_the_gap_of_one_that_ends_before_the_next_step_looks_for_contacts() {
    let mut scene = floor();
    let [gone, stays] = [-4.0, 0.0].map(|x| crate_at(&mut scene, x, 0.5));
    run(&mut scene, 2);
    let new = crate_at(&mut scene, 4.0, 0.5);
    run(&mut scene, 1);
    scene.place(gone, &at(-4.0, 5.0));
    run(&mut scene, 1);
    let told: Vec<_> = scene.touches().iter().filter_map(|touch| scene.shapes[touch.shapes.0].body).collect();
    assert_eq!(told, [new, stays]);
}

fn told_first_of_crates_at(scene: &mut Scene, places: &[f32]) -> Vec<usize> {
    let own: Vec<_> = places.iter().map(|x| crate_at(scene, *x, 0.5)).collect();
    scene.step();
    let told = scene.touches().iter().filter_map(|touch| scene.shapes[touch.shapes.0].body);
    told.filter_map(|body| own.iter().position(|one| *one == body)).collect()
}

#[test]
fn two_that_fall_asleep_together_give_their_numbers_back_from_the_last() {
    let mut scene = floor();
    let own = [0.0, 1.0].map(|x| crate_at(&mut scene, x, 0.5));
    while !scene.bodies[own[0]].sleep.asleep {
        run(&mut scene, 1);
    }
    assert!(scene.bodies[own[1]].sleep.asleep);
    assert_eq!(told_first_of_crates_at(&mut scene, &[-9.0, -6.0, 6.0]), [0, 2, 1]);
}

#[test]
fn a_body_with_continuous_collision_gives_its_numbers_back_in_the_next_step() {
    let told_first = |is_continuous: bool| {
        let mut scene = floor();
        let [gone, own] = [-2.0, 2.0].map(|x| crate_at(&mut scene, x, 0.5));
        if is_continuous {
            scene.collide_continuously(own);
        }
        run(&mut scene, 1);
        scene.remove(gone);
        scene.bodies[own].velocity = vec3(0.0, 20.0, 0.0);
        run(&mut scene, 1);
        told_first_of_crates_at(&mut scene, &[-6.0, 6.0])
    };
    assert_eq!([told_first(false), told_first(true)], [[1, 0], [0, 1]]);
}

#[test]
fn what_is_shared_with_a_held_body_that_is_awake_keeps_its_number_until_the_next_step() {
    let order_after = |is_led: bool| {
        let mut scene = floor();
        let below = crate_at(&mut scene, 9.0, 0.5);
        scene.set_kinematic(below, true);
        let taken = [crate_at(&mut scene, 9.0, 1.5), crate_at(&mut scene, -9.0, 0.5)];
        run(&mut scene, 3);
        if is_led {
            scene.lead(below, vec3(9.0, 0.5, 0.0));
            run(&mut scene, 1);
        }
        for body in taken {
            scene.set_kinematic(body, true);
        }
        let new = [-3.0, 3.0].map(|x| crate_at(&mut scene, x, 0.5));
        run(&mut scene, 1);
        let upper = scene.touches().iter().map(|touch| touch.shapes.0.max(touch.shapes.1));
        upper.map(|shape| new.iter().position(|body| scene.shapes[shape].body == Some(*body))).collect::<Vec<_>>()
    };
    assert_eq!([true, false].map(order_after), [vec![Some(1), Some(0)], vec![Some(0), Some(1)]]);
}

fn who_touches(scene: &Scene) -> Vec<usize> {
    scene.touches().iter().map(|touch| touch.shapes.0.min(touch.shapes.1)).collect()
}

#[test]
fn who_is_woken_first_gets_the_first_numbers() {
    let touched_after = |turns: [usize; 2]| {
        let mut scene = Scene::new(Settings::default());
        let crates = [0.0, 5.0].map(|x| {
            box_of(&mut scene, None, at(x, -0.5), HALF);
            crate_at(&mut scene, x, 0.5)
        });
        while !crates.iter().all(|body| scene.bodies[*body].sleep.asleep) {
            scene.step();
        }
        scene.step();
        for turn in turns {
            scene.bodies[crates[turn]].sleep.disturb();
        }
        scene.step();
        who_touches(&scene)
    };
    assert_eq!([touched_after([0, 1]), touched_after([1, 0])], [[0, 2], [2, 0]]);
}

#[test]
fn who_wakes_before_something_goes_takes_no_number_of_what_goes() {
    let mut scene = Scene::new(Settings::default());
    let [(_, first), (_, second), (block, restless)] = [0.0, 5.0, 10.0].map(|x| {
        let block = box_of(&mut scene, None, at(x, -0.5), HALF);
        (block, crate_at(&mut scene, x, 0.5))
    });
    while ![first, second].iter().all(|body| scene.bodies[*body].sleep.asleep) {
        scene.bodies[restless].sleep.disturb();
        scene.step();
    }
    scene.step();
    let touched_after = |order: [Option<BodyId>; 3]| {
        let mut scene = scene.clone();
        for woken in order {
            match woken {
                Some(body) => scene.bodies[body].sleep.disturb(),
                None => scene.remove_shape(block),
            }
        }
        scene.step();
        who_touches(&scene)
    };
    let [between, before] = [[Some(first), None, Some(second)], [None, Some(first), Some(second)]].map(touched_after);
    assert!(between.len() == 2 && between != before, "{between:?} {before:?}");
}

#[test]
fn what_is_filtered_last_takes_the_turn_of_what_ends_before() {
    let mut scene = Scene::new(Settings::default());
    let blocks = [0.0, 2.0, 4.0, 6.0].map(|x| box_of(&mut scene, None, at(x, -0.5), HALF));
    let long = crate_at(&mut scene, 3.0, 0.5);
    let middle = scene.shapes_of(long)[0];
    scene.remove_shape(middle);
    box_of(&mut scene, Some(long), Transform::IDENTITY, vec3(4.0, 0.5, 0.5));
    scene.set_kinematic(long, true);
    run(&mut scene, 2);
    let order_without = |gone: Option<usize>| {
        let mut scene = scene.clone();
        scene.set_kinematic(long, false);
        if let Some(gone) = gone {
            scene.remove_shape(blocks[gone]);
        }
        scene.step();
        who_touches(&scene)
    };
    let all = order_without(None);
    let gone = blocks.iter().position(|block| *block == all[0]);
    assert_eq!(order_without(gone), [all[3], all[1], all[2]]);
}

#[test]
fn pairs_begin_in_the_order_of_their_list_when_a_shape_comes_to_their_layer() {
    let mut scene = Scene::new(Settings::default());
    scene.layers_met[1] = 0;
    let blocks = [0.0, 2.0, 4.0, 6.0].map(|x| box_of(&mut scene, None, at(x, -0.5), HALF));
    let long = crate_at(&mut scene, 3.0, 0.5);
    let middle = scene.shapes_of(long)[0];
    scene.remove_shape(middle);
    let long = box_of(&mut scene, Some(long), Transform::IDENTITY, vec3(4.0, 0.5, 0.5));
    scene.set_layer(long, 1);
    run(&mut scene, 1);
    scene.remove_shape(blocks[0]);
    scene.set_layer(long, 0);
    run(&mut scene, 1);
    assert_eq!(who_touches(&scene), [3, 1, 2]);
}

#[test]
fn pairs_end_in_the_order_of_their_list_when_a_shape_leaves_its_layer() {
    let mut scene = Scene::new(Settings::default());
    scene.layers_met[1] = 0;
    let blocks = [0.0, 2.0, 4.0, 6.0].map(|x| box_of(&mut scene, None, at(x, -0.5), HALF));
    let long = crate_at(&mut scene, 3.0, 0.5);
    let middle = scene.shapes_of(long)[0];
    scene.remove_shape(middle);
    let long = box_of(&mut scene, Some(long), Transform::IDENTITY, vec3(4.0, 0.5, 0.5));
    run(&mut scene, 2);
    scene.remove_shape(blocks[0]);
    for layer in [1, 0] {
        scene.set_layer(long, layer);
        run(&mut scene, 1);
    }
    assert_eq!(who_touches(&scene), [3, 1, 2]);
}
