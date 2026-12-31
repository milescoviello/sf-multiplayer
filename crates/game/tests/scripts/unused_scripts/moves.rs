use sf_maps::Node;
use sf_physics::math::{Vec3, vec3};
use sf_physics::unity::{Local, Object};
use sf_unused_scripts::moves::{
    AddRandomTorqueAndForce, KillIfFast, MovePlayers, Prop, Scaler, SetChildrenFree, SetWorldPosition,
};

use super::{BELOW, Room, Script, Setting, below, play, tell_what_is_below};
use crate::dice::Dice;
use crate::level_selection::start;
use crate::map_scripts::{OWN, at, node, share, turned, words};
use crate::{Answers, compare};

const CALLED_ONCE_IN: u32 = 6;

fn put(room: &mut Room, to: Vec3) {
    room.act(0.0, |moment| moment.set_position(OWN, to));
}

impl Script for SetWorldPosition {
    fn awake(&mut self, room: &mut Room) {
        room.act(0.0, |moment| SetWorldPosition::awake(self, moment));
    }

    fn before(&mut self, room: &mut Room, dice: &mut Dice) {
        put(room, at(dice));
    }

    fn late_update(&mut self, room: &mut Room) {
        room.act(0.0, |moment| SetWorldPosition::late_update(self, moment));
    }
}

#[test]
fn an_object_stays_at_its_place_in_the_world() {
    play("SetWorldPosition", &Setting::default(), |dice| SetWorldPosition { world_position: at(dice) });
}

impl Script for Scaler {
    fn update(&mut self, room: &mut Room, seconds: f32) {
        room.act(seconds, |moment| Scaler::update(self, moment));
    }
}

#[test]
fn an_object_grows_or_shrinks_with_the_time() {
    play("Scaler", &Setting::default(), |dice| Scaler { speed: share(dice, 3.0) - 1.3 });
}

struct Fast {
    script: KillIfFast,
    tag: &'static str,
}

impl Script for Fast {
    fn update(&mut self, room: &mut Room, _: f32) {
        let body = room.level.added.bodies[OWN].expect("a body");
        self.tag = if self.script.kills(room.stage.scene.bodies[body].velocity) { "Kill" } else { "Untagged" };
    }

    fn tell(&self, _: &Room, told: &mut Answers) {
        told.say(self.tag);
    }
}

#[test]
fn only_what_is_fast_kills() {
    play("KillIfFast", &Setting::default(), |dice| {
        let script = KillIfFast { threshold: share(dice, 3.0), only_down: dice.chance() };
        Fast { script, tag: "none" }
    });
}

struct Carried {
    players: [Vec3; 2],
    script: Option<MovePlayers>,
}

impl Script for Carried {
    fn awake(&mut self, room: &mut Room) {
        room.act(0.0, |moment| self.script = Some(MovePlayers::start(moment)));
    }

    fn before(&mut self, room: &mut Room, dice: &mut Dice) {
        put(room, at(dice));
        room.level.is_fight_on = dice.chance();
        let script = self.script.as_mut().expect("it has started");
        room.act(0.0, |moment| script.fixed_update(moment, &mut self.players));
    }

    fn tell(&self, _: &Room, told: &mut Answers) {
        let [one, two] = self.players.map(|player| words(&player.to_array()));
        told.say(format_args!("{one} {two}"));
    }
}

#[test]
fn players_go_along_with_what_moves() {
    play("MovePlayers", &Setting::default(), |dice| Carried { players: [at(dice), at(dice)], script: None });
}

struct Parent {
    below: Vec<Node>,
    script: SetChildrenFree,
}

impl Script for Parent {
    fn below(&self) -> Vec<Node> {
        self.below.clone()
    }

    fn awake(&mut self, room: &mut Room) {
        room.act(0.0, |moment| self.script.start(moment));
    }

    fn before(&mut self, room: &mut Room, dice: &mut Dice) {
        if !room.is_gone() && dice.one_in(CALLED_ONCE_IN) {
            room.act(0.0, SetChildrenFree::set_free);
        }
    }

    fn tell(&self, room: &Room, told: &mut Answers) {
        tell_what_is_below(room, 3, told);
    }
}

#[test]
fn children_outlive_who_sets_them_free() {
    let setting = Setting { is_square: true, tells_when_gone: true, ..Setting::default() };
    play("SetChildrenFree", &setting, |dice| {
        let below = below(dice, 3);
        Parent { below, script: SetChildrenFree { allow_for_parent: dice.chance() } }
    });
}

impl Script for Prop {
    fn below(&self) -> Vec<Node> {
        vec![node("part", Some(OWN as u32), Vec3::ZERO, vec![])]
    }

    fn before(&mut self, room: &mut Room, dice: &mut Dice) {
        if !room.is_gone() && dice.one_in(CALLED_ONCE_IN) {
            room.act(0.0, |moment| self.destroy(moment));
        }
    }

    fn tell(&self, room: &Room, told: &mut Answers) {
        let is_free = room.level.tree.nodes[self.part].parent.is_none();
        told.say(if room.level.is_destroyed(self.part) {
            "gone"
        } else if is_free {
            "free"
        } else {
            "held"
        });
    }
}

#[test]
fn a_prop_leaves_its_particles_behind_for_three_seconds() {
    let setting = Setting { frames_per_second: 6.0, tells_when_gone: true, ..Setting::default() };
    play("Prop", &setting, |_| Prop { part: BELOW });
}

#[test]
fn a_random_part_of_a_push_and_a_turn() {
    compare("Map.AddRandomTorqueAndForce", |dice, told| {
        start(dice);
        let position = at(dice);
        let rotation = turned(dice.roll(2880) as f32 / 4.0 - 360.0);
        let object = Object::world().holding(Local { position, rotation, scale: vec3(1.0, 1.0, 1.0) });
        let local = dice.chance();
        let own = AddRandomTorqueAndForce { local, force: at(dice), torque: at(dice), random: share(dice, 8.0) };
        let mut drawn = || {
            let [x, y, z] = std::array::from_fn(|_| dice.roll(9) as f32);
            vec3(x, y, z) * 0.125
        };
        let [force, torque] = own.start(&object, [drawn(), drawn()]).map(|own| words(&own.to_array()));
        told.say(format_args!("pushes {} 2", force.replace(',', " ")));
        told.say(format_args!("turns {torque} 2"));
    });
}
