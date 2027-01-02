use sf_maps::UnityRandom;
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::turn_vector;
use sf_physics::unity::{Local, Object, from_euler_degrees, stored_rotation};
use sf_stage::{Hand, RigidWobble, Spin, Wobble, WobbleRotation, WobbleTrigger};

use crate::anatomy::Limb;
use crate::answers::{Answers, compare, yes};
use crate::block_animation::{BlockAnimation, Tint};
use crate::dice::Dice;
use crate::drag_handler::DragHandler;
use crate::fighter::Event;
use crate::fighter::arms::kept_in_dimension;
use crate::puppet::{GUN, puppet, two_players};
use crate::ray_cast_forward::RayCastForward;
use crate::shots::{Bullet, Holder};
use crate::{
    AddCircularForce, AddForceWhenLookingDown, BowHandler, Clips, ForceRotation, Hip, KeepUpUsingDot, StepController,
    TorqueDirection,
};

const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);

fn share(dice: &mut Dice, parts: f32) -> f32 {
    dice.roll(9) as f32 / parts
}

fn at(dice: &mut Dice) -> Vec3 {
    let mut roll = |parts: f32| (dice.roll(17) as f32 - 8.0) / parts;
    vec3(0.0, roll(3.0), roll(1.7))
}

fn across(degrees: f32) -> Quat {
    stored_rotation(from_euler_degrees([degrees, 0.0, 0.0]))
}

fn begin(dice: &mut Dice) -> (Vec3, Quat) {
    dice.roll(1_000_000);
    (at(dice), across(dice.roll(2880) as f32 / 4.0 - 360.0))
}

fn seconds(dice: &mut Dice) -> f32 {
    (1 + dice.roll(6)) as f32 / 60.0
}

fn words(all: &[f32]) -> String {
    all.iter().map(|part| format!("{:08x}", (part + 0.0).to_bits())).collect::<Vec<_>>().join(" ")
}

fn turn_in_words(turn: Quat) -> String {
    words(&[turn.x, turn.y, turn.z, turn.w])
}

fn push_in_words(what: &str, push: Vec3) -> String {
    format!("{what} {} 5", words(&push.to_array()))
}

#[test]
fn a_shield_grows_blinks_and_wears_out() {
    compare("Fighter.BlockAnimation", |dice, told| {
        begin(dice);
        dice.roll(2);
        let mut own = BlockAnimation::default();
        for _ in 0..60 {
            let seconds = seconds(dice);
            own.is_blocking ^= dice.one_in(6);
            let begun = own.times_begun;
            own.update(seconds);
            if own.times_begun > begun {
                told.say("plays");
            }
            let is_shown = yes(own.is_shown);
            let [of_the_player, white] = [Tint::OfThePlayer, Tint::White].map(|tint| yes(own.tint == tint));
            let [one, two] = own.fill_amounts;
            let [power, filled] = [words(&[own.block_power]), words(&[one, two])];
            told.say(format_args!("{power} {is_shown} {is_shown} {of_the_player} {white} {filled}"));
        }
    });
}

#[test]
fn a_weapon_keeps_itself_upright() {
    compare("Fighter.KeepUpUsingDot", |dice, told| {
        begin(dice);
        let degrees = [dice.roll(360) as f32, dice.roll(3) as f32 * 90.0, dice.roll(3) as f32 * 60.0];
        let rotation = from_euler_degrees(degrees);
        let mut way = || dice.of(&[TorqueDirection::Up, TorqueDirection::Right, TorqueDirection::Forward]);
        let (local_direction, world_direction, local_torque_direction) = (way(), way(), way());
        let force = (1 + dice.roll(9)) as f32 / 0.7;
        let near = share(dice, 9.0) - 0.5;
        let dot_threshold = dice.of(&[-1.0, near]);
        let most = (1 + dice.roll(180)) as f32;
        let cap = dice.of(&[f32::INFINITY, most]);
        let own =
            KeepUpUsingDot { local_direction, world_direction, local_torque_direction, force, dot_threshold, cap };
        told.say(turn_in_words(rotation));
        let torque = own.torque(rotation);
        if torque != Vec3::ZERO {
            told.say(push_in_words("turns", torque));
        }
    });
}

