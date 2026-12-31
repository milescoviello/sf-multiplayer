use sf_maps::AreaSpawner;
use sf_physics::math::{Transform, vec3};
use sf_physics::unity::{from_euler_degrees, stored_rotation};

use super::Script;
use crate::level::Happening;
use crate::moment::Moment;
use crate::vector;

#[derive(Clone)]
pub struct SpawnObjectInRandomRange {
    own: AreaSpawner,
    counter: f32,
    start_counter: f32,
}

impl SpawnObjectInRandomRange {
    pub fn new(own: &AreaSpawner) -> Self {
        Self { own: own.clone(), counter: 0.0, start_counter: 0.0 }
    }
}

impl Script for SpawnObjectInRandomRange {
    fn update(&mut self, moment: &mut Moment) {
        if !moment.is_fight_on && !self.own.always {
            return;
        }
        self.start_counter += moment.seconds;
        if self.start_counter < 1.5 {
            return;
        }
        self.counter += moment.seconds;
        if self.counter <= self.own.cooldown {
            return;
        }
        self.counter = -moment.draw([0.0, self.own.random_cooldown]);
        let from = if self.own.at_node { moment.position(moment.node) } else { vector(self.own.center) };
        let [x, y, z] = self.own.spread.map(|random_spawn| moment.draw([-random_spawn, random_spawn]));
        if moment.is_guest() {
            return;
        }
        let is_turned = moment.is_online() || self.own.turns;
        let rotation = if is_turned { moment.draw_whole([-360, 360]) } else { 0.0 };
        let degrees = vec3(rotation, 0.0, 0.0);
        let turned = from_euler_degrees(degrees.to_array());
        let rotation = if moment.is_online() { turned } else { stored_rotation(turned) };
        moment.happened.push(Happening::Spawn {
            spawnable: self.own.spawnable,
            place: Transform { position: from + vec3(x, y, z), rotation },
            degrees,
            is_shared: self.own.sync_position,
            removed_off_screen: self.own.removed_off_screen && !moment.is_online(),
        });
    }
}
