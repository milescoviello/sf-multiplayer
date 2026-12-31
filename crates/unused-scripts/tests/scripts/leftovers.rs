use sf_physics::math::{Quat, Vec3, vec3};
use sf_unused_scripts::debug_extensions::{Box, draw_box, draw_box_cast_box, draw_box_cast_on_hit};
use sf_unused_scripts::digit_validator::validate;
use sf_unused_scripts::example_wheel_controller::{Arrows, ExampleWheelController};
use sf_unused_scripts::selectable_gun_ui::SelectableGunUI;
use sf_unused_scripts::steam_data_attribution::{
    Answer, Attribution, Kept, Pending, PlayerPrefs, Posted, Request, Singleton, clear_all_playerprefs,
    reset_milestones,
};

use crate::answers::{Answers, compare};
use crate::library::{numbers, spot};

fn bare(all: impl IntoIterator<Item = f32>) -> String {
    numbers(all).trim_matches(['[', ']']).replace(' ', ",")
}

#[test]
fn boxes_are_drawn_as_in_the_game() {
    compare("DebugExtensions", |dice, answers| {
        let (origin, extents) = (spot(dice), spot(dice));
        let way = if dice.one_in(5) { Vec3::ZERO } else { spot(dice) };
        let mut part = |parts: f32, less: f64| (f64::from(dice.roll(9)) / f64::from(parts) - less) as f32;
        let turn = Quat { x: part(9.0, 0.0), y: part(7.0, 0.5), z: part(9.0, 0.0), w: part(7.0, 0.0) };
        let distance = dice.roll(99) as f32 / 7.0;
        let color = [dice.roll(5) as f32 / 4.0, 0.5, 1.0, 1.0];
        let lines = match dice.roll(4) {
            0 => draw_box_cast_on_hit(origin, extents, turn, way, distance, color),
            1 => draw_box_cast_box(origin, extents, turn, way, distance, color),
            2 => draw_box(&Box::turned(origin, extents, turn), color),
            _ => draw_box(&Box::new(origin, extents), color),
        };
        for line in lines {
            let [from, to] = [line.from, line.to].map(|end| bare(end.to_array()));
            answers.say(format_args!("{from} {to} {}", bare(line.color)));
        }
    });
}

#[test]
fn a_gun_to_choose_knows_its_number_as_in_the_game() {
    compare("SelectableGunUI", |dice, answers| {
        let mut own = SelectableGunUI::default();
        answers.say(own.current_index());
        own.set_current_index(dice.roll(90) as i32);
        answers.say(own.current_index());
    });
}

#[test]
fn the_wheel_turns_as_in_the_game() {
    compare("ExampleWheelController", |dice, answers| {
        dice.roll(1_000_000);
        let is_shown = dice.chance();
        let own = ExampleWheelController { acceleration: dice.roll(99) as f32 / 7.0 };
        answers.say(format_args!("lets wheel spin {}", ExampleWheelController::MAX_ANGULAR_VELOCITY));
        let mut arrows = Arrows::default();
        for _ in 0..8 {
            arrows.up ^= dice.one_in(3);
            arrows.down ^= dice.one_in(3);
            let across = (f64::from(dice.roll(99)) - f64::from(49.3_f32)) as f32;
            let driven = own.update(arrows, vec3(across, 1.0, 2.0));
            if let Some(torque) = driven.relative_torque {
                answers.say(format_args!("turns {} 5", bare(torque.to_array())));
            }
            if is_shown {
                answers.say(format_args!("moves {}", bare([driven.motion_amount])));
            }
        }
    });
}

#[test]
fn only_digits_are_taken() {
    compare("TMPro.TMP_DigitValidator", |dice, answers| {
        let mut at = dice.roll(5) as usize;
        let letter = dice.of(&['0', '5', '9', '/', ':', 'a', '\u{663}']);
        let found = validate(&mut at, letter).map_or(0, u32::from);
        answers.say(format_args!("{found} {at} 12"));
    });
}

const MILESTONES: [&str; 5] = ["a", "ab", "b", "firstrun", ""];

enum Going {
    Pending(Pending, Request),
    Alone(Request),
}

struct Scene {
    own: Attribution,
    singleton: Singleton,
    prefs: PlayerPrefs,
    going: Vec<Going>,
    saved: usize,
}

fn tell_the_request(answers: &mut Answers, request: &Request) {
    let (name, value) = Request::HEADER;
    answers.say(format_args!("posts {} 0", request.url));
    answers.say(format_args!("asks for {name} {value}"));
    answers.say("sends");
}