#[test]
fn what_wobbles_is_pushed_and_turns() {
    compare("Fighter.Wobble", |dice, told| {
        begin(dice);
        let at_rest = across(dice.roll(2880) as f32 / 4.0 - 360.0);
        let friction = dice.of(&[0.9, 0.8, 0.97]);
        let movement_multiplier = (1 + dice.roll(9)) as f32 / 3.0;
        let back = share(dice, 20.0);
        let lerp_back_speed = dice.of(&[0.0, 0.0, back]);
        let mut wobble = Wobble { friction, movement_multiplier, lerp_back_speed, ..Wobble::default() };
        let rotation_amount = dice.of(&[90.0, -60.0, 10.0, 33.3]);
        let save_start_value = dice.chance();
        let quick = (1 + dice.roll(9)) as f32 / 0.7;
        let speed = dice.of(&[0.0, quick]);
        dice.chance();
        let rotation = WobbleRotation { rotation_amount, save_start_value, speed, ..WobbleRotation::default() };
        let mut rotation = rotation.starting_from(at_rest);
        let trigger = WobbleTrigger { multiplier: share(dice, 90.0) };
        for _ in 0..30 {
            let seconds = seconds(dice);
            let velocity = vec3(0.0, dice.roll(9) as f32 - 4.0, (dice.roll(90) as f32 - 45.0) / 7.0);
            if dice.one_in(5) {
                wobble.input_velocity = share(dice, 4.0) - 1.0;
            }
            if dice.one_in(5) {
                trigger.on_trigger_stay(&mut wobble, velocity);
            }
            wobble.fixed_update();
            if dice.chance() {
                RigidWobble::update(&mut wobble, velocity);
            }
            rotation.update(wobble.current_value, seconds);
            let numbers = words(&[wobble.input_velocity, wobble.current_velocity, wobble.current_value]);
            told.say(format_args!("{numbers} {}", turn_in_words(stored_rotation(rotation.local_rotation()))));
        }
        told.say(words(&[rotation.start_value, rotation.used_value, rotation.rotation_amount]));
    });
}

#[test]
fn a_limb_drags_more_or_less() {
    compare("Fighter.DragHandler", |dice, told| {
        begin(dice);
        let (mut stage, brawl) = two_players(false);
        let body = &mut stage.scene.bodies[brawl.fighters[0].bodies[0]];
        (body.drag, body.spin_drag) = (share(dice, 3.0), share(dice, 0.7));
        let mut own = DragHandler::of(body);
        for _ in 0..40 {
            let seconds = seconds(dice);
            match dice.roll(12) {
                0 => own.set_fallen_drag(),
                1 => own.set_standing_drag(),
                2 => own.set_drag(),
                3 => DragHandler::set_fallen_drag_now(body),
                4 => DragHandler::set_drag_now(body, share(dice, 3.0)),
                5 => own.extra_drag = share(dice, 1.7),
                _ => {}
            }
            own.update(body, seconds, seconds);
            told.say(words(&[body.drag, body.spin_drag, own.extra_drag]));
        }
    });
}

#[test]
fn a_bow_bends_as_it_is_drawn() {
    compare("Fighter.BowHandler", |dice, told| {
        begin(dice);
        let max_charge_time = (1 + dice.roll(9)) as f32 / 7.0;
        let velocity_increase = (1 + dice.roll(9)) as f32 / 3.0;
        let limbs = [(0, 105.0), (1, 15.0), (2, -105.0), (3, -15.0)];
        let mut own = BowHandler { limbs, velocity_increase, ..BowHandler::default() };
        let mut current_charge = 0.0;
        for _ in 0..30 {
            let seconds = seconds(dice);
            if dice.one_in(4) {
                current_charge = share(dice, 7.0);
            }
            own.fixed_update();
            own.update(current_charge, max_charge_time, seconds);
            for (_, degrees) in own.degrees_of_the_limbs() {
                let turn = across(degrees);
                told.say(words(&[turn.x, turn.w]));
            }
            told.say(words(&[own.draw_amount, own.place_of_the_string()[2]]));
        }
    });
}

