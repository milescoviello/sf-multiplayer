#![allow(clippy::float_cmp)]

use std::sync::Arc;

use sf_characters::puppet::{GUN, SWORD, ground, puppet};
use sf_characters::{
    BowHandler, Brawl, Clips, Damage, EndOfTheRound, Event, FightingState, HealthHandler, Input, Leftover, Limb,
    Moment, OneShot, Piece, Report, Thing, Toss, Zone,
};
use sf_maps::draw::ShakingCamera;
use sf_maps::{Body, Hazard, Makes, Node, Part, PhysicsSettings, UnityRandom};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_stage::Stage;

const FRAME: Moment = Moment { seconds: 1.0 / 60.0, real_seconds: 1.0 / 60.0 };
const RIGHT: [f32; 2] = [1.0, 0.0];
const LEFT: [f32; 2] = [-1.0, 0.0];
const RIGHT_AND_UP: Vec3 = vec3(0.0, 2.0, -3.0);

struct Arena {
    stage: Stage,
    brawl: Brawl,
    inputs: Vec<Input>,
}

impl Arena {
    fn new(places: &[f32]) -> Self {
        let mut stage = Stage::new(&PhysicsSettings::default());
        stage.add(&ground([0.0, 0.0, 0.0], [10.0, 1.0, 60.0]), None);
        let mut brawl = Brawl::new(puppet());
        for along in places {
            brawl.join(&mut stage, vec3(0.0, 1.0, *along));
        }
        let mut arena = Self { stage, brawl, inputs: vec![Input::default(); places.len()] };
        arena.play(60);
        arena.events(0);
        arena
    }

    fn play(&mut self, frames: usize) {
        for _ in 0..frames {
            self.brawl.step(&mut self.stage);
            for (fighter, input) in self.brawl.fighters.iter_mut().zip(&mut self.inputs) {
                fighter.input = *input;
                (input.jump_pressed, input.punch_pressed) = (false, false);
            }
            self.brawl.every_frame(&mut self.stage, FRAME);
        }
    }

    fn hurt(&mut self, fighter: usize, damage: f32) -> bool {
        HealthHandler::take_damage(&mut self.brawl, &mut self.stage, fighter, Damage::by_nobody(damage))
    }

    fn place(&self, fighter: usize, limb: Limb) -> Vec3 {
        self.stage.scene.bodies[self.brawl.fighters[fighter].bodies[limb as usize]].pose().position
    }

    fn events(&mut self, fighter: usize) -> Vec<Event> {
        let mut events = std::mem::take(&mut self.brawl.fighters[fighter].events);
        events.retain(|event| !matches!(event, Event::Stamped(_) | Event::PlayedOneShot(_)));
        events
    }

    fn heard(&mut self, fighter: usize) -> Vec<(Clips, f32)> {
        let events = std::mem::take(&mut self.brawl.fighters[fighter].events).into_iter();
        let shots = events.filter_map(|event| match event {
            Event::PlayedOneShot(OneShot { clips, volume, .. }) => Some((clips, volume)),
            _ => None,
        });
        shots.collect()
    }
}

#[test]
fn a_fighter_stands_and_walks_to_both_sides() {
    let mut arena = Arena::new(&[0.0]);
    assert!(arena.brawl.fighters[0].info.is_grounded);
    assert!(arena.place(0, Limb::Head).y > 1.6, "it lies down: {:?}", arena.place(0, Limb::Head));
    for (way, toward) in [(RIGHT, -1.0), (LEFT, 1.0)] {
        let from = arena.place(0, Limb::Hip).z;
        arena.inputs[0].movement = way;
        arena.play(60);
        assert!((arena.place(0, Limb::Hip).z - from) * toward > 2.0, "{way:?} went to {:?}", arena.place(0, Limb::Hip));
    }
    assert_eq!(arena.place(0, Limb::Hip).x, 0.0);
}

#[test]
fn a_held_hip_that_is_put_back_into_its_plane_forgets_where_it_was_led() {
    let mut arena = Arena::new(&[0.0]);
    let hip = arena.brawl.fighters[0].bodies[Limb::Hip as usize];
    let scene = &mut arena.stage.scene;
    scene.bodies[hip].is_kinematic = true;
    let Transform { position, rotation } = scene.bodies[hip].pose();
    let aside = position + vec3(0.5, 0.0, 0.0);
    scene.bodies[hip].set_pose(&Transform { position: aside, rotation });
    scene.lead(hip, aside);
    arena.brawl.every_frame(&mut arena.stage, FRAME);
    arena.brawl.step(&mut arena.stage);
    assert_eq!(arena.place(0, Limb::Hip).x, 0.0);
}

#[test]
fn a_jump_leaves_the_ground_once() {
    let mut arena = Arena::new(&[0.0]);
    let from = arena.place(0, Limb::Hip).y;
    arena.inputs[0].jump_pressed = true;
    arena.play(10);
    assert!(arena.place(0, Limb::Hip).y > from + 1.0);
    arena.inputs[0].jump_pressed = true;
    arena.play(1);
    assert_eq!(arena.events(0), [Event::Jumped { off_a_wall: false }]);
    arena.play(120);
    assert!(matches!(arena.events(0)[..], [Event::Landed(_)]));
}

