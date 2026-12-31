use sf_maps::UnityRandom;
use sf_physics::math::{Vec3, vec3};
use sf_unused_scripts::boss_behaviour::{Behaviour, BehaviourEvents, BossBehaviour, EventDelayType};
use sf_unused_scripts::god::{Deed, God, GodText, InsideUnitSphere};

use crate::answers::{Answers, compare, list, yes};
use crate::dice::Dice;

pub fn word(value: f32) -> String {
    format!("{:08x}", (value + 0.0).to_bits())
}

pub fn words(value: Vec3) -> String {
    value.to_array().map(word).join(",")
}

pub fn share(dice: &mut Dice, parts: f32) -> f32 {
    dice.roll(17) as f32 / parts
}

fn somewhere(dice: &mut Dice) -> Vec3 {
    let y = dice.roll(17) as f32 / 8.0;
    vec3(0.0, y, dice.roll(17) as f32 / 4.0)
}

fn event(dice: &mut Dice, number: usize) -> BehaviourEvents {
    let kind = [EventDelayType::Start, EventDelayType::End, EventDelayType::Count][dice.roll(3) as usize];
    BehaviourEvents { event_delay_type: kind, event_delay: share(dice, 16.0), behaviour_event: number }
}

fn behaviour(dice: &mut Dice, at: u32) -> Behaviour {
    Behaviour {
        time_needed_to_complete: share(dice, 16.0),
        target_position: dice.of(&[None, Some(0), Some(1)]),
        distance_to_point_allowed: share(dice, 4.0),
        loops: dice.roll(3) as i32,
        loop_points: 0,
        events: dice.some(0, 3, |dice, number| event(dice, (at * 10 + number) as usize)),
    }
}

fn tell_the_events(own: &mut BossBehaviour, told: &mut Answers) {
    own.invoked.drain(..).for_each(|event| told.say(format_args!("event {event:02}")));
}

#[test]
fn a_boss_goes_from_one_behaviour_to_the_next_as_in_the_game() {
    compare("BossBehaviour", |dice, told| {
        dice.roll(1_000_000);
        let mut own = BossBehaviour::start(dice.some(1, 4, behaviour));
        told.say("attaches boss");
        tell_the_events(&mut own, told);
        let [mut torso, mut places] = [[Vec3::ZERO; 2]; 2];
        for _ in 0..40 {
            let seconds = dice.of(&[1.0 / 64.0, 0.125, 0.25]);
            for place in torso[..1].iter_mut().chain(&mut places) {
                if dice.one_in(4) {
                    *place = somewhere(dice);
                }
            }
            own.update(torso[0], &places, seconds);
            tell_the_events(&mut own, told);
            let target = own.behaviour_target.map_or("nowhere", |target| ["here", "there"][target]);
            let counter = word(own.time_needed_to_complete_counter);
            let loops = list(own.behaviours.iter().map(|own| own.loop_points));
            told.say(format_args!("{} {counter} {target} {loops}", own.current_behaviour));
        }
    });
}

struct Drawn<'a>(&'a mut Dice);

impl InsideUnitSphere for Drawn<'_> {
    fn inside_unit_sphere(&mut self, _: &mut UnityRandom) -> Vec3 {
        let [x, y, z] = std::array::from_fn(|_| self.0.roll(9) as f32);
        vec3(x, y, z) * 0.125
    }
}

fn tell_the_deed(deed: &Deed, force: &mut Vec3, told: &mut Answers) {
    let bleeds = |count: i32| format!("bleeds {count} {}", words(Vec3::ZERO));
    match deed {
        Deed::Voice(voice) => told.say(format_args!("plays god voice {voice} {}", word(1.0))),
        Deed::Shake(shake) => told.say(format_args!("shakes {}", words(*shake))),
        Deed::Burst { start_size, count } => {
            told.say(format_args!("starts at {}", word(*start_size)));
            told.say(bleeds(*count));
        }
        Deed::RingBurst(count) | Deed::RingBurstSmall(count) => told.say(bleeds(*count)),
        Deed::Animation => told.say("animates"),
        Deed::WeaponSpawnParticles => told.say("plays weapon"),
        Deed::Item { use_gravity, more_force, .. } => {
            told.say(format_args!("falls {}", yes(*use_gravity)));
            *force += *more_force;
        }
        Deed::ParticlesStop => told.say("stops weapon"),
        Deed::StartLevelEvent => told.say("the level starts"),
    }
}

fn text(dice: &mut Dice, at: u32) -> GodText {
    GodText { texts: format!("text {at}"), importance: share(dice, 8.0), delay: share(dice, 4.0) }
}

#[test]
fn a_god_greets_the_players_and_hands_them_a_weapon_as_in_the_game() {
    compare("God", |dice, told| {
        let mut random = UnityRandom::new(dice.roll(1_000_000) as i32);
        let names = dice.some(0, 4, |_, at| format!("name {at}"));
        let texts = dice.some(0, 3, text);
        let [red, green, blue] = std::array::from_fn(|_| share(dice, 16.0));
        let voices = dice.some(1, 4, |_, at| at).len() as i32;
        let mut force = somewhere(dice);
        let mut own = God::start(names, texts, voices, [red, green, blue, 1.0]);
        let mut fly_up_after = None;
        for _ in 0..60 {
            let seconds = dice.of(&[1.0 / 64.0, 0.125, 0.5]);
            for deed in own.update(&mut random, &mut Drawn(dice), seconds) {
                if let Deed::Item { fly_up_after: after, .. } = deed {
                    fly_up_after = Some(after);
                }
                tell_the_deed(&deed, &mut force, told);
            }
            let numbers = [own.text_color[0], own.text_color[3], own.battle_volume, own.calm_volume];
            told.say(format_args!("{} {}", own.text, numbers.map(word).join(" ")));
        }
        if let Some(after) = fly_up_after {
            told.say(format_args!("item(Clone) {} {}", word(after), words(force)));
        }
    });
}
