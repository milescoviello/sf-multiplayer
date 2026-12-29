use glam::Vec2;
use sf_characters::{HealthHandler, KILLING_BLOW};
use sf_physics::math::{Vec3, vec3};

use crate::objects::Thing;
use crate::track::Track;
use crate::update::{PlayerUpdate, Shot};
use crate::world::World;

pub(crate) struct Seat {
    pub fighter: usize,
    track: Track,
}

fn flat(place: Vec3) -> Vec2 {
    Vec2::new(place.y, place.z)
}

fn upright([y, z]: [f32; 2]) -> Vec3 {
    vec3(0.0, y, z)
}

impl World {
    pub fn hear(&mut self, slot: u8, update: &PlayerUpdate) {
        if self.map.is_none() {
            return;
        }
        if !self.seats.contains_key(&slot) {
            let joined = self.brawl.join(&mut self.stage, upright(update.place));
            let Some(fighter) = joined else { return };
            self.seats.insert(slot, Seat { fighter, track: Track::default() });
        }
        let Some(seat) = self.seats.get_mut(&slot) else { return };
        let fighter = &mut self.brawl.fighters[seat.fighter];
        if fighter.info.is_dead {
            return;
        }
        seat.track.hear(update.place.into(), update.sent, self.now);
        fighter.hear(update.report);
        if !self.brawl.is_fight_on {
            let away = Vec2::from(update.place) - flat(fighter.middle(&self.stage.scene));
            fighter.shift(&mut self.stage.scene, upright(away.into()));
        }
    }

    pub fn shoot(&mut self, slot: u8, weapon: u8, shots: &[Shot]) {
        const NO_OBJECT: u16 = u16::MAX;
        let Some(fighter) = self.seats.get(&slot).map(|seat| seat.fighter) else { return };
        if !self.brawl.is_fight_on || self.brawl.anatomy.armory.get(usize::from(weapon)).is_none() {
            return;
        }
        for shot in shots {
            let (from, toward) = (upright(shot.from), upright(shot.toward));
            self.brawl.fighters[fighter].recoil(&self.brawl.anatomy, &mut self.stage.scene, toward);
            let made = self.brawl.fire(&mut self.stage, fighter, usize::from(weapon), from, toward);
            if let Some(device) = made.filter(|_| shot.object != NO_OBJECT) {
                self.object_ids.reserve(shot.object);
                self.follow(shot.object, Thing::Device(device));
            }
        }
    }

    pub fn kill_player(&mut self, slot: u8) {
        if let Some(fighter) = self.seats.get(&slot).map(|seat| seat.fighter) {
            HealthHandler::take_damage_from_network(&mut self.brawl, &mut self.stage, fighter, KILLING_BLOW, None);
        }
    }

    pub fn remove_player(&mut self, slot: u8) {
        if let Some(seat) = self.seats.remove(&slot) {
            self.brawl.leave(&mut self.stage, seat.fighter);
        }
    }

    pub(crate) fn correct_the_players(&mut self) {
        for seat in self.seats.values() {
            let fighter = &mut self.brawl.fighters[seat.fighter];
            if fighter.info.is_dead {
                continue;
            }
            let by = seat.track.correction(flat(fighter.middle(&self.stage.scene)), self.now);
            if by != Vec2::ZERO {
                fighter.shift(&mut self.stage.scene, upright(by.into()));
            }
        }
    }

    pub(crate) fn slot_of(&self, fighter: usize) -> Option<u8> {
        self.seats.iter().find(|(_, seat)| seat.fighter == fighter).map(|(slot, _)| *slot)
    }
}
