use sf_maps::Node;
use sf_unused_scripts::switches::{
    DisableIfNetwork, EnableAll, EnableComponent, EnableObjectEvent, EnableObjectsOnAwake, SetRandomEnabledObjects,
};

use super::{BELOW, Room, Script, Setting, below, play, tell_what_is_below};
use crate::dice::Dice;
use crate::map_scripts::{OTHER, OWN, node};
use crate::{Answers, yes};

const CALLED_ONCE_IN: u32 = 6;

struct Awakes {
    below: Vec<Node>,
    chosen: Vec<usize>,
    chooses_all_marked: bool,
}

impl Awakes {
    fn new(dice: &mut Dice, chooses_all_marked: bool) -> Self {
        let below = below(dice, 3);
        let chosen = (BELOW..BELOW + 3).filter(|_| dice.chance()).collect();
        Self { below, chosen, chooses_all_marked }
    }
}

impl Script for Awakes {
    fn below(&self) -> Vec<Node> {
        self.below.clone()
    }

    fn awake(&mut self, room: &mut Room) {
        if self.chooses_all_marked {
            room.act(0.0, |moment| EnableAll { enable_on_awake: &self.chosen }.awake(moment));
        } else {
            room.act(0.0, |moment| EnableObjectsOnAwake { objects: &self.chosen }.awake(moment));
        }
    }

    fn tell(&self, room: &Room, told: &mut Answers) {
        tell_what_is_below(room, 3, told);
    }
}

#[test]
fn what_is_marked_or_listed_is_on_from_the_start() {
    play("EnableAll", &Setting::default(), |dice| Awakes::new(dice, true));
    play("EnableObjectsOnAwake", &Setting::default(), |dice| Awakes::new(dice, false));
}

impl Script for EnableObjectEvent {
    fn before(&mut self, room: &mut Room, dice: &mut Dice) {
        if dice.one_in(CALLED_ONCE_IN) {
            room.act(0.0, |moment| self.enable(moment));
        }
        if dice.one_in(CALLED_ONCE_IN) {
            room.act(0.0, |moment| self.disable(moment));
        }
    }
}

#[test]
fn an_event_switches_an_object() {
    play("EnableObjectEvent", &Setting::default(), |_| EnableObjectEvent { obj: OTHER });
}

struct Switched {
    is_on: bool,
}

impl Script for Switched {
    fn before(&mut self, _: &mut Room, dice: &mut Dice) {
        if dice.one_in(CALLED_ONCE_IN) {
            EnableComponent { component_enabled: &mut self.is_on }.enable();
        }
        if dice.one_in(CALLED_ONCE_IN) {
            EnableComponent { component_enabled: &mut self.is_on }.disable();
        }
    }

    fn tell(&self, _: &Room, told: &mut Answers) {
        told.say(yes(self.is_on));
    }
}

#[test]
fn an_event_switches_a_script() {
    play("EnableComponent", &Setting::default(), |_| Switched { is_on: true });
}

impl Script for DisableIfNetwork {
    fn awake(&mut self, room: &mut Room) {
        room.act(0.0, |moment| self.on_enable(moment));
    }

    fn before(&mut self, room: &mut Room, dice: &mut Dice) {
        if dice.one_in(CALLED_ONCE_IN) {
            room.act(0.0, |moment| moment.set_active(OWN, false));
        }
        if dice.one_in(CALLED_ONCE_IN) {
            room.act(0.0, |moment| self.check(moment));
        }
    }
}

#[test]
fn some_objects_are_only_there_without_a_network() {
    play("DisableIfNetwork", &Setting::default(), |dice| DisableIfNetwork { disable_if_client_only: dice.chance() });
}

struct Crazy {
    below: Vec<Node>,
    script: SetRandomEnabledObjects,
}

impl Script for Crazy {
    fn below(&self) -> Vec<Node> {
        self.below.clone()
    }

    fn update(&mut self, room: &mut Room, seconds: f32) {
        room.act(seconds, |moment| self.script.update(moment));
    }

    fn tell(&self, room: &Room, told: &mut Answers) {
        tell_what_is_below(room, 4, told);
    }
}

#[test]
fn every_now_and_then_other_objects_are_on() {
    let setting = Setting { frames_per_second: 6.0, ..Setting::default() };
    play("SetRandomEnabledObjects", &setting, |dice| {
        let mut below = below(dice, 4);
        below.push(node("deeper", Some(BELOW as u32), sf_physics::math::Vec3::ZERO, vec![]));
        Crazy { below, script: SetRandomEnabledObjects::default() }
    });
}
