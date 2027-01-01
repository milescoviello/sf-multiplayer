use sf_maps::Part;
use sf_physics::math::Vec3;
use sf_stage::{Level, Stage};

use crate::anatomy::Limb;
use crate::fighter::{Brawl, Event};
use crate::health_handler::{Damage, HealthHandler};
use crate::levels::MAP;

pub(crate) fn all_of(level: &Level) -> Vec<usize> {
    let nodes = level.tree.nodes.iter().enumerate();
    let floors = nodes.filter(|(_, node)| node.parts.iter().any(|part| matches!(part, Part::KillingFloor)));
    floors.map(|(node, _)| node).collect()
}

impl Brawl {
    pub(crate) fn pass_the_killing_floors(&mut self, stage: &mut Stage) {
        let map = self.levels.get(&MAP);
        let floors = self.killing_floors.iter().filter_map(|node| {
            let map = map.filter(|map| map.is_active(*node))?;
            Some(map.place_of(*node).position)
        });
        for floor in floors.collect::<Vec<_>>() {
            self.kill_the_first_below(stage, floor);
        }
    }

    /// Killing a player changes the list that the game walks through here, and its walk ends with an exception.
    fn kill_the_first_below(&mut self, stage: &mut Stage, floor: Vec3) {
        const DEADLY: f32 = 200.0;
        for index in 0..self.fighters.len() {
            let own = &self.fighters[index];
            let Some(torso) = own.bodies.get(Limb::Torso as usize) else { continue };
            let is_below = stage.scene.place_of_the_object(*torso).position.y < floor.y;
            if own.info.is_dead || !own.controller.has_control || !is_below {
                continue;
            }
            HealthHandler::take_damage(self, stage, index, Damage::by_nobody(DEADLY));
            if self.fighters[index].events.iter().any(|event| matches!(event, Event::Died)) {
                return;
            }
        }
    }
}