fn face_to_face() -> Arena {
    let mut arena = Arena::new(&[0.55, -0.55]);
    (arena.inputs[0].aim, arena.inputs[1].aim) = (RIGHT, LEFT);
    arena
}

#[test]
fn a_punch_hurts() {
    let mut arena = face_to_face();
    arena.inputs[0].punch_pressed = true;
    arena.play(30);
    assert_eq!(arena.brawl.fighters[1].health_handler.health, 77.5);
    assert_eq!([0, 1].map(|player| arena.brawl.fighters[player].stats.punches_landed), [1, 0]);
    let events = arena.events(0);
    let [Event::Swung(Piece::Limb(Limb::RightHand)), ref pushes @ ..] = events[..] else {
        panic!("{events:?}");
    };
    let targets = pushes.iter().map(|push| match push {
        Event::Pushed { fighter, limb, force, .. } => (*fighter, *limb == Limb::Torso, force.z),
        other => panic!("{other:?}"),
    });
    assert_eq!(targets.collect::<Vec<_>>(), [(1, false, -1500.0), (1, true, -3000.0), (0, true, -1500.0)]);
}

#[test]
fn a_step_is_heard_a_tenth_of_a_second_later_and_only_from_who_is_moved_here() {
    let steps = |has_control: bool| {
        let mut arena = Arena::new(&[0.0]);
        arena.brawl.fighters[0].controller.has_control = has_control;
        arena.inputs[0].movement = RIGHT;
        let mut last = arena.brawl.fighters[0].info.left_side_forward;
        let (mut stepped, mut heard) = (vec![], vec![]);
        for frame in 0..60 {
            arena.play(1);
            let now = arena.brawl.fighters[0].info.left_side_forward;
            stepped.extend((now != std::mem::replace(&mut last, now)).then_some(frame));
            heard.extend(arena.heard(0).contains(&(Clips::Steps, 0.2)).then_some(frame));
        }
        (stepped, heard)
    };
    let (stepped, heard) = steps(true);
    assert_ne!(heard, [] as [i32; 0]);
    assert!(heard.iter().zip(&stepped).all(|(heard, stepped)| heard - stepped == 6), "{stepped:?} {heard:?}");
    assert_eq!(steps(false).1, [] as [i32; 0]);
}

#[test]
fn a_step_is_heard_only_after_everything_has_updated() {
    let mut arena = Arena::new(&[0.0]);
    let has_stepped = |arena: &mut Arena| arena.heard(0).iter().any(|(clips, _)| *clips == Clips::Steps);
    let mut heard = [0, 0];
    for _ in 0..60 {
        arena.brawl.step(&mut arena.stage);
        arena.brawl.fighters[0].input.movement = RIGHT;
        arena.brawl.update(&mut arena.stage, FRAME);
        heard[0] += usize::from(has_stepped(&mut arena));
        arena.brawl.resume_coroutines(&mut arena.stage);
        heard[1] += usize::from(has_stepped(&mut arena));
        arena.brawl.late_update(&mut arena.stage);
        arena.brawl.end_of_frame(&mut arena.stage);
    }
    assert!(heard[0] == 0 && heard[1] > 0, "{heard:?}");
}

#[test]
fn the_weapon_of_one_player_draws_after_the_scripts_of_all_of_them() {
    let mut arena = Arena::new(&[2.0, -2.0]);
    let settings = &mut Arc::make_mut(&mut arena.brawl.anatomy.armory)[GUN].settings;
    (settings.is_energy_based, settings.seconds_of_use, settings.shake) = (true, 9.0, 1.0);
    arena.brawl.fighters[0].take(GUN);
    arena.inputs[0].punch_held = true;
    arena.play(60);
    arena.events(1);
    let mut before = arena.stage.random.clone();
    arena.inputs[1].jump_pressed = true;
    arena.play(1);
    let heard = std::mem::take(&mut arena.brawl.fighters[1].events);
    let chosen = heard.iter().find_map(|event| match event {
        Event::PlayedOneShot(OneShot { clips: Clips::Jumps, chosen, .. }) => Some(*chosen),
        _ => None,
    });
    assert_eq!(chosen, Some(before.range(0, 3) as usize));
    assert_ne!(before.state(), arena.stage.random.state(), "the weapon draws for its shaking");
}

#[test]
fn the_hit_that_ends_a_round_leaves_the_numbers_of_the_end_to_the_match() {
    let mut arena = Arena::new(&[2.0, -2.0]);
    let kill = |arena: &mut Arena, players_alive: usize, draws: usize| {
        arena.brawl.end_of_the_round = EndOfTheRound { players_alive, draws };
        let before = arena.stage.random.clone();
        arena.hurt(0, 500.0);
        let mut passed = before.clone();
        (0..100).find(|_| passed.state() == arena.stage.random.state() || passed.next_state() == 0).expect("few draws")
    };
    let of_the_death = kill(&mut arena, 3, 5);
    let mut arena = Arena::new(&[2.0, -2.0]);
    assert_eq!(kill(&mut arena, 2, 5), of_the_death + 5);
}

