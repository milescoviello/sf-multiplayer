use sf_physics::unity::euler_degrees;

use super::Script;
use crate::level::Happening;
use crate::moment::Moment;

#[derive(Clone)]
pub struct ObjectSpawner {
    pub object_to_spawn: u16,
    pub start_delay: f32,
    pub rate: f32,
    pub added_random: f32,
    pub counter: f32,
    pub allowed_spawns: i32,
    pub sync_position: bool,
}

impl Script for ObjectSpawner {
    fn update(&mut self, moment: &mut Moment) {
        if !moment.is_fight_on && !moment.is_in_the_menu {
            return;
        }
        self.start_delay -= moment.seconds;
        if self.start_delay > 0.0 {
            return;
        }
        self.counter += moment.seconds;
        if self.counter <= self.rate || self.allowed_spawns <= 0 {
            return;
        }
        self.allowed_spawns -= 1;
        self.counter = -moment.draw([0.0, self.added_random]);
        if moment.is_guest() {
            return;
        }
        let place = moment.object().place();
        moment.happened.push(Happening::Spawn {
            spawnable: self.object_to_spawn,
            place,
            degrees: euler_degrees(place.rotation),
            is_shared: self.sync_position,
            removed_off_screen: false,
        });
    }
}
