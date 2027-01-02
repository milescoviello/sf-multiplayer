use sf_maps::{CallAction, DelayedSpawn, EffectId};
use sf_physics::math::{Quat, Transform};
use sf_physics::unity::from_euler_degrees;

use super::Script;
use crate::level::Happening;
use crate::moment::Moment;

#[derive(Clone)]
pub struct SpawnObjectAfterDelay {
    object_to_spawn: Option<EffectId>,
    seconds_before_spawn: f32,
    remove_self: bool,
    spawn_rotation: Option<Quat>,
    done: bool,
    dont_start_counting: bool,
}

impl SpawnObjectAfterDelay {
    pub fn start(own: &DelayedSpawn, moment: &mut Moment) -> Self {
        Self {
            object_to_spawn: own.makes,
            seconds_before_spawn: own.seconds * moment.random_value().unwrap_or(1.0),
            remove_self: own.removes_self,
            spawn_rotation: own.turned.map(from_euler_degrees),
            done: false,
            dont_start_counting: own.waits_for_start,
        }
    }

    fn start_counting(&mut self) {
        self.dont_start_counting = false;
    }

    fn spawn(&mut self, moment: &mut Moment) {
        if self.done {
            return;
        }
        self.done = true;
        let place = moment.object().place();
        let place = Transform { rotation: self.spawn_rotation.unwrap_or(place.rotation), ..place };
        let (by, hears_who_is_to_blame) = (moment.node, true);
        let made = self.object_to_spawn.map(|effect| Happening::Make { effect, place, by, hears_who_is_to_blame });
        moment.happened.extend(made);
        if self.remove_self {
            moment.destroy(moment.node);
        }
    }
}

impl Script for SpawnObjectAfterDelay {
    fn seconds_before_spawn(&self) -> Option<f32> {
        Some(self.seconds_before_spawn)
    }

    fn update(&mut self, moment: &mut Moment) {
        if !self.dont_start_counting {
            self.seconds_before_spawn -= moment.seconds;
            if self.seconds_before_spawn < 0.0 && !self.done {
                self.spawn(moment);
            }
        }
    }

    fn called(&mut self, action: CallAction, moment: &mut Moment) {
        match action {
            CallAction::StartCounting => self.start_counting(),
            CallAction::Spawn => self.spawn(moment),
            _ => {}
        }
    }
}