#[test]
fn every_sound_takes_its_numbers_from_the_one_generator_where_the_game_plays_it() {
    let mut arena = face_to_face();
    let drawn_since = |arena: &Arena, before: &UnityRandom| {
        let mut before = before.clone();
        (0..100).find(|_| before.state() == arena.stage.random.state() || before.next_state() == 0).expect("few draws")
    };
    let before = arena.stage.random.clone();
    arena.inputs[0].punch_pressed = true;
    arena.play(30);
    let fist = (Clips::Punches { weapon: None }, 1.0);
    let swing = (Clips::Swings, 0.5);
    assert_eq!(arena.heard(0), [swing, fist]);
    let of_the_wait_for_the_next_punch = 1;
    assert_eq!(drawn_since(&arena, &before), 2 + of_the_wait_for_the_next_punch);

    let before = arena.stage.random.clone();
    arena.brawl.fighters[0].take(GUN);
    arena.play(10);
    arena.inputs[0].punch_pressed = true;
    arena.play(1);
    assert_eq!(arena.heard(0), [(Clips::Draws { weapon: GUN }, 1.0), (Clips::Shots { weapon: GUN }, 1.0)]);
    let (of_the_spread, of_the_pitch_and_volume, of_the_pellet) = (2, 2, 3);
    assert_eq!(drawn_since(&arena, &before), 1 + of_the_spread + of_the_pitch_and_volume + 1 + of_the_pellet);
}

#[test]
fn what_a_shot_makes_draws_its_luck_before_the_sound_of_the_weapon() {
    let sound_of_a_shot = |draws_of_the_shot: usize, drawn_before: usize| {
        let mut arena = face_to_face();
        Arc::make_mut(&mut arena.brawl.anatomy.armory)[GUN].draws_when_a_shot_awakes = draws_of_the_shot;
        arena.brawl.fighters[0].take(GUN);
        arena.play(10);
        arena.events(0);
        arena.stage.random.skip(drawn_before);
        arena.inputs[0].punch_pressed = true;
        arena.play(1);
        let is_the_shot =
            |event: &Event| matches!(event, Event::PlayedOneShot(OneShot { clips: Clips::Shots { .. }, .. }));
        arena.brawl.fighters[0].events.iter().find(|event| is_the_shot(event)).cloned().expect("the gun is heard")
    };
    assert_eq!(sound_of_a_shot(3, 0), sound_of_a_shot(0, 3));
    assert_ne!(sound_of_a_shot(3, 0), sound_of_a_shot(0, 0));
}

#[test]
fn a_block_that_is_up_for_long_halves_the_damage() {
    let mut arena = face_to_face();
    arena.inputs[1].block_held = true;
    arena.play(30);
    arena.inputs[0].punch_pressed = true;
    arena.play(30);
    assert_eq!(arena.brawl.fighters[1].health_handler.health, 88.75);
}

#[test]
fn a_block_in_time_stuns_the_attacker() {
    let mut arena = face_to_face();
    arena.inputs[1].block_held = true;
    arena.inputs[0].punch_pressed = true;
    arena.play(20);
    assert_eq!(arena.brawl.fighters[1].health_handler.health, 100.0);
    assert!(arena.events(0).iter().any(|event| matches!(event, Event::Blocked { target: 1, .. })));
    assert_eq!([0, 1].map(|player| arena.brawl.fighters[player].stats.blocks), [0, 1]);
    assert_eq!(arena.brawl.fighters[0].stats.punches_landed, 0);
    arena.inputs[1].block_held = false;
    arena.inputs[0].punch_pressed = true;
    arena.play(20);
    assert!(!arena.events(0).iter().any(|event| matches!(event, Event::Swung(_))));
}

#[test]
fn the_dead_fall_over() {
    let mut arena = Arena::new(&[0.0]);
    assert!(arena.hurt(0, 150.0));
    assert!(!arena.hurt(0, 1.0));
    arena.inputs[0] = Input { movement: RIGHT, jump_pressed: true, ..Input::default() };
    arena.play(120);
    assert_eq!(arena.events(0), [Event::Died]);
    assert!(arena.place(0, Limb::Head).y < 1.3);
}

#[test]
fn lava_burns_edges_kill_and_nothing_does_between_fights() {
    let floor = 0;
    let mut arena = Arena::new(&[0.0]);
    arena.brawl.hazards.insert(floor, Hazard::Lava);
    arena.brawl.is_fight_on = false;
    arena.play(1);
    assert!(matches!(arena.events(0)[..], [Event::Burned { .. }]), "it still throws them up");
    arena.brawl.is_fight_on = true;
    arena.play(120);
    let hurt = arena.events(0).into_iter().filter(|event| matches!(event, Event::Burned { .. })).count();
    assert!((1..=3).contains(&hurt), "burned {hurt} times");
    assert_eq!(arena.brawl.fighters[0].health_handler.health, 100.0 - 35.0 * hurt as f32);

    let mut arena = Arena::new(&[0.0]);
    arena.brawl.hazards.insert(floor, Hazard::Edge);
    arena.play(1);
    let events = arena.events(0);
    let [Event::Died, Event::FellOut { normal, .. }] = events[..] else {
        panic!("{events:?}");
    };
    assert_eq!((normal, arena.brawl.fighters[0].stats.falls), (vec3(0.0, 1.0, 0.0), 1));
    let Arena { brawl, .. } = &mut arena;
    brawl.fighters[0].revive();
    brawl.hazards.clear();
    arena.play(120);
    assert!(!arena.brawl.fighters[0].info.is_dead && arena.place(0, Limb::Head).y > 1.6);
}

