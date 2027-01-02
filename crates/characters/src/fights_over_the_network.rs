use std::sync::Arc;

use sf_maps::Part;
use sf_physics::BodyId;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::{Object, from_euler_degrees};
use sf_stage::Stage;

use crate::answers::{Answers, compare, list, yes};
use crate::dice::Dice;
use crate::fighters_hurt_each_other::{bits, words};
use crate::fighting::Fighting;
use crate::puppet::{GUN, SWORD};
use crate::set_movement_ability::SetMovementAbility;
use crate::weapon::NetworkShot;
use crate::weapons_that_lie::{bring_the_fighters, rush, thrust};
use crate::{Aim, Brawl, Event, FightingState, MovementAbility, OneShot};

const SECONDS: f32 = 1.0 / 64.0;

pub(crate) fn spread(dice: &mut Dice) -> Vec3 {
    vec3(0.0, rush(dice), rush(dice))
}

pub(crate) fn way(dice: &mut Dice) -> Vec3 {
    let mut part = || (f64::from(dice.roll(201)) / 100.0 - 1.0) as f32;
    vec3(0.0, part(), part())
}

fn part_of(number: u32, most: i32) -> f32 {
    (number as i32 - most) as f32 / 100.0
}

fn package(dice: &mut Dice) -> NetworkShot {
    let from = vec3(0.0, part_of(dice.roll(3000), 1500), part_of(dice.roll(3000), 1500));
    let toward = vec3(0.0, part_of(dice.roll(201), 100), part_of(dice.roll(201), 100));
    NetworkShot { from, toward, sync_index: Some(dice.roll(900) as u16) }
}

struct Elsewhere {
    stage: Stage,
    brawl: Brawl,
}

impl Elsewhere {
    fn begin(dice: &mut Dice) -> Self {
        let (stage, mut brawl, _) = bring_the_fighters(dice);
        let armory = Arc::make_mut(&mut brawl.anatomy.armory);
        armory[SWORD] = armory[GUN].clone();
        for own in armory.iter_mut() {
            dice.chance();
            own.settings.is_energy_based = dice.chance();
            own.settings.spins_when_thrown = dice.chance();
            own.settings.start_bullets = i64::MAX;
            let parts = own.drop.iter_mut().flat_map(|tree| &mut tree.nodes).flat_map(|node| &mut node.parts);
            for part in parts.chain(own.tree.nodes.iter_mut().flat_map(|node| &mut node.parts)) {
                if let Part::Body(body) = part {
                    body.mass = 1.0;
                }
            }
        }
        let fighter = &mut brawl.fighters[0];
        fighter.block_handler.clips = 2;
        fighter.fighting.throws = dice.roll(3) as i32;
        fighter.fighting.counter = 0.0;
        fighter.controller.has_control = dice.chance();
        fighter.movement_ability.abilities =
            vec![MovementAbility { can_fly: false, fly_speed: 1.0, max_hp: 100.0, show_hp_bar: true }; 2];
        Self { stage, brawl }
    }

    fn weapon(&self) -> Option<usize> {
        self.brawl.fighters[0].held.as_ref().map(|held| held.weapon)
    }

    fn change_weapon(&mut self, index: u32, told: &mut Answers) {
        let before = self.weapon();
        let random = self.stage.random.clone();
        self.brawl.network_pick_up_weapon(&mut self.stage, 0, index.checked_sub(1).map(|weapon| weapon as usize));
        self.stage.random = random;
        self.tell_of_the_weapon(before, told);
    }

    fn tell_of_the_weapon(&self, before: Option<usize>, told: &mut Answers) {
        match self.weapon() {
            now if now == before => {}
            Some(weapon) => told.say(format_args!("picks up {weapon}")),
            None => told.say("disarms"),
        }
    }

    fn tell_of_the_sounds_and_shakes(&mut self, told: &mut Answers) {
        let own = &mut self.brawl.fighters[0];
        for event in std::mem::take(&mut own.events) {
            if let Event::PlayedOneShot(OneShot { chosen, volume, .. }) = event {
                told.say(format_args!("plays clip{chosen} {}", bits(volume)));
            }
        }
        for toward in std::mem::take(&mut own.shakes) {
            told.say(format_args!("shakes {}", words(toward)));
        }
    }

