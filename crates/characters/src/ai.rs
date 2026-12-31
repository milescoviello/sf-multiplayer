use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Result, UnityRandom};
use sf_physics::math::Vec3;
use sf_physics::script::{distance, dot, lerp};

use crate::FromScript;
use crate::fighter::Aim;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Player(usize),
    Gun(usize),
}

pub trait Surroundings {
    fn head(&self) -> Vec3;
    fn players(&self) -> Vec<usize>;
    fn is_dead(&self, player: usize) -> Option<bool>;
    fn newest_gun(&self) -> Option<usize>;
    fn place_of(&self, target: Target) -> Option<Vec3>;
    fn is_swinging(&self) -> bool;
    fn holds_a_gun(&self) -> Option<bool>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Acts {
    pub is_after_someone: bool,
    pub moves: Option<f32>,
    pub jumps: bool,
    pub attacks: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AI {
    pub reaction_time: f32,
    pub reaction_hit_reset: f32,
    pub range: f32,
    pub can_attack: bool,
    pub height_range: f32,
    pub preferred_range: f32,
    pub jump_offset: f32,
    pub targeting_smoothing: f32,
    pub velocity_smoothness: f32,
    pub go_for_guns: bool,
    pub attacking: bool,
    pub dont_aim_when_attacking: bool,
    pub start_attack_delay: f32,
    pub behaviour_target: Option<Vec3>,
    #[serde(skip)]
    pub target: Option<Target>,
    #[serde(skip)]
    pub target_information: Option<usize>,
    pub velocity: f32,
    pub counter: f32,
    pub reaction_counter: f32,
}

impl FromScript for AI {
    const SCRIPT: &'static str = "AI";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            reaction_time: values.number("reactionTime")?,
            reaction_hit_reset: values.number("reactionHitReset")?,
            range: values.number("range")?,
            can_attack: values.flag("canAttack")?,
            height_range: values.number("heightRange")?,
            preferred_range: values.number("preferredRange")?,
            jump_offset: values.number("jumpOffset")?,
            targeting_smoothing: values.number("targetingSmoothing")?,
            velocity_smoothness: values.number("velocitySmoothnes")?,
            go_for_guns: values.flag("goForGuns")?,
            attacking: values.flag("attacking")?,
            dont_aim_when_attacking: values.flag("dontAimWhenAttacking")?,
            start_attack_delay: values.number("startAttackDelay")?,
            ..Self::default()
        })
    }
}

impl Default for AI {
    fn default() -> Self {
        Self {
            reaction_time: 0.4,
            reaction_hit_reset: -0.5,
            range: 1.0,
            can_attack: true,
            height_range: f32::INFINITY,
            preferred_range: 0.0,
            jump_offset: 1.0,
            targeting_smoothing: 0.0,
            velocity_smoothness: 2.0,
            go_for_guns: true,
            attacking: false,
            dont_aim_when_attacking: false,
            start_attack_delay: 0.0,
            behaviour_target: None,
            target: None,
            target_information: None,
            velocity: 0.0,
            counter: 0.0,
            reaction_counter: 0.0,
        }
    }
}

fn is_nothing(vector: Vec3) -> bool {
    const NOTHING: f32 = 9.999_999_4e-11;
    dot(vector, vector) < NOTHING
}

fn smoothed(seconds: f32, smoothing: f32) -> f32 {
    const PER_SECOND: f64 = 5.0;
    (f64::from(seconds) * (PER_SECOND / f64::from(smoothing))) as f32
}

impl AI {
    pub fn set_stats(force_multiplier: f32, random: &mut UnityRandom) -> f32 {
        force_multiplier * random.between(0.5, 1.0)
    }

