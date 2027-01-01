use sf_maps::{Joint, Motion};
use sf_physics::math::{Vec3, vec3};
use sf_physics::unity::{Local, Object, from_euler_degrees, stored_rotation};
use sf_unused_scripts::particles::{PlayParticles, PlayParticlesFromAnimation, SetParticlesFree};
use sf_unused_scripts::touches::{AddForceByRay, AddJoints, CollisionParticle, GoOnlineWhenTouched};

use crate::answers::{Answers, compare, list, yes};
use crate::bosses::{share, word, words};
use crate::dice::Dice;

fn spot(dice: &mut Dice) -> Vec3 {
    let y = (dice.roll(33) as f32 - 16.0) / 8.0;
    vec3(0.0, y, (dice.roll(33) as f32 - 16.0) / 4.0)
}

fn stand(dice: &mut Dice) -> Object {
    let position = spot(dice);
    let rotation = stored_rotation(from_euler_degrees([dice.roll(1440) as f32 / 4.0, 0.0, 0.0]));
    Object::world().holding(Local { position, rotation, scale: vec3(1.0, 1.0, 1.0) })
}

#[test]
fn a_stream_pushes_back_from_what_it_meets() {
    compare("AddForceByRay", |dice, told| {
        dice.roll(1_000_000);
        stand(dice);
        let stands = dice.chance();
        let is_carried = !stands || dice.chance();
        let own = AddForceByRay { range: 1.0 + share(dice, 4.0), force: dice.roll(900) as f32 / 7.0 };
        for _ in 0..20 {
            let place = stand(dice);
            let mut gravity = if stands { share(dice, 4.0) } else { 0.0 };
            let is_met = !dice.one_in(3);
            let at = spot(dice);
            if let Some(push) = own.update(&place, is_met.then_some(at), stands.then_some(&mut gravity)) {
                let pushed = if is_carried { "fighter" } else { "torso" };
                told.say(format_args!("pushes {pushed} {} 0", words(push)));
            }
            told.say(word(gravity));
        }
    });
}

fn tell_the_motions(joint: &Joint, told: &mut Answers) {
    let number = |motion: Motion| match motion {
        Motion::Locked => 0,
        Motion::Limited => 1,
        Motion::Free => 2,
    };
    for (kind, motions) in [("", joint.linear), ("angular", joint.angular)] {
        for (axis, motion) in ["X", "Y", "Z"].into_iter().zip(motions) {
            let axis = if kind.is_empty() { axis.to_lowercase() } else { axis.into() };
            told.say(format_args!("{kind}{axis}Motion {}", number(motion)));
        }
    }
}

#[test]
fn each_body_is_tied_to_the_one_before_it() {
    compare("AddJoints", |dice, told| {
        dice.roll(1_000_000);
        let drawn = share(dice, 0.3);
        let own = AddJoints { break_force: dice.of(&[AddJoints::default().break_force, drawn]) };
        let rigs = dice.some(0, 4, |_, at| at).len();
        let joints = own.start(rigs);
        for joint in &joints {
            tell_the_motions(joint, told);
            let force = word(joint.break_force.expect("it breaks"));
            told.say(format_args!("breaks at {force}"));
            told.say(format_args!("tears at {force}"));
            told.say(format_args!("projectionMode {}", i32::from(joint.projection_distance.is_some())));
        }
        let tied = joints.iter().filter_map(|joint| joint.connected).map(|to| format!("part {to}"));
        let all: Vec<_> = (rigs > 0).then(|| "free".to_string()).into_iter().chain(tied).collect();
        told.say(all.join(" "));
    });
}

#[test]
fn dust_flies_ten_times_a_second_at_most() {
    compare("CollisionParticle", |dice, told| {
        dice.roll(1_000_000);
        let mut own = CollisionParticle::default();
        for _ in 0..20 {
            own.update(dice.of(&[1.0 / 64.0, 1.0 / 60.0, 0.1]));
            let point = dice.chance().then(|| spot(dice));
            if let Some(at) = point.and_then(|point| own.on_collision_stay(point)) {
                told.say(format_args!("bleeds {} {}", CollisionParticle::COUNT, words(at)));
            }
        }
    });
}

#[test]
fn a_door_goes_online_once_until_that_fails() {
    compare("GoOnlineWhenTouched", |dice, told| {
        dice.roll(1_000_000);
        let mut own = GoOnlineWhenTouched::default();
        for _ in 0..10 {
            let what = dice.roll(4);
            told.say(what);
            if what == 0 {
                own.connection_failed();
            } else if own.on_collision_enter(what != 1) {
                told.say("joins");
            }
        }
    });
}

#[test]
fn particles_play_where_they_are_moved_to() {
    compare("PlayParticles", |dice, told| {
        dice.roll(1_000_000);
        let mut names = if dice.chance() { vec!["root".to_string()] } else { vec![] };
        names.extend(dice.some(0, 3, |_, at| format!("part {at}")));
        let mut own = PlayParticles { parts: (0..names.len()).collect(), ..PlayParticles::default() };
        for _ in 0..6 {
            let played = if dice.chance() { own.move_and_go(spot(dice)) } else { own.go() };
            for part in played {
                let with_the_first_below = usize::from(names[*part] == "root");
                names[*part..]
                    .iter()
                    .take(1 + with_the_first_below)
                    .for_each(|name| told.say(format_args!("plays {name}")));
            }
            told.say(words(own.position));
        }
    });
}

#[test]
fn an_animation_calls_its_two_events() {
    compare("PlayParticlesFromAnimation", |dice, told| {
        dice.roll(1_000_000);
        let own = PlayParticlesFromAnimation { event1: "one", event2: "two" };
        for _ in 0..6 {
            told.say(if dice.chance() { own.play1() } else { own.play2() });
        }
    });
}

#[test]
fn particles_that_do_not_remove_themselves_are_set_free() {
    compare("SetPArticlesFree", |dice, told| {
        dice.roll(1_000_000);
        let removes_itself = dice.some(0, 4, |dice, _| dice.one_in(3));
        let free = SetParticlesFree::go(&removes_itself);
        for part in 0..removes_itself.len() {
            let own: Vec<_> = free.iter().filter(|own| own.part == part).collect();
            let seconds = list(own.iter().map(|own| word(own.removed_after_seconds)));
            told.say(format_args!("part {part} {} {seconds}", yes(!own.is_empty())));
        }
    });
}
