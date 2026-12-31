use std::sync::Arc;

use sf_characters::{Input, KILLING_BLOW};
use sf_game::{Action, Happening, OBSERVATION_FLOATS, Reward, TrainingMatch};
use sf_world::GameFiles;

use crate::actions::Choice;
use crate::features::{self, FEATURES};
use crate::habits::Habits;
use crate::settings::{RewardSettings, Settings};

const FRAMES_A_SECOND: f32 = 60.0;
const FRAMES_UNTIL_SOMEONE_CAN_DIE: usize = 60;
const LONGEST_WAY_TO_A_FIGHT_IN_FRAMES: usize = 60 * 60;
const FIGHTS_IN_ONE_MATCH: usize = 30;

pub struct Arena {
    files: Arc<GameFiles>,
    settings: Settings,
    played: TrainingMatch,
    seeds: fastrand::Rng,
    fights: usize,
    decisions_in_this_fight: usize,
    actions: Vec<Action>,
    observation: Vec<f32>,
    pub frames: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn {
    pub rewards: Vec<f32>,
    pub habits: Vec<Habits>,
    pub ending: Option<Ending>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Won(usize),
    Undecided,
}

impl Arena {
    pub fn new(files: Arc<GameFiles>, settings: &Settings, seed: u64) -> Result<Self, String> {
        let mut seeds = fastrand::Rng::with_seed(seed);
        let played = new_match(&files, settings, seeds.i32(..))?;
        let mut own = Self {
            files,
            settings: *settings,
            played,
            seeds,
            fights: 0,
            decisions_in_this_fight: 0,
            actions: vec![Action { input: Input::default() }; settings.players],
            observation: vec![0.0; OBSERVATION_FLOATS],
            frames: 0,
        };
        own.leave_the_start_room()?;
        Ok(own)
    }

    fn frame(&mut self) -> Result<Reward, String> {
        let reward = self.played.act(&self.actions)?;
        self.played.end_of_frame();
        self.frames += 1;
        Ok(reward)
    }

    fn end_the_fight(&mut self) {
        let last = self.settings.players - 1;
        for seat in 0..last {
            let fighter = self.played.game().controller_handler.players[seat].fighter;
            self.played.game_mut().hurt(fighter, KILLING_BLOW, None);
        }
    }

    fn leave_the_start_room(&mut self) -> Result<(), String> {
        self.actions.fill(Action { input: Input::default() });
        for _ in 0..FRAMES_UNTIL_SOMEONE_CAN_DIE {
            self.frame()?;
        }
        self.end_the_fight();
        self.go_to_the_next_fight()
    }

    fn go_to_the_next_fight(&mut self) -> Result<(), String> {
        self.decisions_in_this_fight = 0;
        self.actions.fill(Action { input: Input::default() });
        for _ in 0..LONGEST_WAY_TO_A_FIGHT_IN_FRAMES {
            self.frame()?;
            let manager = &self.played.game().manager;
            if manager.in_fight && manager.players_alive.len() == self.settings.players {
                return Ok(());
            }
        }
        Err("the next fight never began".into())
    }

    pub fn is_alive(&self, seat: usize) -> bool {
        let game = self.played.game();
        let fighter = game.controller_handler.players[seat].fighter;
        !game.brawl.fighters[fighter].info.is_dead
    }

    pub fn look(&mut self, seat: usize, out: &mut [f32]) -> Result<[f32; 2], String> {
        debug_assert_eq!(out.len(), FEATURES);
        self.played.write_observation(seat, &mut self.observation)?;
        Ok(features::write(&self.observation, seat, out))
    }

    pub fn observe(&mut self, seat: usize) -> Result<&[f32], String> {
        self.played.write_observation(seat, &mut self.observation)?;
        Ok(&self.observation)
    }

    pub fn step(&mut self, choices: &[Choice], toward_the_enemy: &[[f32; 2]]) -> Result<Turn, String> {
        let players = self.settings.players;
        let mut turn = Turn { rewards: vec![0.0; players], habits: vec![Habits::default(); players], ending: None };
        for frame in 0..self.settings.frames_per_decision {
            for ((action, choice), toward) in self.actions.iter_mut().zip(choices).zip(toward_the_enemy) {
                action.input = choice.input(*toward, frame == 0);
            }
            let reward = self.frame()?;
            for (seat, own) in reward.players.iter().enumerate() {
                turn.rewards[seat] += worth(own, &self.settings.reward);
                turn.habits[seat].note(self.played.game(), seat, own);
            }
            turn.ending = self.ending();
            if turn.ending.is_some() {
                break;
            }
        }
        self.decisions_in_this_fight += 1;
        let frames = self.decisions_in_this_fight * self.settings.frames_per_decision;
        if turn.ending.is_none() && frames as f32 > self.settings.longest_fight_seconds * FRAMES_A_SECOND {
            self.end_the_fight();
            turn.ending = Some(Ending::Undecided);
        }
        if turn.ending.is_some() {
            self.begin_again()?;
        }
        Ok(turn)
    }

    fn ending(&self) -> Option<Ending> {
        let game = self.played.game();
        let seat = |fighter: usize| game.controller_handler.players.iter().position(|own| own.fighter == fighter);
        game.happened.iter().find_map(|happening| match happening {
            Happening::Won { winner, .. } => Some(winner.and_then(seat).map_or(Ending::Undecided, Ending::Won)),
            _ => None,
        })
    }

    fn begin_again(&mut self) -> Result<(), String> {
        self.fights += 1;
        if self.fights < FIGHTS_IN_ONE_MATCH {
            return self.go_to_the_next_fight();
        }
        self.fights = 0;
        self.played = new_match(&self.files, &self.settings, self.seeds.i32(..))?;
        self.leave_the_start_room()
    }
}

fn new_match(files: &Arc<GameFiles>, settings: &Settings, seed: i32) -> Result<TrainingMatch, String> {
    let mut played = TrainingMatch::new_with_limits(Arc::clone(files), seed, settings.players, &settings.limits())?;
    played.game_mut().map_selection_handler.random_order_maps = true;
    Ok(played)
}

fn worth(own: &sf_game::PlayerReward, settings: &RewardSettings) -> f32 {
    const FULL_HEALTH: f32 = 100.0;
    let RewardSettings { win, death, full_health_of_damage, weapon } = *settings;
    let damage = |points: f32| points.min(FULL_HEALTH) / FULL_HEALTH * full_health_of_damage;
    f32::from(u8::from(own.round_won)) * win - own.deaths as f32 * death + damage(own.damage_dealt)
        - damage(own.damage_taken)
        + own.weapons_picked_up as f32 * weapon
}