fn camera() -> ShakingCamera {
    let (file_order, mass, drag, angular_drag, constraints) = (0, 1.0, 0.0, 0.0, 0);
    let (gravity, kinematic, is_smoothed) = (false, false, false);
    let ball = Body {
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
    let mut base = ground([0.0; 3], [1.0; 3]);
    base.nodes[0].parts = vec![Part::Body(ball)];
    ShakingCamera { base, camera: [0.0; 3], stand: [0.0; 3], multiplier: 1.0 }
}

#[test]
fn only_what_kills_shakes_the_camera() {
    let dies_on = |hazard: Hazard| {
        let mut arena = Arena::new(&[0.0]);
        arena.brawl.hang_the_camera(&mut arena.stage, &camera());
        arena.brawl.hazards.insert(0, hazard);
        arena.brawl.fighters[0].health_handler.health = 1.0;
        arena.play(1);
        assert!(arena.brawl.fighters[0].info.is_dead, "{hazard:?}");
        arena.play(1);
        arena.brawl.camera.expect("a camera").place(&arena.stage.scene).magnitude() > 1e-3
    };
    assert_eq!([Hazard::Lava, Hazard::Edge].map(dies_on), [false, true]);
}

#[test]
fn someone_elsewhere_only_jumps_on_after_the_first_frame_of_a_jump() {
    const LEFT: u8 = 1;
    const WALL_JUMP: u8 = 4;
    const GROUND_JUMP: u8 = 8;
    let mut arena = Arena::new(&[0.0]);
    arena.brawl.fighters[0].hear(Report { movement: LEFT | WALL_JUMP, ..Report::default() });
    arena.play(1);
    let jumps = arena.events(0).iter().filter(|event| matches!(event, Event::Jumped { .. })).count();
    assert_eq!(jumps, 1);
    arena.play(1);
    assert!(matches!(arena.events(0)[..], [Event::Jumped { off_a_wall: false }]));
    assert_eq!(arena.brawl.fighters[0].controller.movement_state(), GROUND_JUMP);
}

#[test]
fn a_gun_that_is_put_away_keeps_its_speed_until_the_next_map() {
    let speed_when_taken_again = |is_another_map: bool| {
        let mut arena = Arena::new(&[0.0]);
        let take = |arena: &mut Arena, weapon: usize| {
            arena.brawl.fighters[0].take(weapon);
            arena.brawl.every_frame(&mut arena.stage, FRAME);
            arena.brawl.fighters[0].held.as_ref().expect("a weapon").body()
        };
        let gun = take(&mut arena, GUN);
        arena.stage.scene.bodies[gun].velocity = RIGHT_AND_UP;
        take(&mut arena, SWORD);
        for on in [true, false].into_iter().filter(|_| is_another_map) {
            arena.brawl.fighters[0].hold(&arena.brawl.anatomy, &mut arena.stage, on);
        }
        let gun = take(&mut arena, GUN);
        arena.stage.scene.bodies[gun].velocity
    };
    assert_eq!([false, true].map(speed_when_taken_again), [RIGHT_AND_UP, Vec3::ZERO]);
}

#[test]
fn a_gun_is_picked_up_held_emptied_and_thrown_away() {
    let mut arena = Arena::new(&[0.0]);
    arena.brawl.lay(&mut arena.stage, GUN, vec3(0.0, 11.0, -0.2), Quat::IDENTITY, Toss::Falls).expect("a gun");
    arena.inputs[0].aim = RIGHT;
    arena.play(240);
    let held = arena.brawl.fighters[0].held.as_ref().expect("it fell on them");
    assert_eq!((held.weapon, arena.brawl.loose.len()), (GUN, 0));
    let at = arena.stage.scene.bodies[held.body()].center_to_world.position;
    assert!((at - arena.brawl.fighters[0].aim.at()).magnitude() < 0.6, "held at {at:?}");

    arena.inputs[0].punch_held = true;
    arena.play(60);
    let events = arena.events(0);
    let shots: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::Shot { toward, .. } => Some(toward.z),
            _ => None,
        })
        .collect();
    assert_eq!(shots.len(), 3, "{events:?}");
    assert!(shots.iter().all(|along| *along < -0.7), "{shots:?}");
    assert!(arena.brawl.fighters[0].held.is_none() && matches!(events.last(), Some(Event::ThrewAway { .. })));
    let empty = *arena.brawl.empties.first_key_value().expect("an empty gun").0;
    arena.play(60);
    let falls_to = arena.stage.scene.bodies[empty].pose().position.y;
    assert!(falls_to < -1.0, "nothing holds an empty gun up: {falls_to}");
}

#[test]
fn what_the_last_shot_makes_comes_before_the_empty_gun() {
    let mut ball = ground([0.0; 3], [0.1; 3]);
    ball.nodes[0].parts.push(Part::Body(Body {
        file_order: 0,
        mass: 1.0,
        drag: 0.0,
        angular_drag: 0.05,
        gravity: false,
        kinematic: false,
        is_smoothed: false,
        collides_continuously: false,
        constraints: 0,
    }));
    let mut arena = Arena::new(&[0.0]);
    let mut shots = vec![None; GUN];
    shots.push(Some(ball));
    let mut anatomy = puppet().with_makes(Makes { shots, ..Makes::default() });
    Arc::make_mut(&mut anatomy.armory)[GUN].shot = None;
    arena.brawl.anatomy = anatomy;
    arena.brawl.hand_over(&mut arena.stage, 0, GUN);
    arena.inputs[0].aim = RIGHT;
    arena.inputs[0].punch_held = true;
    while arena.brawl.empties.is_empty() {
        arena.play(1);
    }
    let empty = *arena.brawl.empties.first_key_value().expect("an empty gun").0;
    let ball = arena.brawl.devices.values().last().and_then(|device| device.level.bodies().next()).expect("a ball");
    assert!(arena.stage.scene.made_as(ball) < arena.stage.scene.made_as(empty));
}