#[test]
fn a_tentacle_turns_toward_its_target() {
    compare("Fighter.ForceRotation", |dice, told| {
        let (position, mut rotation) = begin(dice);
        let turn_speed = share(dice, 3.0);
        let friction = dice.of(&[0.95, 0.8]);
        let wide = share(dice, 5.0);
        let cap = dice.of(&[0.5, wide]);
        let mut own = ForceRotation { turn_speed, friction, cap, ai_target: dice.chance(), ..ForceRotation::default() };
        let (mut has_a_target, mut is_hunted) = (false, false);
        for _ in 0..30 {
            seconds(dice);
            let target = at(dice);
            if dice.one_in(5) {
                is_hunted = dice.chance();
            }
            if dice.one_in(9) {
                has_a_target = dice.chance();
            }
            if dice.one_in(9) {
                own.disable();
            }
            if dice.one_in(5) {
                own.enable();
            }
            has_a_target |= own.ai_target && is_hunted;
            if has_a_target {
                let here = Object::new(Local { position, rotation, scale: vec3(1.0, 1.0, 1.0) }, []);
                rotation = own.fixed_update(rotation, here.inverse_point(target));
            }
            told.say(turn_in_words(rotation));
        }
    });
}

#[test]
fn a_spike_circles_and_a_head_pushes_down() {
    compare("Fighter.AddCircularForce", |dice, told| {
        begin(dice);
        let own = AddCircularForce { amount: share(dice, 0.07) };
        for _ in 0..5 {
            seconds(dice);
            let (position, center) = (at(dice), at(dice));
            told.say(push_in_words("pushes", own.force(position, center)));
        }
    });
    compare("Fighter.AddForceWhenLookingDown", |dice, told| {
        begin(dice);
        let own = AddForceWhenLookingDown { force_amount: share(dice, 0.07) };
        for _ in 0..8 {
            seconds(dice);
            let forward = turn_vector(across(60.0 + dice.roll(240) as f32 / 4.0), FORWARD);
            told.say(push_in_words("pushes", own.force(forward)));
        }
    });
}

#[test]
fn a_hip_matters_less_to_the_camera_once_its_owner_is_dead() {
    compare("Fighter.Hip", |dice, told: &mut Answers| {
        begin(dice);
        let mut own = Hip { camera_importance: share(dice, 8.0) };
        for _ in 0..20 {
            let seconds = seconds(dice);
            own.update(dice.chance(), seconds);
            told.say(words(&[own.camera_importance]));
        }
    });
}

#[test]
fn who_stands_can_be_told_to_float_and_to_duck() {
    compare("Fighter.Standing", |dice, told: &mut Answers| {
        dice.roll(1_000_000);
        let mut own = puppet().standing;
        for _ in 0..10 {
            if dice.chance() {
                own.start_gravity();
            } else {
                own.stop_gravity();
            }
            own.set_new_left_stick_y_value(share(dice, 8.0));
            told.say(format_args!("{} {}", yes(own.use_gravity), words(&[own.left_stick_y_value])));
        }
    });
}

#[test]
fn a_barrel_spins_while_its_weapon_shoots() {
    compare("Fighter.Spin", |dice, told| {
        begin(dice);
        let is_held = !dice.one_in(4);
        let across = dice.roll(900) as f32 - 450.0;
        let up = dice.of(&[0.0, 50_000.0]);
        let vector = [across, up, dice.of(&[0.0, 100_000.0])];
        let mut own = Spin::of_a_weapon(vector, !dice.one_in(3));
        let mut turn = Quat::IDENTITY;
        for _ in 0..30 {
            let seconds = seconds(dice);
            let since_attack = dice.of(&[0.1, 0.2, 5.0]);
            let hand = Hand { since_attack, weapon_is_active: dice.one_in(4) };
            turn = own.turn(turn, seconds, is_held.then_some(hand));
            told.say(turn_in_words(turn));
        }
    });
}

