use std::time::{Duration, Instant};

use crate::actions::{Choice, LOGITS, draw};
use crate::arena::{Arena, Ending};
use crate::features::FEATURES;
use crate::league::{League, OlderBot};
use crate::network::{Activations, Network, Sparse};
use crate::settings::Settings;

#[derive(Clone, Debug, Default)]
pub struct Samples {
    ends: Vec<usize>,
    columns: Vec<u16>,
    values: Vec<f32>,
    pub choices: Vec<Choice>,
    pub log_shares: Vec<f32>,
    pub worths: Vec<f32>,
    pub advantages: Vec<f32>,
}

impl Samples {
    pub fn len(&self) -> usize {
        self.choices.len()
    }

    pub fn is_empty(&self) -> bool {
        self.choices.is_empty()
    }

    pub fn clear(&mut self) {
        self.ends.clear();
        self.columns.clear();
        self.values.clear();
        self.choices.clear();
        self.log_shares.clear();
        self.worths.clear();
        self.advantages.clear();
    }

    pub fn input(&self, index: usize) -> Sparse<'_> {
        let place = index.checked_sub(1).map_or(0, |before| self.ends[before])..self.ends[index];
        Sparse { columns: &self.columns[place.clone()], values: &self.values[place] }
    }

    pub fn push(&mut self, features: &[f32], choice: Choice, log_share: f32, worth: f32) -> usize {
        for (column, value) in features.iter().enumerate().filter(|(_, value)| **value != 0.0) {
            self.columns.push(column as u16);
            self.values.push(*value);
        }
        self.ends.push(self.columns.len());
        self.choices.push(choice);
        self.log_shares.push(log_share);
        self.worths.push(worth);
        self.advantages.push(0.0);
        self.choices.len() - 1
    }
}

#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub fights: u64,
    pub fights_nobody_won: u64,
    pub decisions_in_fights: u64,
    pub against_older_bots: Vec<(u64, f32)>,
}

impl Tally {
    pub fn add(&mut self, other: Self) {
        self.fights += other.fights;
        self.fights_nobody_won += other.fights_nobody_won;
        self.decisions_in_fights += other.decisions_in_fights;
        self.against_older_bots.extend(other.against_older_bots);
    }
}

#[derive(Default)]
struct Track {
    samples: Vec<usize>,
    rewards: Vec<f32>,
    is_end: Vec<bool>,
}

impl Track {
    fn weigh(&self, samples: &mut Samples, worth_of_what_follows: f32, discount: f32, trace: f32) {
        let (mut advantage, mut next) = (0.0, worth_of_what_follows);
        for ((sample, reward), is_end) in self.samples.iter().zip(&self.rewards).zip(&self.is_end).rev() {
            let goes_on = if *is_end { 0.0 } else { 1.0 };
            let worth = samples.worths[*sample];
            let surprise = reward + discount * next * goes_on - worth;
            advantage = surprise + discount * trace * goes_on * advantage;
            samples.advantages[*sample] = advantage;
            next = worth;
        }
    }
}

pub struct Table {
    pub arena: Arena,
    pub samples: Samples,
    pub tally: Result<Tally, String>,
    pub took: Duration,
    random: fastrand::Rng,
    opponent: Option<OlderBot>,
}

pub struct Mind {
    at: Activations,
    pub features: Vec<f32>,
    columns: Vec<u16>,
    values: Vec<f32>,
}

impl Mind {
    pub fn of(network: &Network) -> Self {
        Self { at: Activations::of(network.shape), features: vec![0.0; FEATURES], columns: vec![], values: vec![] }
    }

    pub fn think(&mut self, network: &Network) -> (&[f32], f32) {
        self.columns.clear();
        self.values.clear();
        for (column, value) in self.features.iter().enumerate().filter(|(_, value)| **value != 0.0) {
            self.columns.push(column as u16);
            self.values.push(*value);
        }
        network.forward(Sparse { columns: &self.columns, values: &self.values }, &mut self.at);
        (&self.at.outputs[..LOGITS], self.at.outputs[LOGITS])
    }
}