    pub fn update(
        &mut self,
        around: &impl Surroundings,
        aim: &mut Aim,
        random: &mut UnityRandom,
        seconds: f32,
    ) -> Acts {
        const FORGETS_AFTER: f32 = 1.0;
        self.start_attack_delay -= seconds;
        let place = self.behaviour_target.or_else(|| around.place_of(self.target?)).unwrap_or(Vec3::ZERO);
        if self.counter > FORGETS_AFTER {
            self.counter = random.between(-0.5, 0.5);
            self.target = None;
        }
        let is_dead = self.target_information.and_then(|player| around.is_dead(player));
        if is_nothing(place) || is_dead == Some(true) {
            if self.behaviour_target.is_none() {
                self.choose_a_target(around);
            }
            return Acts::default();
        }
        self.go_after(place, around, aim, seconds)
    }

    fn go_after(&mut self, place: Vec3, around: &impl Surroundings, aim: &mut Aim, seconds: f32) -> Acts {
        let head = around.head();
        if !self.dont_aim_when_attacking || !around.is_swinging() {
            if self.targeting_smoothing == 0.0 {
                aim.look_along(place - head);
            } else {
                aim.look_slowly_along(place - head, smoothed(seconds, self.targeting_smoothing));
            }
        }
        self.counter += seconds;
        let is_far = distance(head, place) > self.preferred_range;
        if is_far {
            for (is_there, velocity) in [(place.z < head.z, -1.0), (place.z > head.z, 1.0)] {
                if is_there {
                    self.run(velocity, seconds);
                }
            }
        }
        Acts {
            is_after_someone: true,
            moves: is_far.then_some(self.velocity),
            jumps: f64::from(place.y) > f64::from(head.y) + f64::from(self.jump_offset),
            attacks: self.attack(place, head, around.holds_a_gun(), seconds),
        }
    }

    fn run(&mut self, velocity: f32, seconds: f32) {
        self.velocity = if self.velocity_smoothness == 0.0 {
            velocity
        } else {
            lerp(self.velocity, velocity, smoothed(seconds, self.velocity_smoothness))
        };
    }

    fn attack(&mut self, place: Vec3, head: Vec3, holds_a_gun: Option<bool>, seconds: f32) -> bool {
        const REACTS_AFTER: f32 = 0.4;
        const REACTS_WITH_A_WEAPON_AFTER: f32 = 0.25;
        const RANGE_OF_A_GUN: f32 = 25.0;
        const RANGE_OF_A_BLADE: f32 = 2.0;
        self.attacking = self.behaviour_target.is_none() && self.can_attack && self.start_attack_delay < 0.0;
        if !self.attacking {
            return false;
        }
        self.reaction_time = if holds_a_gun.is_some() { REACTS_WITH_A_WEAPON_AFTER } else { REACTS_AFTER };
        let range = holds_a_gun.map_or(self.range, |is_a_gun| if is_a_gun { RANGE_OF_A_GUN } else { RANGE_OF_A_BLADE });
        let above = f64::from(place.y) - f64::from(head.y);
        if distance(head, place) < range && above < f64::from(self.height_range) {
            self.reaction_counter += seconds;
            let reacts = self.reaction_counter > self.reaction_time;
            if reacts {
                self.reaction_counter = 0.0;
            }
            return reacts;
        }
        if self.reaction_counter > 0.0 {
            self.reaction_counter -= seconds;
        }
        false
    }

    fn choose_a_target(&mut self, around: &impl Surroundings) {
        const FARTHEST: f32 = 100.0;
        const HIGHEST_GUN: f32 = 10.0;
        let gun = around.newest_gun().filter(|_| self.go_for_guns).map(Target::Gun);
        if gun.is_some_and(|gun| around.place_of(gun).is_some_and(|place| place.y < HIGHEST_GUN)) {
            self.target = gun;
            return;
        }
        let mut nearest = FARTHEST;
        for player in around.players() {
            let target = Target::Player(player);
            let Some(place) = around.place_of(target).filter(|_| around.is_dead(player) == Some(false)) else {
                continue;
            };
            let away = distance(around.head(), place);
            if away < nearest {
                (nearest, self.target, self.target_information) = (away, Some(target), Some(player));
            }
        }
    }
}