    fn set_fight_state(&mut self, state: u32, told: &mut Answers) {
        let stance =
            [FightingState::Idle, FightingState::Attacking, FightingState::Blocking].get(state as usize).copied();
        let Some(stance) = stance else { return };
        self.brawl.set_fight_state(&mut self.stage, 0, stance);
        let own = &mut self.brawl.fighters[0];
        for toward in std::mem::take(&mut own.shakes) {
            told.say(format_args!("shakes {}", words(toward)));
        }
        self.tell_of_the_sounds_and_shakes(told);
    }

    fn throw(&mut self, dice: &mut Dice, told: &mut Answers) {
        let weapon = dice.roll(2) as usize;
        let [at, toward, aim] = [spread(dice), way(dice), way(dice)];
        let numbers = [dice.roll(900), dice.roll(900)];
        let body = self.brawl.network_throw_weapon(&mut self.stage, 0, weapon, [at, toward, aim]);
        self.tell_of_the_sounds_and_shakes(told);
        told.say(format_args!("spawned {} {}", numbers[0], numbers[1]));
        told.say("disarms");
        let punches = self.brawl.fighters[0].fighting.punches.len();
        Fighting::follow_through_a_throw(&mut self.brawl.fighters[0], &mut self.stage);
        assert_eq!(self.brawl.fighters[0].fighting.punches.len(), punches + 1);
        told.say(format_args!("punches {}", bits(1.0)));
        self.tell_of_the_sounds_and_shakes(told);
        self.tell_of_what_flies(body.expect("a weapon"), told);
    }

    fn tell_of_what_flies(&self, body: BodyId, told: &mut Answers) {
        let loose = &self.brawl.loose[&body];
        let own = &self.stage.scene.bodies[body];
        let drags = [own.drag, own.spin_drag].map(bits).join(" ");
        let (place, thrust) = (self.place(body), thrust(&self.stage, body));
        let (fastest, spin) = (bits(own.top_spin), words(own.spin_kick + Vec3::ZERO));
        told.say(format_args!("{place} fastest {fastest} [{drags}] {thrust} {spin}"));
        let layer = loose.nodes().last().expect("the bar").layer;
        let [_, cant_be_taken_for, _, since_throw, _] = loose.pick_up.numbers();
        let [_, _, can_deal_damage, _] = loose.pick_up.flags();
        let numbers = [cant_be_taken_for, since_throw].map(bits).join(" ");
        let damager = loose.pick_up.damager().map_or(-1, |damager| damager as i32);
        told.say(format_args!("no {layer} {numbers} {} {damager}", yes(can_deal_damage)));
    }

    fn place(&self, body: BodyId) -> String {
        let place = self.stage.scene.place_of_the_object(body);
        let Quat { x, y, z, w } = place.rotation;
        let turn = [x, y, z, w].map(|part| f64::from(part).mul_add(4096.0, 0.5).floor());
        format!("{} {}", words(place.position), list(turn))
    }

    fn throw_away(&mut self, dice: &mut Dice, told: &mut Answers) {
        let weapon = dice.roll(2) as usize;
        let at = spread(dice);
        let degrees = vec3(0.0, dice.roll(360) as f32, dice.roll(360) as f32);
        let known: Vec<BodyId> = self.brawl.empties.keys().copied().collect();
        self.brawl.network_throw_an_empty_weapon(&mut self.stage, 0, weapon, [at, degrees]);
        told.say("disarms");
        let body = self.brawl.empties.keys().copied().find(|body| !known.contains(body)).expect("an empty weapon");
        let own = &self.stage.scene.bodies[body];
        let falls = if own.gravity { "True" } else { "False" };
        let locked = own.locks.movement.iter().zip([2, 4, 8]).map(|(is_on, flag)| if *is_on { flag } else { 0 });
        let locked: u8 = locked.sum();
        let drags = [own.drag, own.spin_drag].map(bits).join(" ");
        let (fastest, spin) = (bits(own.top_spin), words(own.spin_kick + Vec3::ZERO));
        let (place, thrust) = (self.place(body), thrust(&self.stage, body));
        told.say(format_args!("{place} falls {falls} locked {locked} fastest {fastest} [{drags}] {thrust} {spin}"));
        let has_colliders = !self.stage.scene.shapes_of(body).is_empty();
        told.say(format_args!("{} 1", yes(has_colliders)));
    }