impl Table {
    pub fn new(arena: Arena, seed: u64) -> Self {
        Self {
            arena,
            samples: Samples::default(),
            tally: Ok(Tally::default()),
            took: Duration::ZERO,
            random: fastrand::Rng::with_seed(seed),
            opponent: None,
        }
    }

    pub fn play(&mut self, network: &Network, league: &League, settings: &Settings) {
        let began = Instant::now();
        self.tally = self.fight(network, league, settings);
        self.took = began.elapsed();
    }

    fn fight(&mut self, network: &Network, league: &League, settings: &Settings) -> Result<Tally, String> {
        self.samples.clear();
        let players = settings.players;
        let mut tally = Tally::default();
        let mut tracks: Vec<Track> = (0..players).map(|_| Track::default()).collect();
        let mut mind = Mind::of(network);
        for _ in 0..settings.decisions_per_round_of_learning {
            let mut choices = vec![Choice::default(); players];
            let mut toward = vec![[1.0, 0.0]; players];
            let mut learns = vec![false; players];
            for seat in 0..players {
                if !self.arena.is_alive(seat) {
                    continue;
                }
                toward[seat] = self.arena.look(seat, &mut mind.features)?;
                let older = self.opponent.as_ref().filter(|_| seat > 0);
                let (logits, worth) = mind.think(older.map_or(network, |bot| &bot.network));
                let (choice, log_share) = draw(logits, &mut self.random);
                choices[seat] = choice;
                if older.is_none() {
                    learns[seat] = true;
                    tracks[seat].samples.push(self.samples.push(&mind.features, choice, log_share, worth));
                }
            }
            let turn = self.arena.step(&choices, &toward)?;
            for seat in (0..players).filter(|seat| learns[*seat]) {
                let is_end = turn.ending.is_some() || !self.arena.is_alive(seat);
                tracks[seat].rewards.push(turn.rewards[seat]);
                tracks[seat].is_end.push(is_end);
            }
            tally.decisions_in_fights += 1;
            if let Some(ending) = turn.ending {
                tally.fights += 1;
                tally.fights_nobody_won += u64::from(ending == Ending::Undecided);
                if let Some(bot) = &self.opponent {
                    let score = match ending {
                        Ending::Won(0) => 1.0,
                        Ending::Won(_) => 0.0,
                        Ending::Undecided => 0.5,
                    };
                    tally.against_older_bots.push((bot.name, score));
                }
                self.opponent = league.choose(settings.league.share_against_older_bots, &mut self.random);
            }
        }
        for (seat, track) in tracks.iter().enumerate() {
            let goes_on = track.is_end.last().is_some_and(|is_end| !is_end);
            let worth = if goes_on {
                self.arena.look(seat, &mut mind.features)?;
                mind.think(network).1
            } else {
                0.0
            };
            track.weigh(&mut self.samples, worth, settings.learning.discount, settings.learning.trace);
        }
        Ok(tally)
    }
}

#[cfg(test)]
mod tests {
    use super::{Samples, Track};
    use crate::actions::Choice;

    #[test]
    fn a_reward_reaches_back_to_what_led_there_but_not_into_the_fight_before() {
        let mut samples = Samples::default();
        for worth in [0.0, 0.5, 0.25] {
            samples.push(&[0.0, 1.0, 0.0, 2.0], Choice::default(), 0.0, worth);
        }
        let track = Track { samples: vec![0, 1, 2], rewards: vec![1.0, 0.0, -1.0], is_end: vec![true, false, false] };
        track.weigh(&mut samples, 0.5, 0.5, 0.5);
        let last = -1.0 + 0.5 * 0.5 - 0.25;
        let wanted: [f32; 3] = [1.0, 0.5 * 0.25 - 0.5 + 0.25 * last, last];
        assert_eq!(samples.advantages.iter().map(|own| own.to_bits()).collect::<Vec<_>>(), wanted.map(f32::to_bits));
        assert_eq!((samples.input(1).columns, samples.input(2).values), (&[1, 3][..], &[1.0, 2.0][..]));
    }
}
