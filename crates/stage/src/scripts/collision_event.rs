use sf_maps::{AcceptedCollisions, Call};

use super::{Script, Touch};
use crate::moment::Moment;

#[derive(Clone)]
pub struct CollisionEvent {
    pub event: Vec<Call>,
    pub must_life_for_seconds_before_collision: f32,
    pub accepted_collisions: AcceptedCollisions,
    pub done: bool,
}

impl Script for CollisionEvent {
    fn update(&mut self, moment: &mut Moment) {
        self.must_life_for_seconds_before_collision -= moment.seconds;
    }

    fn on_collision_enter(&mut self, moment: &mut Moment, touch: &Touch) {
        let by_a_person = touch.by_a_person(moment).is_some();
        if !self.done
            && self.must_life_for_seconds_before_collision <= 0.0
            && (self.accepted_collisions != AcceptedCollisions::NonPlayer || !by_a_person)
            && (self.accepted_collisions != AcceptedCollisions::Player || by_a_person)
        {
            self.done = true;
            moment.asked.extend(self.event.iter().cloned());
        }
    }
}
