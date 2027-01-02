use std::collections::BTreeSet;

use sf_characters::Input;
use sf_maps::UnityRandom;

use crate::controller_handler::Device;
use crate::game::{Controls, Game, Passed};
use crate::map_worlds_enum::MapWorldsEnum;
use crate::map_wrapper::MapType;
use crate::time_manager::TimeManager;

const FRAME_SECONDS: f32 = 1.0 / 60.0;
const BODIES_OF_THE_RECORDER: usize = 400;
const TICKS_OF_THE_RECORDER: i64 = 636_503_616_000_000_000;

struct Act {
    frame: usize,
    player: usize,
    words: Vec<String>,
}

#[derive(Clone, Debug)]
struct Recorded {
    passed: Passed,
    unscaled_time: Option<f64>,
    random: Option<UnityRandom>,
    mouse_is_over_the_window: bool,
}

pub struct Script {
    acts: Vec<Act>,
    maps: Vec<String>,
    options: Option<[u8; 4]>,
    clock: Option<[f64; 2]>,
    seconds_of_the_intro: Option<f32>,
    steps_of_the_tree: usize,
    recorded: Vec<Recorded>,
    frame: usize,
    controls: Controls,
    held: BTreeSet<(usize, String)>,
}

fn bits(word: &str) -> Option<f32> {
    u32::from_str_radix(word, 16).ok().map(f32::from_bits)
}

fn number(word: &str) -> f32 {
    word.parse().unwrap_or(f32::NAN)
}

fn act(input: &mut Input, words: &[&str]) -> bool {
    match words {
        ["move", x, y] => input.movement = [number(x), number(y)],
        ["aim", x, y] => input.aim = [number(x), number(y)],
        [way @ ("press" | "release"), "punch"] => input.punch_held = *way == "press",
        ["press" | "release", "jump" | "throw"] => {}
        [way @ ("press" | "release"), "block"] => input.block_held = *way == "press",
        _ => return false,
    }
    true
}

fn press(input: &mut Input, button: &str) {
    match button {
        "jump" => input.jump_pressed = true,
        "punch" => input.punch_pressed = true,
        "throw" => input.throw_pressed = true,
        _ => {}
    }
}

pub fn state_of_the_generator(words: &[&str]) -> Option<[u32; 4]> {
    let state = words.iter().filter_map(|word| word.parse::<i64>().ok()).map(|word| word as u32);
    state.collect::<Vec<_>>().try_into().ok()
}