#[test]
fn a_weapon_is_in_the_hand_in_the_step_that_touches_it_and_the_dead_drop_theirs_at_once() {
    let mut arena = Arena::new(&[0.0]);
    let above = vec3(0.0, 4.0, 0.0);
    arena.brawl.lay(&mut arena.stage, GUN, above, Quat::IDENTITY, Toss::Falls).expect("a gun");
    let speed =
        |arena: &Arena| arena.stage.scene.bodies[arena.brawl.fighters[0].bodies[Limb::RightHand as usize]].velocity;
    for _ in 0..600 {
        arena.brawl.step(&mut arena.stage);
        if arena.brawl.fighters[0].held.is_some() {
            break;
        }
        arena.brawl.every_frame(&mut arena.stage, FRAME);
    }
    assert!(arena.brawl.fighters[0].held.is_some(), "nobody touched the gun");
    let before = speed(&arena);
    arena.brawl.every_frame(&mut arena.stage, FRAME);
    arena.brawl.step(&mut arena.stage);
    assert_ne!(speed(&arena), before);
    assert!(arena.brawl.loose.is_empty());
    arena.hurt(0, 500.0);
    assert!(arena.brawl.fighters[0].held.is_none() && arena.brawl.loose.len() == 1);
}

#[test]
fn a_weapon_thrown_in_by_a_spawner_is_solid_one_frame_later_than_one_that_was_laid() {
    let mut arena = Arena::new(&[0.0]);
    let anatomy = &mut arena.brawl.anatomy;
    let drop = Arc::make_mut(&mut anatomy.armory)[GUN].drop.as_mut().expect("a gun on the ground");
    for part in drop.nodes.iter_mut().flat_map(|node| &mut node.parts) {
        if let Part::Collider(collider) = part {
            collider.enabled = false;
        }
    }
    let own = drop.clone();
    arena.brawl.anatomy = arena.brawl.anatomy.clone().with_makes(Makes { spawnables: vec![own], ..Makes::default() });
    let place = Transform { position: vec3(0.0, 30.0, 0.0), rotation: Quat::IDENTITY };
    let laid = arena.brawl.lay(&mut arena.stage, GUN, place.position, place.rotation, Toss::Falls).expect("a gun");
    let Some(Thing::Loose(thrown_in)) = arena.brawl.spawn(&mut arena.stage, 0, place) else { panic!("a gun") };
    let mut is_solid = |frames: usize| {
        arena.play(frames);
        [laid, thrown_in].map(|body| !arena.stage.scene.shapes_of(body).is_empty())
    };
    assert_eq!([is_solid(18), is_solid(1), is_solid(1)], [[false, false], [true, false], [true, true]]);
}

#[test]
fn a_pickup_left_inside_a_weapon_falls_out_of_the_world_after_its_time_in_the_hand() {
    let mut arena = Arena::new(&[0.0]);
    let sword = &mut Arc::make_mut(&mut arena.brawl.anatomy.armory)[SWORD];
    let lies = sword.drop.as_ref().expect("a sword on the ground").nodes[0].clone();
    sword.leftover = Some(Leftover { node: sword.tree.nodes.len(), hover_force: 0.0, seconds_left: 1.0 });
    sword.tree.nodes.push(Node { parent: Some(1), ..lies });
    let bodies = |arena: &Arena| arena.brawl.fighters[0].held.as_ref().map(|held| held.bodies.len());

    arena.brawl.fighters[0].take(SWORD);
    arena.play(40);
    assert_eq!(bodies(&arena), Some(2));
    arena.brawl.fighters[0].take(GUN);
    arena.play(40);
    arena.brawl.fighters[0].take(SWORD);
    arena.play(10);
    assert_eq!(bodies(&arena), Some(2), "its time stands still while the sword is put away");
    arena.play(15);
    assert_eq!(bodies(&arena), Some(1));
}

#[test]
fn a_weapon_with_two_bodies_leaves_none_of_them_behind() {
    let mut arena = Arena::new(&[0.0]);
    let nodes = &mut Arc::make_mut(&mut arena.brawl.anatomy.armory)[SWORD].drop.as_mut().expect("a sword").nodes;
    let inner = Node { parent: Some(0), ..nodes[0].clone() };
    nodes.push(inner);
    let awake = |arena: &Arena| arena.stage.scene.bodies.iter().filter(|body| !body.sleep.asleep).count();
    let before = awake(&arena);
    let lies = arena.brawl.lay(&mut arena.stage, SWORD, vec3(0.0, 9.0, 9.0), Quat::IDENTITY, Toss::Falls);
    arena.play(2);
    assert_eq!(awake(&arena), before + 2);
    arena.brawl.take_away(&mut arena.stage, lies.expect("a sword"));
    arena.play(2);
    assert_eq!(awake(&arena), before);
}

