use sf_maps::{NodeId, StartScene, Tree};
use sf_physics::math::Vec3;
use sf_stage::{Level, ShrinkOverTime, Stage};

use crate::fighter::Brawl;
use crate::levels::MAP;

pub const START: u64 = u64::MAX;

impl Brawl {
    pub fn open_the_start_scene(&mut self, stage: &mut Stage, scene: &Tree) {
        let level = Level::new(stage, scene, self.luck());
        self.levels.insert(START, level);
    }

    /// The first map blows the room away. The walls beside the plane of the fight stay for the whole game, and those at
    /// its edges are off until the first fight.
    pub fn open_the_start_scene_without_its_room(&mut self, stage: &mut Stage, start: &StartScene, has_begun: bool) {
        let mut scene = start.tree.clone();
        let mut switch = |nodes: &[NodeId], on: bool| {
            for node in nodes {
                scene.nodes[*node as usize].active = on;
            }
        };
        switch(&start.under_the_manager, false);
        if has_begun {
            switch(&start.enabled_on_start, true);
            switch(&start.disabled_on_start, false);
        }
        self.open_the_start_scene(stage, &scene);
    }

    pub fn set_the_map_aside(&mut self) -> Option<u64> {
        let map = self.levels.remove(&MAP)?;
        self.levels_spawned += 1;
        self.levels.insert(self.levels_spawned, map);
        Some(self.levels_spawned)
    }

    pub fn unload(&mut self, stage: &mut Stage, level: u64) {
        if let Some(level) = self.levels.remove(&level) {
            level.leave(stage);
        }
    }

    pub fn shrink_what_goes_with_the_level(&mut self) {
        let loose = self.loose.values_mut().map(|loose| &mut loose.shrinks);
        for shrinks in loose.chain(self.empties.values_mut().map(|empty| &mut empty.shrinks)) {
            *shrinks = Some(ShrinkOverTime::default());
        }
        self.devices.values_mut().for_each(|device| device.level.shrink());
    }

    pub fn lets_them_act(&self) -> bool {
        !self.is_paused && (self.is_fight_on || self.is_in_the_menu)
    }

    /// The game ends a fight inside the hit that decides it, so nothing hurts the winner in the rest of that step.
    pub fn takes_damage(&self) -> bool {
        self.is_in_the_menu || self.is_fight_on && !(self.ends_with_the_last_one && self.is_decided())
    }

    fn is_decided(&self) -> bool {
        let present = || self.fighters.iter().filter(|fighter| !fighter.bodies.is_empty());
        present().any(|fighter| fighter.info.is_dead) && present().filter(|fighter| !fighter.info.is_dead).count() <= 1
    }

    pub fn place_of_the_level(&self, level: u64, node: usize) -> Option<Vec3> {
        Some(self.levels.get(&level)?.place_of(node).position)
    }
}