impl Script {
    pub fn read(text: &str) -> Result<Self, String> {
        let (mut acts, mut maps, mut options) = (Vec::new(), Vec::new(), None);
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            if let ["maps", ref chosen @ ..] = words[..] {
                maps.extend(chosen.iter().map(ToString::to_string));
            }
            if let ["options", ref chosen @ ..] = words[..] {
                let chosen: Result<Vec<u8>, _> = chosen.iter().map(|word| word.parse()).collect();
                let chosen = chosen.ok().and_then(|chosen| chosen.try_into().ok());
                options = Some(chosen.ok_or_else(|| format!("not the four options: {line}"))?);
            }
            if let ["at", frame, player, ref words @ ..] = words[..] {
                let (frame, player) =
                    frame.parse().ok().zip(player.parse().ok()).ok_or(format!("not an act: {line}"))?;
                let is_known =
                    matches!(words, ["hurt" | "fly" | "take", _] | ["hurt", _, _]) || act(&mut Input::default(), words);
                if !is_known {
                    return Err(format!("no player can do this: {line}"));
                }
                acts.push(Act { frame, player, words: words.iter().map(ToString::to_string).collect() });
            }
        }
        Ok(Self {
            acts,
            maps,
            options,
            clock: None,
            seconds_of_the_intro: None,
            steps_of_the_tree: 0,
            recorded: vec![],
            frame: 0,
            controls: Controls::default(),
            held: BTreeSet::new(),
        })
    }

    /// The real game runs as fast as it can while it is recorded, and parts of it follow the wall clock.
    pub fn with_the_frames_of(mut self, steps: &str) -> Result<Self, String> {
        let mut mouse_is_over_the_window = true;
        let mut random = None;
        for line in steps.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words[..] {
                ["clock", now, fixed] => {
                    let [now, fixed] = [now, fixed].map(|word| u64::from_str_radix(word, 16).ok().map(f64::from_bits));
                    self.clock = now.zip(fixed).map(<[f64; 2]>::from);
                }
                ["intro", seconds] => self.seconds_of_the_intro = bits(seconds),
                ["tree", steps] => {
                    self.steps_of_the_tree = steps.parse().map_err(|_| format!("not the steps of a tree: {line}"))?;
                }
                ["frame", _, seconds, unscaled_seconds, ..] => {
                    let times = bits(seconds).zip(bits(unscaled_seconds)).ok_or(format!("not a frame: {line}"))?;
                    let (seconds, unscaled_seconds) = times;
                    let passed = Passed { seconds, unscaled_seconds, realtime_seconds: FRAME_SECONDS, pause_time: 1.0 };
                    self.recorded.push(Recorded {
                        passed,
                        unscaled_time: None,
                        random: random.clone(),
                        mouse_is_over_the_window,
                    });
                }
                ["mouse", place] => {
                    mouse_is_over_the_window = place == "over";
                    if let Some(frame) = self.recorded.last_mut() {
                        frame.mouse_is_over_the_window = mouse_is_over_the_window;
                    }
                }
                ["unscaled", time] => {
                    if let Some(frame) = self.recorded.last_mut() {
                        frame.unscaled_time = u64::from_str_radix(time, 16).ok().map(f64::from_bits);
                    }
                }
                ["random", ref state @ ..] => {
                    random = state_of_the_generator(state).map(UnityRandom::from_state);
                }
                _ => {}
            }
        }
        self.clock.map(|_| self).ok_or("the recording has no clock".to_owned())
    }

    pub fn begin(&self, game: &mut Game) {
        const FRAMES_BEFORE_THE_BODIES_OF_THE_RECORDER: usize = 130;
        const FRAMES_AFTER_THEM: usize = 170;
        const CLOSE_ENOUGH_IN_STEPS: f32 = 0.000_05;
        const STEPS_TO_BEGIN_A_TREE: usize = 2;
        const WORK_FOR_THE_TREE_OF_THE_MENU: usize = 152;
        self.choose_the_maps(game);
        if let Some(options) = self.options {
            game.options.network_options_changed(&options);
        }
        let Some(times) = self.clock else { return };
        for _ in 0..FRAMES_BEFORE_THE_BODIES_OF_THE_RECORDER {
            game.frame(FRAME_SECONDS, &Controls::default());
        }
        game.stage.scene.count_bodies_elsewhere(BODIES_OF_THE_RECORDER);
        game.stage.scene.number_the_bodies_elsewhere();
        let clock = game.clock.at(times);
        let mut waiting = game.clock;
        let is_close =
            |now: &TimeManager| (now.share_of_a_step() - clock.share_of_a_step()).abs() <= CLOSE_ENOUGH_IN_STEPS;
        let of_the_intro = self.seconds_of_the_intro.map(|seconds| (seconds / FRAME_SECONDS).ceil() as usize);
        let least = of_the_intro.map_or(FRAMES_AFTER_THEM, |frames| frames.max(FRAMES_AFTER_THEM));
        let mut frames = 0;
        while frames < least || !is_close(&waiting) {
            waiting.pass(FRAME_SECONDS, FRAME_SECONDS);
            while waiting.step_fixed_time(game.time.time_scale) {}
            frames += 1;
        }
        for left in (1..=frames).rev() {
            if of_the_intro == Some(left) {
                game.show_the_intro();
            }
            game.frame(FRAME_SECONDS, &Controls::default());
        }
        if let Some(seconds) = self.seconds_of_the_intro {
            game.say_the_intro_has_run_for(seconds);
        }
        game.clock = clock;
        game.brawl.clock = clock.time;
        game.stage.scene.say_the_tree_of_still_shapes_took(WORK_FOR_THE_TREE_OF_THE_MENU, -3);
        game.stage.scene.add_shapes_elsewhere(BODIES_OF_THE_RECORDER);
        for _ in 0..STEPS_TO_BEGIN_A_TREE + self.steps_of_the_tree {
            game.stage.scene.index_after_a_step();
        }
    }

    pub fn choose_the_maps(&self, game: &mut Game) {
        if self.maps.is_empty() {
            return;
        }
        for category in &mut game.map_selection_handler.categories {
            category.is_active |= category.is_named(MapWorldsEnum::CustomLocal.name());
            for map in &mut category.category_maps {
                let name = if map.map_type_enum == MapType::CustomLocal { &map.map_name } else { &map.map_index };
                map.is_locally_active = self.maps.contains(name);
            }
        }
    }

    pub fn has_ended(&self) -> bool {
        self.clock.is_some() && self.frame >= self.recorded.len()
    }

    pub fn step(&mut self, game: &mut Game) -> Option<Passed> {
        let recorded = self.recorded.get(self.frame).cloned();
        if recorded.is_none() && self.clock.is_some() {
            return None;
        }
        game.end_the_last_frame();
        if let Some(random) = recorded.as_ref().and_then(|recorded| recorded.random.clone()) {
            game.stage.random = random;
        }
        if let Some(Recorded { passed, unscaled_time: Some(unscaled_time), .. }) = recorded {
            game.clock.unscaled_time = unscaled_time - f64::from(passed.unscaled_seconds);
        }
        game.stopped_clock = Some(TICKS_OF_THE_RECORDER + self.frame as i64);
        game.mouse_is_over_the_window = recorded.as_ref().is_none_or(|recorded| recorded.mouse_is_over_the_window);
        let passed = recorded.map_or_else(|| game.passed_in(FRAME_SECONDS), |recorded| recorded.passed);
        let controls = self.controls();
        game.stage.any_input = !controls.pressed.is_empty();
        game.fixed_update(&passed);
        game.update(&passed, &controls);
        Some(passed)
    }

    fn controls(&mut self) -> Controls {
        let now = self.controls.clone();
        self.controls.pressed.clear();
        for (_, input) in &mut self.controls.inputs {
            *input = input.without_new_presses();
        }
        now
    }

    /// The recorder acts after every `Update` and before the coroutines that wait for a time.
    pub fn end_the_frame(&mut self, game: &mut Game) {
        self.act(game);
        game.late_update();
    }

    fn act(&mut self, game: &mut Game) {
        self.frame += 1;
        let mut turns = vec![];
        for Act { player, words, .. } in self.acts.iter().filter(|act| act.frame == self.frame) {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let fighter = |player: usize| Some(game.controller_handler.players.get(player)?.fighter);
            if let ["fly", ability] = words[..] {
                if let Some((player, ability)) = fighter(*player).zip(ability.parse().ok()) {
                    game.fly(player, ability);
                }
                continue;
            }
            if let ["hurt", damage, ref by @ ..] = words[..] {
                let by = by.first().and_then(|by| fighter(by.parse().ok()?));
                if let Some(player) = fighter(*player) {
                    game.hurt(player, number(damage), by);
                }
                continue;
            }
            if let ["take", weapon] = words[..] {
                if let Some((player, weapon)) = fighter(*player).zip(weapon.parse().ok()) {
                    game.hand_over(player, weapon);
                }
                continue;
            }
            turns.push((*player, words.iter().map(ToString::to_string).collect()));
        }
        self.turn_the_controls(&turns);
    }

    /// A button that is still down is not pressed again, also when it was let go and pressed within one frame.
    fn turn_the_controls(&mut self, turns: &[(usize, Vec<String>)]) {
        let held_before = self.held.clone();
        for (player, words) in turns {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            match words[..] {
                ["press", button] => _ = self.held.insert((*player, button.to_owned())),
                ["release", button] => _ = self.held.remove(&(*player, button.to_owned())),
                _ => {}
            }
            let device = Device::Gamepad(*player);
            if !self.controls.inputs.iter().any(|(own, _)| *own == device) {
                self.controls.inputs.push((device, Input::default()));
            }
            for (_, input) in self.controls.inputs.iter_mut().filter(|(own, _)| *own == device) {
                act(input, &words);
            }
        }
        for (player, button) in self.held.difference(&held_before) {
            let device = Device::Gamepad(*player);
            self.controls.pressed.push(device);
            let inputs = self.controls.inputs.iter_mut().filter(|(own, _)| *own == device);
            inputs.for_each(|(_, input)| press(input, button));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Script;

    #[test]
    fn a_button_counts_as_pressed_only_when_it_was_up_in_the_frame_before() {
        let mut script = Script::read("match\nsteps 1\nplayer 0\n").expect("a play");
        let mut pressed = |turns: &[&str]| {
            let turns = turns.iter().map(|turn| (0, turn.split(' ').map(str::to_owned).collect()));
            script.turn_the_controls(&turns.collect::<Vec<_>>());
            let now = script.controls();
            (now.inputs[0].1.punch_pressed, now.inputs[0].1.punch_held)
        };
        assert_eq!(pressed(&["press punch"]), (true, true));
        assert_eq!(pressed(&["press punch"]), (false, true));
        assert_eq!(pressed(&["release punch", "press punch"]), (false, true));
        assert_eq!(pressed(&["release punch"]), (false, false));
        assert_eq!(pressed(&["press punch"]), (true, true));
    }
}