#[test]
fn a_weapon_of_the_boss_turns_into_the_next_one_after_a_shot() {
    let mut arena = Arena::new(&[0.0]);
    let settings = &mut Arc::make_mut(&mut arena.brawl.anatomy.armory)[GUN].settings;
    (settings.shots_before_reload, settings.is_lost_on_reload) = (1, true);
    (settings.turns_into, settings.rests_seconds_once_lost) = (Some(SWORD), 2.0);
    arena.brawl.fighters[0].take(GUN);
    arena.play(30);
    arena.inputs[0].punch_pressed = true;
    arena.play(2);
    let fighter = &arena.brawl.fighters[0];
    assert_eq!(fighter.held.as_ref().map(|held| held.weapon), Some(SWORD));
    assert!(fighter.fighting.counter < -1.9 && arena.brawl.loose.is_empty());
}

#[test]
fn a_zone_that_is_off_in_the_file_comes_on_when_the_weapon_is_used_at_once() {
    const SIGHT: usize = 7;
    let zone_is_on = |is_used_at_once: bool| {
        let mut arena = Arena::new(&[0.0]);
        let armament = &mut Arc::make_mut(&mut arena.brawl.anatomy.armory)[GUN];
        (armament.settings.is_energy_based, armament.settings.seconds_of_use) = (true, 9.0);
        let mut sight = armament.tree.nodes[2].clone();
        sight.active = false;
        sight.parts.iter_mut().for_each(|part| {
            if let Part::Collider(own) = part {
                own.trigger = true;
            }
        });
        armament.tree.nodes.push(sight);
        armament.parts = vec![0, 1, 2, SIGHT];
        let (stops_at_layers, trigger) = (None, None);
        armament.zone = Some(Zone { part: SIGHT, at: armament.grip, is_always_on: false, stops_at_layers, trigger });
        arena.inputs[0].punch_held = is_used_at_once;
        arena.play(1);
        arena.brawl.fighters[0].take(GUN);
        arena.play(3);
        let gun = arena.brawl.fighters[0].held.as_ref().expect("a gun").body();
        arena.stage.scene.shapes.iter().any(|shape| shape.is_trigger && shape.body == Some(gun))
    };
    assert_eq!([zone_is_on(true), zone_is_on(false)], [true, false]);
}

#[test]
fn a_zone_that_is_on_in_the_file_works_for_the_step_after_its_weapon_was_taken() {
    let mut arena = Arena::new(&[0.0]);
    let armament = &mut Arc::make_mut(&mut arena.brawl.anatomy.armory)[GUN];
    let (stops_at_layers, trigger) = (None, None);
    armament.zone = Some(Zone { part: 2, at: armament.grip, is_always_on: false, stops_at_layers, trigger });
    armament.parts = vec![0, 1, 2];
    arena.brawl.hand_over(&mut arena.stage, 0, GUN);
    let is_on =
        |arena: &Arena| arena.brawl.fighters[0].held.as_ref().and_then(|held| held.reach).map(|reach| reach.is_on);
    arena.brawl.late_update(&mut arena.stage);
    let at_once = is_on(&arena);
    arena.play(2);
    assert_eq!([at_once, is_on(&arena)], [Some(true), Some(false)]);
}

#[test]
fn a_sight_is_aimed_only_once_everything_has_updated() {
    let mut arena = Arena::new(&[0.0]);
    let armament = &mut Arc::make_mut(&mut arena.brawl.anatomy.armory)[GUN];
    let (stops_at_layers, trigger) = (Some(u32::MAX), None);
    armament.zone = Some(Zone { part: 2, at: armament.grip, is_always_on: true, stops_at_layers, trigger });
    armament.parts = vec![0, 1, 2];
    arena.play(1);
    let is_aimed = |arena: &Arena| arena.brawl.fighters[0].held.as_ref().is_some_and(|held| held.reach.is_some());
    arena.brawl.step(&mut arena.stage);
    arena.brawl.update(&mut arena.stage, FRAME);
    arena.brawl.hand_over(&mut arena.stage, 0, GUN);
    arena.brawl.resume_coroutines(&mut arena.stage);
    let before = is_aimed(&arena);
    arena.brawl.late_update(&mut arena.stage);
    assert_eq!([before, is_aimed(&arena)], [false, true]);
}

#[test]
fn a_weapon_that_is_taken_in_flight_is_held_still_and_moved_along() {
    let mut arena = Arena::new(&[0.0]);
    let anatomy = arena.brawl.anatomy.clone();
    let hand = arena.brawl.fighters[0].bodies[Limb::RightHand as usize];
    arena.brawl.fighters[0].hold(&anatomy, &mut arena.stage, true);
    arena.brawl.hand_over(&mut arena.stage, 0, GUN);
    arena.play(3);
    let gun = arena.brawl.fighters[0].held.as_ref().expect("a gun").body();
    let place = |arena: &Arena, body: usize| arena.stage.scene.bodies[body].pose();
    let (aim, before) = (arena.brawl.fighters[0].aim.at(), [gun, hand].map(|body| place(&arena, body)));
    arena.brawl.fighters[0].carry_by(&anatomy, &mut arena.stage, RIGHT_AND_UP);
    let moved = [gun, hand].map(|body| place(&arena, body).position);
    assert!(moved.iter().zip(&before).all(|(now, before)| (*now - before.position - RIGHT_AND_UP).magnitude() < 1e-5));
    assert_eq!(arena.brawl.fighters[0].aim.at(), aim, "the aim follows at the end of the frame");
    arena.brawl.step(&mut arena.stage);
    let [now, then] = [place(&arena, hand).rotation, before[1].rotation];
    let turned = (now.x * then.x + now.y * then.y + now.z * then.z + now.w * then.w).abs();
    assert!(turned > 0.99999, "the hand turned back: {turned}");
    assert!(arena.stage.scene.bodies[gun].is_kinematic);
    arena.brawl.fighters[0].hold(&anatomy, &mut arena.stage, false);
    assert!(!arena.stage.scene.bodies[gun].is_kinematic);
}