impl Scene {
    fn tell_the_saves(&mut self, answers: &mut Answers) {
        for _ in self.saved..self.prefs.times_saved {
            answers.say("saves");
        }
        self.saved = self.prefs.times_saved;
    }

    fn tell(&self, answers: &mut Answers) {
        let kept = |name: &str| match self.prefs.kept().get(name) {
            None => "nothing".to_owned(),
            Some(Kept::Number(number)) => number.to_string(),
            Some(Kept::Text(text)) => text.clone(),
        };
        let all: Vec<String> = std::iter::once("milestones").chain(MILESTONES).map(kept).collect();
        answers.say(all.join(" "));
    }

    fn post(&mut self, milestone: &str, answers: &mut Answers) {
        match self.singleton.post_milestone(milestone, &mut self.prefs) {
            Posted::Nothing => {}
            Posted::Complaint(text) => answers.say(format_args!("logs {text}")),
            Posted::Request(request) => {
                tell_the_request(answers, &request);
                self.going.push(Going::Alone(request));
            }
        }
    }

    fn awake(&mut self, own: &Attribution, answers: &mut Answers) {
        let mut pending = own.begin(&self.prefs);
        let first = own.post_pending_milestones(&mut pending, &mut self.prefs);
        if let Some(request) = first {
            tell_the_request(answers, &request);
            self.going.push(Going::Pending(pending, request));
        }
        self.tell_the_saves(answers);
        if let Some(request) = own.post_the_first_run(&mut self.prefs) {
            tell_the_request(answers, &request);
            self.going.push(Going::Alone(request));
        }
    }

    fn go_on(&mut self, index: usize, answer: &Answer, answers: &mut Answers) {
        let (pending, request) = match self.going.remove(index) {
            Going::Pending(pending, request) => (Some(pending), request),
            Going::Alone(request) => (None, request),
        };
        if let Some(log) = self.own.handle_the_answer(&request, answer, &mut self.prefs) {
            answers.say(format_args!("logs {log}"));
        }
        self.tell_the_saves(answers);
        let Some(mut pending) = pending else { return };
        if let Some(next) = self.own.post_pending_milestones(&mut pending, &mut self.prefs) {
            tell_the_request(answers, &next);
            self.going.insert(index, Going::Pending(pending, next));
        }
        self.tell_the_saves(answers);
    }
}

#[test]
fn milestones_are_counted_as_in_the_game() {
    compare("SteamDataAttribution", |dice, answers| {
        dice.roll(1_000_000);
        let mut prefs = PlayerPrefs::default();
        let known = dice.of(&["", "", "a", "b,a", "ab,,b", "firstrun"]);
        if !known.is_empty() {
            prefs.set("milestones", Kept::Text(known.to_owned()));
        }
        for milestone in MILESTONES {
            if dice.one_in(3) {
                prefs.set(milestone, Kept::Number(dice.roll(3) as i32));
            }
        }
        let own = Attribution { license_key: "KEY".into(), send_first_run_event: false, debug_mode: false };
        let mut scene = Scene { own, singleton: Singleton::default(), prefs, going: vec![], saved: 0 };
        if dice.chance() {
            scene.post("a", answers);
        }
        if dice.one_in(4) {
            scene.post("b", answers);
        }
        scene.own.send_first_run_event = dice.chance();
        scene.own.debug_mode = dice.chance();
        let own = scene.own.clone();
        scene.awake(&own, answers);
        scene.tell(answers);
        for _ in 0..12 {
            match dice.roll(12) {
                0 => {
                    reset_milestones(&mut scene.prefs);
                    scene.tell_the_saves(answers);
                }
                1 => clear_all_playerprefs(&mut scene.prefs),
                2 => {
                    if scene.singleton.lets_stay(false) {
                        scene.awake(&own, answers);
                    } else {
                        answers.say("destroys another");
                    }
                }
                3..=5 => {
                    let milestone = dice.of(&MILESTONES);
                    scene.singleton.instance.get_or_insert_with(|| own.clone());
                    scene.post(milestone, answers);
                }
                _ if scene.going.is_empty() => {}
                _ => {
                    let response_code = dice.of(&[200, 200, 400, 500]);
                    let error = dice.one_in(4).then(|| "no way there".to_owned());
                    let answer = Answer { response_code, error, is_done: !dice.one_in(4) };
                    let index = dice.roll(scene.going.len() as u32) as usize;
                    scene.go_on(index, &answer, answers);
                }
            }
            scene.tell(answers);
        }
    });
}
