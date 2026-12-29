use sf_characters::Input;

use crate::controller_handler::Device;
use crate::game::{Controls, Game};

struct Act {
    frame: usize,
    player: usize,
    words: Vec<String>,
}

pub struct Script {
    acts: Vec<Act>,
    frame: usize,
    controls: Controls,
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

impl Script {
    pub fn read(text: &str) -> Result<Self, String> {
        let mut acts = Vec::new();
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            if let ["at", frame, player, ref words @ ..] = words[..] {
                let (frame, player) =
                    frame.parse().ok().zip(player.parse().ok()).ok_or(format!("not an act: {line}"))?;
                let is_known = matches!(words, ["hurt", _] | ["hurt", _, _]) || act(&mut Input::default(), words);
                if !is_known {
                    return Err(format!("no player can do this: {line}"));
                }
                acts.push(Act { frame, player, words: words.iter().map(ToString::to_string).collect() });
            }
        }
        Ok(Self { acts, frame: 0, controls: Controls::default() })
    }

    pub fn last_frame(&self) -> usize {
        self.acts.iter().map(|act| act.frame).max().unwrap_or(0)
    }

    pub fn controls(&mut self) -> Controls {
        let now = self.controls.clone();
        self.controls.pressed.clear();
        for (_, input) in &mut self.controls.inputs {
            (input.jump_pressed, input.punch_pressed, input.throw_pressed) = (false, false, false);
        }
        now
    }

    pub fn end_the_frame(&mut self, game: &mut Game) {
        self.frame += 1;
        for Act { player, words, .. } in self.acts.iter().filter(|act| act.frame == self.frame) {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let device = Device::Gamepad(*player);
            if let ["hurt", damage, ref by @ ..] = words[..] {
                let fighter = |player: usize| Some(game.controller_handler.players.get(player)?.fighter);
                let by = by.first().and_then(|by| fighter(by.parse().ok()?));
                if let Some(player) = fighter(*player) {
                    game.hurt(player, number(damage), by);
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