#[test]
fn a_grab_that_still_runs_takes_hold_of_the_next_weapon_as_well() {
    let grips = |takes: &[usize]| {
        let mut arena = Arena::new(&[0.0]);
        for weapon in takes {
            arena.brawl.fighters[0].take(*weapon);
            arena.play(1);
        }
        arena.play(30);
        let fighter = &arena.brawl.fighters[0];
        let ends = [fighter.bodies[Limb::RightHand as usize], fighter.held.as_ref().expect("a weapon").body()];
        arena.stage.scene.joints.iter().filter(|joint| joint.bodies == ends.map(Some)).count()
    };
    assert_eq!([grips(&[SWORD]), grips(&[GUN, SWORD])], [1, 2]);
}

#[test]
fn a_burst_that_was_cut_short_goes_on_with_the_next_gun_of_its_kind() {
    let mut arena = Arena::new(&[0.0]);
    let settings = &mut Arc::make_mut(&mut arena.brawl.anatomy.armory)[GUN].settings;
    (settings.shoots_all_bullets, settings.shots_before_reload, settings.cooldown) = (true, 3, 0.05);
    arena.brawl.fighters[0].take(GUN);
    arena.play(30);
    arena.inputs[0].punch_pressed = true;
    let mut shots = [[0; 2]; 3];
    for (shots, takes) in shots.iter_mut().zip([None, Some(SWORD), Some(GUN)]) {
        if let Some(weapon) = takes {
            arena.brawl.fighters[0].take(weapon);
        }
        arena.play(if takes.is_some() { 30 } else { 2 });
        let events = std::mem::take(&mut arena.brawl.fighters[0].events);
        let count = |is_one: fn(&Event) -> bool| events.iter().filter(|event| is_one(event)).count();
        let heard = |event: &Event| matches!(event, Event::PlayedOneShot(OneShot { clips: Clips::Shots { .. }, .. }));
        *shots = [count(heard), count(|event| matches!(event, Event::Shot { .. }))];
    }
    assert_eq!(
        (shots, arena.brawl.fighters[0].stats.bullets_shot),
        ([[1, 1], [0, 0], [2, 0]], 1),
        "a burst counts and is told once"
    );
}

#[test]
fn a_held_gun_keeps_its_hollow_collider_on_its_own_layer() {
    const HOLLOW: u8 = 20;
    let mut arena = Arena::new(&[0.0]);
    let gun = &mut Arc::make_mut(&mut arena.brawl.anatomy.armory)[GUN].tree;
    let hollow = Node { layer: HOLLOW, ..gun.nodes[2].clone() };
    gun.nodes.push(hollow);
    arena.brawl.fighters[0].take(GUN);
    arena.play(2);
    let held = arena.brawl.fighters[0].held.as_ref().expect("a gun");
    let own =
        arena.stage.scene.shapes.iter().filter(|shape| shape.body.is_some_and(|body| held.bodies.contains(&body)));
    let mut layers: Vec<u8> = own.map(|shape| shape.layer).collect();
    layers.sort_unstable();
    assert_eq!(layers, [8, HOLLOW]);
}

#[test]
fn a_bow_is_held_in_the_shape_its_script_gives_it() {
    let mut arena = Arena::new(&[0.0]);
    let bow = &mut Arc::make_mut(&mut arena.brawl.anatomy.armory)[GUN];
    let limb = bow.tree.nodes[2].clone();
    bow.tree.nodes.extend([limb.clone(), limb.clone(), limb]);
    let limbs = [(2, 90.0), (3, 0.0), (4, -90.0), (5, 0.0)];
    bow.bow = Some(BowHandler { limbs, ..BowHandler::default() });
    arena.brawl.fighters[0].take(GUN);
    arena.play(3);
    let held = arena.brawl.fighters[0].held.as_ref().expect("a bow");
    let own =
        arena.stage.scene.shapes.iter().filter(|shape| shape.body.is_some_and(|body| held.bodies.contains(&body)));
    let turns: Vec<i32> = own.map(|shape| (shape.place.rotation.x * 1000.0).round() as i32).collect();
    assert_eq!(turns, [707, 0, -707, 0]);
}

#[test]
fn an_energy_weapon_is_gone_one_frame_after_it_ran_out() {
    let mut arena = Arena::new(&[0.0]);
    let settings = &mut Arc::make_mut(&mut arena.brawl.anatomy.armory)[GUN].settings;
    (settings.is_energy_based, settings.seconds_of_use) = (true, FRAME.seconds * 1.5);
    arena.brawl.fighters[0].take(GUN);
    arena.play(30);
    arena.inputs[0].punch_held = true;
    let mut is_held = || {
        arena.play(1);
        arena.brawl.fighters[0].held.is_some()
    };
    assert_eq!([is_held(), is_held(), is_held()], [true, true, false]);
}