#[test]
fn a_sight_stays_in_the_plane_of_the_fight() {
    compare("Fighter.KeepLocalPosition", |dice, told| {
        let (position, _) = begin(dice);
        let degrees = [dice.roll(360) as f32, dice.roll(4) as f32 * 90.0, dice.roll(3) as f32 * 60.0];
        let rotation = from_euler_degrees(degrees);
        let parent = Object::world().holding(Local { position, rotation, scale: vec3(1.0, 1.0, 1.0) });
        let (x, y) = (share(dice, 8.0), share(dice, 7.0));
        let local = vec3(x, y, share(dice, 3.0));
        for _ in 0..4 {
            seconds(dice);
            told.say(words(&kept_in_dimension(&parent, local).to_array()));
        }
    });
}

#[test]
fn a_bullet_scatters_where_it_starts() {
    compare("Fighter.RayCastForward.Start", |dice, told| {
        let mut random = UnityRandom::new(dice.roll(1_000_000) as i32);
        at(dice);
        dice.roll(2880);
        let (x, y) = (share(dice, 8.0), share(dice, 7.0));
        let position = vec3(x, y, share(dice, 3.0));
        let degrees = [dice.roll(360) as f32, dice.roll(4) as f32 * 90.0, dice.roll(3) as f32 * 60.0];
        let root = Transform { position, rotation: stored_rotation(from_euler_degrees(degrees)) };
        let shot = puppet().armory[GUN].shot.clone().expect("the gun shoots");
        let mut flight = shot.flights[0].clone();
        flight.own_and_parents.truncate(1);
        let drawn = share(dice, 2.0);
        flight.settings.forward.spread = dice.of(&[0.0, drawn]);
        flight.settings.forward.ignore_rotation = dice.one_in(4);
        let mut bullet = Bullet::new(0, &flight, &root, 0);
        let holder = Holder::new(&flight, &root, vec3(1.0, 1.0, 1.0));
        RayCastForward::start(&mut bullet, &holder, &mut random);
        let last = bullet.forward.last_position();
        told.say(words(&[bullet.at.to_array(), last.to_array()].concat()));
        told.say(turn_in_words(bullet.turn));
    });
}

#[test]
fn steps_are_heard_a_moment_after_they_are_made() {
    compare("Fighter.StepController", |dice, told| {
        let mut random = UnityRandom::new(dice.roll(1_000_000) as i32);
        at(dice);
        dice.roll(2880);
        let (mut stage, mut brawl) = two_players(false);
        let fighter = &mut brawl.fighters[0];
        fighter.controller.has_control = !dice.one_in(4);
        let has_control = fighter.controller.has_control;
        let own = &mut fighter.step_controller;
        own.steps = 3;
        own.leg_angle = dice.of(&[70.0, 30.0]);
        own.switch_time = dice.of(&[0.3, 0.1]);
        for _ in 0..30 {
            let seconds = (1 + dice.roll(6)) as f32 / 64.0;
            for leg in [Limb::RightLeg, Limb::LeftLeg] {
                let body = fighter.body(leg);
                let rotation = across(dice.roll(4) as f32 * 45.0);
                stage.scene.place(body, &Transform { rotation, ..stage.scene.bodies[body].pose() });
            }
            fighter.info.since_grounded = dice.of(&[0.0, 0.0, 0.1]);
            fighter.info.pace_state = dice.of(&[1, 1, 0]);
            fighter.input.movement[0] = share(dice, 8.0) - 0.5;
            StepController::update(fighter, &stage.scene, seconds);
            StepController::play_step_sound(fighter, &mut random);
            for event in fighter.events.drain(..) {
                let Event::PlayedOneShot(shot) = event else { continue };
                assert!(has_control && shot.clips == Clips::Steps, "only steps are heard");
                told.say(format_args!("plays fighter step{} {}", shot.chosen, words(&[shot.volume])));
            }
            told.say(yes(fighter.info.left_side_forward));
        }
    });
}
