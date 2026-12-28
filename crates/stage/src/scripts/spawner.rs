use sf_maps::{AreaSpawner, CallAction, EffectId};
use sf_physics::math::{Quat, Transform, vec3};
use sf_physics::unity::from_euler_degrees;

use super::Script;
use crate::level::{Happening, Moment};
use crate::vector;

#[derive(Clone)]
pub struct Spawner {
    pub spawnable: u16,
    pub start_delay: f32,
    pub rate: f32,
    pub random: f32,
    pub counter: f32,
    pub left: i32,
    pub is_shared: bool,
}

impl Script for Spawner {
    fn update(&mut self, moment: &mut Moment) {
        if !moment.is_fight_on && !moment.is_in_the_menu {
            return;
        }
        self.start_delay -= moment.seconds;
        if self.start_delay > 0.0 {
            return;
        }
        self.counter += moment.seconds;
        if self.counter > self.rate && self.left > 0 {
            self.left -= 1;
            self.counter = -moment.draw([0.0, self.random]);
            let (spawnable, is_shared) = (self.spawnable, self.is_shared);
            moment.happened.push(Happening::Spawn { spawnable, place: moment.object().place(), is_shared });
        }
    }
}

#[derive(Clone)]
pub struct Area {
    pub spawner: AreaSpawner,
    pub age: f32,
    pub counter: f32,
}

impl Script for Area {
    fn update(&mut self, moment: &mut Moment) {
        const WARM_UP_SECONDS: f32 = 1.5;
        if !moment.is_fight_on && !self.spawner.always {
            return;
        }
        self.age += moment.seconds;
        if self.age < WARM_UP_SECONDS {
            return;
        }
        self.counter += moment.seconds;
        if self.counter <= self.spawner.cooldown {
            return;
        }
        self.counter = -moment.draw([0.0, self.spawner.random_cooldown]);
        let from = if self.spawner.at_node { moment.position(moment.node) } else { vector(self.spawner.center) };
        let [x, y, z] = self.spawner.spread.map(|spread| moment.draw([-spread, spread]));
        let turns = self.spawner.turns || moment.is_online;
        let turned = if turns { moment.draw([-360.0, 360.0]).floor() } else { 0.0 };
        moment.happened.push(Happening::Spawn {
            spawnable: self.spawner.spawnable,
            place: Transform { position: from + vec3(x, y, z), rotation: from_euler_degrees([turned, 0.0, 0.0]) },
            is_shared: self.spawner.sync_position,
        });
    }
}

#[derive(Clone)]
pub struct Fuse {
    pub seconds_left: f32,
    pub is_burning: bool,
    pub is_done: bool,
    pub removes_self: bool,
    pub rotation: Option<Quat>,
    pub makes: Option<EffectId>,
}

impl Fuse {
    fn go_off(&mut self, moment: &mut Moment) {
        if std::mem::replace(&mut self.is_done, true) {
            return;
        }
        let place = moment.object().place();
        let place = Transform { rotation: self.rotation.unwrap_or(place.rotation), ..place };
        let by = moment.node;
        moment.happened.extend(self.makes.map(|effect| Happening::Make { effect, place, by }));
        if self.removes_self {
            moment.destroy(moment.node);
        }
    }
}

impl Script for Fuse {
    fn update(&mut self, moment: &mut Moment) {
        if self.is_burning {
            self.seconds_left -= moment.seconds;
            if self.seconds_left < 0.0 {
                self.go_off(moment);
            }
        }
    }

    fn called(&mut self, action: CallAction, moment: &mut Moment) {
        match action {
            CallAction::StartCounting => self.is_burning = true,
            CallAction::Spawn => self.go_off(moment),
            _ => {}
        }
    }
}