#[test]
fn the_last_shot_of_a_weapon_that_is_lost_still_pushes_back() {
    let mut arena = Arena::new(&[0.0]);
    let settings = &mut Arc::make_mut(&mut arena.brawl.anatomy.armory)[GUN].settings;
    (settings.shots_before_reload, settings.is_lost_on_reload, settings.torso_recoil) = (1, true, 5.0);
    arena.brawl.fighters[0].take(GUN);
    arena.inputs[0].aim = RIGHT;
    arena.play(30);
    arena.events(0);
    arena.inputs[0].punch_pressed = true;
    arena.play(1);
    assert!(arena.brawl.fighters[0].held.is_none());
    assert!(matches!(arena.events(0)[..], [Event::Shot { .. }]));
    let torso = arena.brawl.fighters[0].bodies[Limb::Torso as usize];
    arena.play(1);
    assert!(arena.stage.scene.bodies[torso].velocity.z > 1.0, "{:?}", arena.stage.scene.bodies[torso].velocity);
}

#[test]
fn a_block_needs_empty_hands() {
    let mut arena = Arena::new(&[0.0]);
    arena.brawl.fighters[0].take(GUN);
    arena.play(30);
    (arena.inputs[0].block_held, arena.inputs[0].punch_pressed) = (true, true);
    arena.play(2);
    assert!(!arena.brawl.fighters[0].block_handler.is_blocking);
    assert!(arena.events(0).iter().any(|event| matches!(event, Event::Shot { .. })), "it still shoots");
    arena.inputs[0].throw_pressed = true;
    arena.play(40);
    assert!(arena.brawl.fighters[0].held.is_none() && arena.brawl.fighters[0].block_handler.is_blocking);
}

#[test]
fn an_energy_weapon_runs_for_someone_elsewhere_while_they_attack() {
    let mut arena = Arena::new(&[0.0]);
    Arc::make_mut(&mut arena.brawl.anatomy.armory)[GUN].settings.is_energy_based = true;
    let mut runs = |stance: FightingState| {
        arena.brawl.fighters[0].hear(Report { stance, weapon: Some(GUN as u8), ..Report::default() });
        arena.play(2);
        arena.brawl.fighters[0].hear(Report { stance, weapon: Some(GUN as u8), ..Report::default() });
        arena.play(1);
        arena.brawl.fighters[0].held.as_ref().is_some_and(|held| held.is_active)
    };
    assert_eq!(
        [FightingState::Idle, FightingState::Attacking, FightingState::Idle].map(&mut runs),
        [false, true, false]
    );
}

#[test]
fn a_thrown_sword_hurts_and_a_swung_one_hurts_more() {
    for (throws, other_at, health) in [(true, -4.0, 45.0), (false, -1.3, 32.5)] {
        let mut arena = Arena::new(&[1.0, other_at]);
        arena.brawl.fighters[0].take(SWORD);
        arena.inputs[0].aim = RIGHT;
        arena.play(60);
        (arena.inputs[0].throw_pressed, arena.inputs[0].punch_pressed) = (throws, !throws);
        arena.play(30);
        assert_eq!(arena.brawl.fighters[1].health_handler.health, health, "threw it: {throws}");
        assert_eq!(arena.brawl.fighters[0].held.is_none(), throws);
    }
}

#[test]
fn a_bullet_hurts_and_a_fresh_block_sends_it_back() {
    const OWN_LAYER: usize = 8;
    for blocks in [false, true] {
        let mut arena = Arena::new(&[4.0, -4.0]);
        arena.stage.scene.layers_met[OWN_LAYER] &= !(1 << OWN_LAYER);
        arena.brawl.fighters[0].take(GUN);
        (arena.inputs[0].aim, arena.inputs[1].aim) = (RIGHT, LEFT);
        arena.play(60);
        arena.inputs[1].block_held = blocks;
        arena.inputs[0].punch_pressed = true;
        arena.play(20);
        assert_eq!(arena.brawl.fighters[1].health_handler.health, if blocks { 100.0 } else { 70.0 });
        let shooter = &arena.brawl.fighters[0];
        assert_eq!(
            shooter.held.is_none() || shooter.health_handler.health == 70.0,
            blocks,
            "it comes back to the gun or its owner"
        );
        let deflected = arena.events(0).iter().any(|event| matches!(event, Event::Deflected { target: 1 }));
        assert_eq!(deflected, blocks);
    }
}

#[test]
fn who_blinks_with_a_weapon_leaves_a_trail() {
    let mut arena = Arena::new(&[0.0]);
    Arc::make_mut(&mut arena.brawl.anatomy.armory)[SWORD].blinks = true;
    arena.brawl.fighters[0].take(SWORD);
    arena.inputs[0].aim = RIGHT;
    arena.play(60);
    arena.inputs[0].punch_pressed = true;
    let before = arena.place(0, Limb::Torso);
    arena.play(3);
    assert!(arena.events(0).contains(&Event::LeftATrail));
    assert!((arena.place(0, Limb::Torso).z - before.z + 3.0).abs() < 0.5);
}
