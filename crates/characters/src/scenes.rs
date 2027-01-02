use sf_maps::{NodeId, StartScene};
use sf_physics::BodyId;
use sf_physics::math::Vec3;
use sf_stage::{Level, ShrinkOverTime, Stage};
use std::cmp::Reverse;
use std::iter;

use crate::fighter::{Brawl, Fighter};
use crate::levels::{MAP, News};
use crate::shots::Volley;

pub const START: u64 = u64::MAX;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Shrinks {
    Level(u64),
    Device(u64),
    Loose(BodyId),
    HeldBy(usize),
}

impl Brawl {
    pub fn open_the_start_scene(&mut self, stage: &mut Stage, start: &StartScene) {
        let luck = self.luck();
        let Some(camera) = &start.camera else {
            self.levels.insert(START, Level::new(stage, &start.tree, luck));
            return;
        };
        let (level, bodies) = Level::new_with(stage, &start.tree, &camera.base, luck);
        self.levels.insert(START, level);
        self.follow_with_the_camera(stage, camera, bodies);
    }

    pub fn open_the_start_scene_without_its_room(&mut self, stage: &mut Stage, start: &StartScene) {
        let mut scene = start.tree.clone();
        let mut switch = |nodes: &[NodeId], on: bool| {
            for node in nodes {
                scene.nodes[*node as usize].active = on;
            }
        };
        switch(&start.under_the_manager, false);
        switch(&start.enabled_on_start, true);
        switch(&start.disabled_on_start, false);
        let level = Level::new(stage, &scene, self.luck());
        self.levels.insert(START, level);
    }

    pub fn set_the_map_aside(&mut self) -> Option<u64> {
        let map = self.levels.remove(&MAP)?;
        self.levels_spawned += 1;
        self.levels.insert(self.levels_spawned, map);
        Some(self.levels_spawned)
    }

    pub fn unload(&mut self, stage: &mut Stage, level: u64) {
        if let Some(mut level) = self.levels.remove(&level) {
            let abilities =
                (0..level.tree.nodes.len()).filter_map(|node| level.weapon_lying_at(node)?.send_the_movement_ability);
            self.news.extend(abilities.map(|ability| News::BossWeaponIsGone { ability }));
            level.leave(stage);
        }
    }

    pub fn shrink_what_goes_with_the_level(&mut self, stage: &mut Stage) {
        self.shrinks_since = Some(stage.next_in_the_order_of_updates());
        let loose = self.loose.values_mut().map(|loose| &mut loose.shrinks);
        for shrinks in loose.chain(self.empties.values_mut().map(|empty| &mut empty.shrinks)) {
            *shrinks = Some(ShrinkOverTime::default());
        }
        self.fighters.iter_mut().for_each(Fighter::shrink_what_goes_with_the_level);
        self.devices.values_mut().for_each(|device| device.level.shrink_what_goes_with_the_level());
        let volleys = self.volleys.iter_mut().filter(|volley| volley.goes_with_the_level);
        volleys.for_each(Volley::start_to_shrink);
        self.levels.values_mut().for_each(Level::shrink_what_goes_with_the_level);
    }

    /// The engine finds the newest objects first and those of a scene last, and lets them shrink in that order. What lies
    /// still wakes as it shrinks, and the numbers of its contacts follow from who wakes first.
    pub(crate) fn go_on_shrinking(&mut self, stage: &mut Stage, seconds: f32) {
        let first_made = |bodies: &mut dyn Iterator<Item = BodyId>| bodies.map(|body| stage.scene.made_as(body)).min();
        let of_a_level = |level: &Level| level.is_shrinking().then(|| first_made(&mut level.bodies()));
        let loose = self.loose.values().filter_map(|own| own.shrinks.as_ref().map(|_| own.body));
        let empties = self.empties.iter().filter_map(|(body, own)| own.shrinks.as_ref().map(|_| *body));
        let loose = loose.chain(empties).map(|body| (first_made(&mut iter::once(body)), Shrinks::Loose(body)));
        let devices = self.devices.iter().filter_map(|(id, own)| Some((of_a_level(&own.level)?, Shrinks::Device(*id))));
        let levels = self.levels.iter().filter_map(|(id, own)| Some((of_a_level(own)?, Shrinks::Level(*id))));
        let fighters = self.fighters.iter().enumerate().filter(|(_, fighter)| fighter.has_something_that_shrinks());
        let held =
            fighters.map(|(index, fighter)| (first_made(&mut fighter.bodies.iter().copied()), Shrinks::HeldBy(index)));
        let mut things: Vec<(Option<usize>, Shrinks)> = loose.chain(devices).chain(levels).chain(held).collect();
        things.sort_by_key(|(made_as, _)| Reverse(*made_as));
        for (_, thing) in things {
            match thing {
                Shrinks::Loose(body) => self.shrink_the_loose(stage, body, seconds),
                Shrinks::HeldBy(index) => {
                    let is_one_gone = self.fighters[index].go_on_shrinking(stage, seconds);
                    self.vanishing.extend(is_one_gone.then_some(thing));
                }
                Shrinks::Device(id) => {
                    if let Some(device) = self.devices.get_mut(&id) {
                        device.level.go_on_shrinking(stage, seconds);
                        self.vanishing.extend(device.level.is_leaving().then_some(thing));
                    }
                }
                Shrinks::Level(id) => {
                    if let Some(level) = self.levels.get_mut(&id) {
                        level.go_on_shrinking(stage, seconds);
                        self.vanishing.extend(level.is_leaving().then_some(thing));
                    }
                }
            }
        }
    }

    /// What a script destroys is there until the frame ends, and then the engine frees the numbers in the order of the
    /// calls.
    pub(crate) fn let_vanish(&mut self, stage: &mut Stage) {
        for thing in std::mem::take(&mut self.vanishing) {
            let level = match thing {
                Shrinks::Loose(body) => {
                    self.take_away(stage, body);
                    continue;
                }
                Shrinks::HeldBy(index) => {
                    self.fighters[index].lose_what_is_gone(stage);
                    continue;
                }
                Shrinks::Device(id) => self.devices.get_mut(&id).map(|device| &mut device.level),
                Shrinks::Level(id) => self.levels.get_mut(&id),
            };
            if let Some(level) = level {
                level.remove_what_leaves(stage);
            }
        }
    }

    pub fn lets_them_act(&self) -> bool {
        !self.is_paused && (self.is_fight_on || self.is_in_the_menu)
    }

    /// The game ends a fight inside the hit that decides it, so nothing hurts the winner in the rest of that step.
    pub fn takes_damage(&self) -> bool {
        self.is_in_the_menu || self.is_fight_on && !(self.ends_with_the_last_one && self.is_decided())
    }

    /// The last death of a match empties the list inside the hit, and a black hole that dealt it goes on with an empty one.
    pub(crate) fn forget_the_spawned_weapons_if_it_is_over(&mut self) {
        if self.ends_with_the_last_one && self.is_decided() {
            self.spawned_weapons.clear();
        }
    }

    fn is_decided(&self) -> bool {
        let present = || self.fighters.iter().filter(|fighter| fighter.is_here());
        present().any(|fighter| fighter.info.is_dead) && present().filter(|fighter| !fighter.info.is_dead).count() <= 1
    }

    pub fn place_of_the_level(&self, level: u64, node: usize) -> Option<Vec3> {
        Some(self.levels.get(&level)?.place_of(node).position)
    }
}
