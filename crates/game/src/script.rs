use std::sync::Arc;

use sf_characters::{Anatomy, Input};
use sf_maps::UnityRandom;

use crate::controller_handler::Device;
use crate::game::{Controls, Game, Passed};

const FRAME_SECONDS: f32 = 1.0 / 60.0;
const BODIES_OF_THE_RECORDER: usize = 400;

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
    clock: Option<[f64; 2]>,
    steps_of_the_tree: usize,
    recorded: Vec<Recorded>,
    frame: usize,
    controls: Controls,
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
        ["press", "jump"] => input.jump_pressed = true,
        ["press", "punch"] => (input.punch_pressed, input.punch_held) = (true, true),
        ["release", "punch"] => input.punch_held = false,
        ["press", "throw"] => input.throw_pressed = true,
        ["release", "jump" | "throw"] => {}
        [way @ ("press" | "release"), "block"] => input.block_held = *way == "press",
        _ => return false,
    }
    true
}

fn leave_nothing_to_chance_like_the_recorder(anatomy: &mut Anatomy, weapon: usize) {
    let armory = Arc::make_mut(&mut anatomy.armory);
    if let Some(own) = armory.get_mut(weapon) {
        own.settings.spread = 0.0;
        if own.settings.is_energy_based {
            own.settings.shake = 0.0;
        }
        own.saw.iter_mut().for_each(|saw| saw.sparks = None);
    }
    let shots = armory.iter_mut().filter_map(|armament| armament.shot.as_mut());
    for flight in shots.chain(Arc::make_mut(&mut anatomy.bursts)).flat_map(|shot| &mut shot.flights) {
        flight.settings.forward.spread = 0.0;
    }
}

impl Script {
    pub fn read(text: &str) -> Result<Self, String> {
        let (mut acts, mut maps) = (Vec::new(), Vec::new());
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            if let ["maps", ref chosen @ ..] = words[..] {
                maps.extend(chosen.iter().map(ToString::to_string));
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
            clock: None,
            steps_of_the_tree: 0,
            recorded: vec![],
            frame: 0,
            controls: Controls::default(),
        })
    }

    /// The real game runs as fast as it can while it is recorded, and parts of it follow the wall clock.
    pub fn with_the_frames_of(mut self, steps: &str) -> Result<Self, String> {
        let mut mouse_is_over_the_window = true;
        for line in steps.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words[..] {
                ["clock", now, fixed] => {
                    let [now, fixed] = [now, fixed].map(|word| u64::from_str_radix(word, 16).ok().map(f64::from_bits));
                    self.clock = now.zip(fixed).map(<[f64; 2]>::from);
                }
                ["tree", steps] => {
                    self.steps_of_the_tree = steps.parse().map_err(|_| format!("not the steps of a tree: {line}"))?;
                }
                ["frame", _, seconds, unscaled_seconds, ..] => {
                    let times = bits(seconds).zip(bits(unscaled_seconds)).ok_or(format!("not a frame: {line}"))?;
                    let (seconds, unscaled_seconds) = times;
                    let passed = Passed { seconds, unscaled_seconds, realtime_seconds: FRAME_SECONDS };
                    self.recorded.push(Recorded {
                        passed,
                        unscaled_time: None,
                        random: None,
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
                ["draws", before, ref state @ ..] => {
                    let state = state.iter().filter_map(|word| word.parse::<i64>().ok()).map(|word| word as u32);
                    let state = <[u32; 4]>::try_from(state.collect::<Vec<_>>()).ok().map(UnityRandom::from_state);
                    let drawn_before = match before {
                        "AllButOnePlayersDied" => 1,
                        "LeaveTrail" => 2,
                        _ => 0,
                    };
                    if let Some(frame) = self.recorded.last_mut().filter(|frame| frame.random.is_none()) {
                        frame.random =
                            state.map(|state| (0..drawn_before).fold(state, |state, _| state.before_the_last_draw()));
                    }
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
        let Some([time, fixed_time]) = self.clock else { return };
        for _ in 0..FRAMES_BEFORE_THE_BODIES_OF_THE_RECORDER {
            game.frame(FRAME_SECONDS, &Controls::default());
        }
        game.stage.scene.count_bodies_elsewhere(BODIES_OF_THE_RECORDER);
        game.stage.scene.number_the_bodies_elsewhere();
        let mut clock = game.clock;
        (clock.time, clock.fixed_time) = (time, fixed_time);
        let mut waited = 0;
        while waited < FRAMES_AFTER_THEM
            || (game.clock.share_of_a_step() - clock.share_of_a_step()).abs() > CLOSE_ENOUGH_IN_STEPS
        {
            game.frame(FRAME_SECONDS, &Controls::default());
            waited += 1;
        }
        game.clock = clock;
        game.stage.scene.say_the_tree_of_still_shapes_took(WORK_FOR_THE_TREE_OF_THE_MENU, -3);
        game.stage.scene.add_shapes_elsewhere(BODIES_OF_THE_RECORDER);
        for _ in 0..STEPS_TO_BEGIN_A_TREE + self.steps_of_the_tree {
            game.stage.scene.index_after_a_step();
        }
    }

    fn choose_the_maps(&self, game: &mut Game) {
        if self.maps.is_empty() {
            return;
        }
        let all = game.map_selection_handler.categories.iter_mut().flat_map(|category| &mut category.maps);
        for map in all {
            map.is_locally_active = self.maps.contains(&map.index);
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
        if let Some(random) = recorded.as_ref().and_then(|recorded| recorded.random.clone()) {
            game.brawl.unity_random = random;
        }
        if let Some(Recorded { passed, unscaled_time: Some(unscaled_time), .. }) = recorded {
            game.clock.unscaled_time = unscaled_time - f64::from(passed.unscaled_seconds);
        }
        game.mouse_is_over_the_window = recorded.as_ref().is_none_or(|recorded| recorded.mouse_is_over_the_window);
        let passed = recorded.map_or_else(|| game.passed_in(FRAME_SECONDS), |recorded| recorded.passed);
        let controls = self.controls();
        game.fixed_update(&passed);
        game.update(&passed, &controls);
        Some(passed)
    }

    fn controls(&mut self) -> Controls {
        let now = self.controls.clone();
        self.controls.pressed.clear();
        for (_, input) in &mut self.controls.inputs {
            (input.jump_pressed, input.punch_pressed, input.throw_pressed) = (false, false, false);
        }
        now
    }

    /// The recorder acts between `Update` and `LateUpdate`.
    pub fn end_the_frame(&mut self, game: &mut Game) {
        self.act(game);
        game.late_update();
    }

    fn act(&mut self, game: &mut Game) {
        self.frame += 1;
        for Act { player, words, .. } in self.acts.iter().filter(|act| act.frame == self.frame) {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let device = Device::Gamepad(*player);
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
                    leave_nothing_to_chance_like_the_recorder(&mut game.brawl.anatomy, weapon);
                    game.hand_over(player, weapon);
                }
                continue;
            }
            if words[0] == "press" {
                self.controls.pressed.push(device);
            }
            if !self.controls.inputs.iter().any(|(own, _)| *own == device) {
                self.controls.inputs.push((device, Input::default()));
            }
            for (_, input) in self.controls.inputs.iter_mut().filter(|(own, _)| *own == device) {
                act(input, &words);
            }
        }
    }
}
