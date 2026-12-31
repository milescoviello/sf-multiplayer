mod moves;
mod switches;

use sf_maps::{Node, PhysicsSettings, Tree};
use sf_physics::math::{Vec3, vec3};
use sf_stage::{Frame, Happening, Level, Luck, Moment, Side, Stage};

use crate::dice::Dice;
use crate::level_selection::start;
use crate::map_scripts::{OTHER, OWN, a_body, at, node, turned_by, words};
use crate::{Answers, compare, yes};

const FRAMES: usize = 40;
const BELOW: usize = 4;

struct Room {
    pub stage: Stage,
    pub level: Level,
}

impl Room {
    pub fn act(&mut self, seconds: f32, act: impl FnOnce(&mut Moment)) {
        self.level.act_at(&mut self.stage, OWN, seconds, act);
    }

    pub fn is_gone(&self) -> bool {
        self.level.is_destroyed(OWN)
    }
}

trait Script {
    fn below(&self) -> Vec<Node> {
        vec![]
    }
    fn awake(&mut self, _: &mut Room) {}
    fn before(&mut self, _: &mut Room, _: &mut Dice) {}
    fn update(&mut self, _: &mut Room, _: f32) {}
    fn late_update(&mut self, _: &mut Room) {}
    fn tell(&self, _: &Room, _: &mut Answers) {}
}

struct Setting {
    pub frames_per_second: f32,
    pub is_square: bool,
    pub tells_when_gone: bool,
}

impl Default for Setting {
    fn default() -> Self {
        Self { frames_per_second: 60.0, is_square: false, tells_when_gone: false }
    }
}

fn tell<S: Script>(room: &mut Room, script: &S, setting: &Setting, told: &mut Answers) {
    for happening in std::mem::take(&mut room.level.happened) {
        if let Happening::PlayedParticles { node } = happening {
            told.say(format_args!("plays {}", room.level.tree.nodes[node].name));
        }
    }
    let is_other_on = yes(room.level.tree.nodes[OTHER].active);
    if room.is_gone() {
        told.say(format_args!("gone {is_other_on}"));
        if setting.tells_when_gone {
            script.tell(room, told);
        }
        return;
    }
    let own = &room.level.tree.nodes[OWN];
    let (place, no_force) = (room.level.place_of(OWN), words(&[0.0]));
    told.say(format_args!(
        "{} {} {} {} {} {is_other_on} {no_force}",
        words(&place.position.to_array()),
        words(&own.rotation),
        words(&own.scale),
        yes(own.active),
        own.layer,
    ));
    script.tell(room, told);
}

fn play<S: Script>(name: &str, setting: &Setting, make: impl Fn(&mut Dice) -> S) {
    compare(&format!("Map.{name}"), |dice, told| {
        let mut stage = Stage::new(&PhysicsSettings::default());
        stage.random = start(dice);
        let map = at(dice);
        let scale = [1.0, (1 + dice.roll(9)) as f32 / 7.0, (1 + dice.roll(9)) as f32 / 3.0];
        let mut own = node("own", Some(0), at(dice) * dice.of(&[1.0, 1.0, 5.0]), vec![a_body()]);
        let degrees = dice.roll(2880) as f32 / 4.0 - 360.0;
        (own.rotation, own.scale) =
            (turned_by(dice.of(&[0.0, 0.0, degrees])), if setting.is_square { [1.0; 3] } else { scale });
        let mut script = make(dice);
        let mut nodes = vec![node("map", None, map, vec![]), own];
        nodes.extend(["other", "clock"].map(|name| node(name, Some(0), Vec3::ZERO, vec![])));
        nodes.extend(script.below());
        let (is_fight_on, _is_in_the_menu) = (dice.chance(), dice.one_in(4));
        let (is_online, hosts) = (dice.one_in(3), dice.chance());
        stage.side = match (is_online, hosts) {
            (false, _) => Side::Alone,
            (true, true) => Side::Host,
            (true, false) => Side::Guest,
        };
        let level = Level::load(&mut stage, &Tree { name: "Map".into(), nodes }, Luck::default());
        let mut room = Room { stage, level };
        room.level.is_fight_on = is_fight_on;
        script.awake(&mut room);
        tell(&mut room, &script, setting, told);
        for _ in 0..FRAMES {
            let seconds = (1 + dice.roll(6)) as f32 / setting.frames_per_second;
            let speed = dice.roll(9) as f32 - 4.0;
            if let Some(body) = room.level.added.bodies[OWN] {
                room.stage.scene.bodies[body].velocity = vec3(0.0, speed, 0.0);
            }
            script.before(&mut room, dice);
            if !room.is_gone() {
                script.update(&mut room, seconds);
                script.late_update(&mut room);
            }
            room.level.update(&mut room.stage, Frame::of(seconds));
            tell(&mut room, &script, setting, told);
        }
    });
}

fn below(dice: &mut Dice, count: usize) -> Vec<Node> {
    let one = |number| node(&format!("below{number}"), Some(OWN as u32), Vec3::ZERO, vec![]);
    (0..count).map(|number| Node { active: dice.chance(), ..one(number) }).collect()
}

fn tell_what_is_below(room: &Room, count: usize, told: &mut Answers) {
    for one in BELOW..BELOW + count {
        let own = &room.level.tree.nodes[one];
        let place = room.level.place_of(one).position.to_array();
        told.say(format_args!("{} {} {}", yes(own.active), yes(own.parent.is_none()), words(&place)));
    }
}
