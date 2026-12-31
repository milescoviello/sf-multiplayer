use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Result, UnityRandom};
use sf_physics::math::Vec3;

use super::check_for_ground_collision::CheckForGroundCollision;
use super::fighter::rig::{DOWN, length};
use super::fighter::{Event, Fighter};
use super::{Clips, FromScript, count};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CharacterInformation {
    pub is_grounded: bool,
    pub is_dead: bool,
    pub since_grounded: f32,
    pub since_wall: f32,
    pub since_jumped: f32,
    pub shortest_distance_from_head_to_ground: f32,
    pub since_fallen: f32,
    pub left_side_forward: bool,
    pub is_being_grabbed: bool,
    pub since_grabbed: f32,
    pub since_thrown: f32,
    pub pace_state: i64,
    pub always_stand: bool,
    pub wall_normal: Vec3,
    pub ground_checkers: Vec<CheckForGroundCollision>,
    pub(crate) land_position: Vec3,
    pub land_clips: i32,
}

impl FromScript for CharacterInformation {
    const SCRIPT: &'static str = "CharacterInformation";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            since_wall: values.number("sinceWall")?,
            since_fallen: values.number("sinceFallen")?,
            since_thrown: values.number("sinceThrown")?,
            pace_state: values.integer("paceState")?,
            always_stand: values.flag("alwaysStand")?,
            land_clips: count(values, "landClips")?,
            ..Self::default()
        })
    }
}

impl CharacterInformation {
    pub(crate) fn start(&mut self, rigidbodies: usize) {
        self.ground_checkers = vec![CheckForGroundCollision::default(); rigidbodies];
    }

    pub(crate) fn fixed_update(fighter: &mut Fighter, random: &mut UnityRandom, head: Vec3, seconds: f32) {
        const FALLEN_FOR_GOOD: f32 = -10.0;
        const LANDS_HARD_AFTER: f32 = 0.4;
        let info = &mut fighter.info;
        if info.is_dead {
            info.since_fallen = FALLEN_FOR_GOOD;
        }
        info.check_if_grounded(head);
        info.since_fallen += seconds;
        info.since_jumped += seconds;
        info.since_wall += seconds;
        info.since_grabbed = if info.is_being_grabbed { 0.0 } else { info.since_grabbed + seconds };
        info.since_grabbed += seconds;
        info.since_thrown += seconds;
        if !info.is_grounded {
            info.since_grounded += seconds;
            return;
        }
        if info.since_grounded > LANDS_HARD_AFTER {
            fighter.events.push(Event::Landed(info.land_position));
            fighter.play_one_shot(random, Clips::Lands, fighter.info.land_clips, 0.4);
            fighter.shakes.push(DOWN * 0.01);
        }
        fighter.info.since_grounded = 0.0;
    }

    pub fn fall(&mut self, time: f32) {
        self.since_fallen = -time;
    }

    fn check_if_grounded(&mut self, head: Vec3) {
        const JUST_JUMPED: f32 = 0.2;
        self.is_grounded = false;
        for checker in self.ground_checkers.iter().filter(|checker| checker.is_grounded) {
            let distance = length(head - checker.collision_position);
            if distance < self.shortest_distance_from_head_to_ground || !self.is_grounded {
                self.shortest_distance_from_head_to_ground = distance;
                self.land_position = checker.collision_position;
            }
            if self.since_jumped > JUST_JUMPED {
                self.is_grounded = true;
            }
        }
        if self.always_stand {
            self.is_grounded = true;
        }
    }
}
