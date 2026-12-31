use sf_physics::math::Vec3;
use sf_physics::script::distance;
use sf_stage::{Coroutines, Yield};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventDelayType {
    Start,
    End,
    Count,
}

#[derive(Clone, Copy, Debug)]
pub struct BehaviourEvents {
    pub event_delay_type: EventDelayType,
    pub behaviour_event: usize,
    pub event_delay: f32,
}

#[derive(Clone, Debug)]
pub struct Behaviour {
    pub time_needed_to_complete: f32,
    pub target_position: Option<usize>,
    pub distance_to_point_allowed: f32,
    pub loops: i32,
    pub loop_points: i32,
    pub events: Vec<BehaviourEvents>,
}

impl Default for Behaviour {
    fn default() -> Self {
        Self {
            time_needed_to_complete: 0.0,
            target_position: None,
            distance_to_point_allowed: 2.0,
            loops: 0,
            loop_points: 0,
            events: vec![],
        }
    }
}

#[derive(Clone, Debug)]
pub struct BossBehaviour {
    pub behaviours: Vec<Behaviour>,
    pub current_behaviour: usize,
    pub time_needed_to_complete_counter: f32,
    pub behaviour_target: Option<usize>,
    pub invoked: Vec<usize>,
    coroutines: Coroutines<usize>,
}

impl BossBehaviour {
    pub fn start(behaviours: Vec<Behaviour>) -> Self {
        let mut made = Self {
            behaviours,
            current_behaviour: 0,
            time_needed_to_complete_counter: 0.0,
            behaviour_target: None,
            invoked: vec![],
            coroutines: Coroutines::default(),
        };
        made.set_behaviour();
        made
    }

    pub fn update(&mut self, torso: Vec3, places: &[Vec3], delta_time: f32) {
        self.coroutines.begin_a_frame(delta_time);
        if self.time_needed_to_complete_counter >= self.behaviours[self.current_behaviour].time_needed_to_complete {
            self.go_to_the_next();
            self.set_behaviour();
        }
        let own = &self.behaviours[self.current_behaviour];
        let is_there = |target: usize| {
            distance(places[target], torso) < self.behaviours[self.current_behaviour].distance_to_point_allowed
        };
        if own.target_position.is_none_or(is_there) {
            self.time_needed_to_complete_counter += delta_time;
        }
        let due = self.coroutines.due_after_the_updates();
        self.invoked.extend(due);
    }

    fn go_to_the_next(&mut self) {
        self.current_behaviour = (self.current_behaviour + 1) % self.behaviours.len();
        let own = &mut self.behaviours[self.current_behaviour];
        if own.loops <= own.loop_points {
            own.loop_points = 0;
        } else {
            own.loop_points += 1;
            self.current_behaviour = 0;
        }
    }

    fn set_behaviour(&mut self) {
        self.time_needed_to_complete_counter = 0.0;
        let own = &self.behaviours[self.current_behaviour];
        for event in &own.events {
            match event.event_delay_type {
                EventDelayType::Start => self.invoked.push(event.behaviour_event),
                EventDelayType::Count => {
                    self.coroutines.wait(Yield::WaitForSeconds(event.event_delay), event.behaviour_event);
                }
                EventDelayType::End => {
                    self.coroutines.wait(Yield::WaitForSeconds(own.time_needed_to_complete), event.behaviour_event);
                }
            }
        }
        self.behaviour_target = own.target_position;
    }
}