    fn fire(&mut self, dice: &mut Dice, told: &mut Answers) {
        let shots = dice.some(0, 3, |dice, _| package(dice));
        let weapon_after = dice.roll(3);
        let after = weapon_after.checked_sub(1).map(|weapon| weapon as usize);
        let (before, random) = (self.weapon(), self.stage.random.clone());
        self.brawl.fighters[0].fighting.counter = 1.0;
        let attacks = shots.is_empty();
        self.brawl.start_firing(&mut self.stage, 0, shots, after);
        if attacks {
            told.say("attacks");
            self.brawl.fighters[0].fired.clear();
            self.brawl.fighters[0].fighting.just_attacked = true;
        }
        self.finish_firing(before, told);
        self.stage.random = random;
        self.brawl.fighters[0].fighting.counter = 0.0;
    }

    fn finish_firing(&mut self, before: Option<usize>, told: &mut Answers) {
        for shot in std::mem::take(&mut self.brawl.fighters[0].fired) {
            let index = shot.sync_index.map_or(-1, i32::from);
            told.say(format_args!("shoots {} {} {index}", words(shot.from), words(shot.toward)));
        }
        self.tell_of_the_weapon(before, told);
        self.brawl.fighters[0].events.clear();
        self.brawl.fighters[0].shakes.clear();
    }

    fn end_the_frame(&mut self, told: &mut Answers) {
        let (before, random) = (self.weapon(), self.stage.random.clone());
        self.brawl.go_on_firing_packages(&mut self.stage);
        self.finish_firing(before, told);
        self.stage.random = random;
    }
}

fn hear(dice: &mut Dice, told: &mut Answers) {
    let mut own = Elsewhere::begin(dice);
    for _ in 0..30 {
        own.brawl.delta_time = SECONDS;
        let fighter = &mut own.brawl.fighters[0];
        let turn = from_euler_degrees([dice.roll(360) as f32, 0.0, 0.0]);
        fighter.aim = Aim::looking_ahead(Object::world(), Vec3::ZERO, 1.0).turned(turn);
        fighter.fighting.just_attacked = dice.one_in(3);
        fighter.block_handler.since_a_block = 1.0;
        let what = dice.roll(9);
        told.say(what);
        match what {
            0 | 1 => own.set_fight_state(dice.roll(4), told),
            2 => {
                let state = own.brawl.take_fight_state(0) as u8;
                told.say(format_args!("state {state}"));
            }
            3 | 4 => own.change_weapon(dice.roll(3), told),
            5 => own.throw(dice, told),
            6 => own.throw_away(dice, told),
            7 => own.fire(dice, told),
            _ => {
                SetMovementAbility::set_ability(&mut own.brawl, 0, dice.roll(2) as usize);
                let ability = own.brawl.fighters[0].movement_ability.ability.expect("an ability");
                told.say(format_args!("gets the ability {ability}"));
            }
        }
        own.end_the_frame(told);
        let fighter = &own.brawl.fighters[0];
        let is_active = fighter.held.as_ref().is_some_and(|held| held.is_active);
        let index = own.weapon().map_or(0, |weapon| weapon + 1);
        let flags = [fighter.block_handler.is_blocking, fighter.fighting.just_attacked].map(yes).join(" ");
        told.say(format_args!("{flags} {index} {} {}", yes(is_active), bits(fighter.fighting.counter)));
    }
}

#[test]
fn a_player_elsewhere_blocks_shoots_and_throws_as_in_the_game() {
    compare("Fighting.Network", hear);
}
