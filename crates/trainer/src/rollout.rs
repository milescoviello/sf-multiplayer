use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use crate::actions::{Choice, Urge, draw, usual_shares};
use crate::aim::Aims;
use crate::arena::{Arena, Ending, no_aims};
use crate::bot::{Brain, Shapes};
use crate::habits::Habits;
use crate::league::{League, OlderBot};
use crate::network::{Activations, Network, Sparse};
use crate::outcome::died_by_itself;
use crate::rivals::Rival;
use crate::settings::{LeagueSettings, LearningSettings, Settings};
use crate::sight::FEATURES;
use crate::sparring::sparring;
use crate::starts::{Starts, map_of};

#[derive(Clone, Debug, Default)]
pub struct Samples {
    ends: Vec<usize>,
    columns: Vec<u16>,
    values: Vec<f32>,
    pub urges: Vec<Urge>,
    pub choices: Vec<Choice>,
    pub log_shares: Vec<f32>,
    pub worths: Vec<f32>,
    pub advantages: Vec<f32>,
    pub worths_learned: Vec<f32>,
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
        self.urges.clear();
        self.choices.clear();
        self.log_shares.clear();
        self.worths.clear();
        self.advantages.clear();
        self.worths_learned.clear();
    }

    pub fn input(&self, index: usize) -> Sparse<'_> {
        let place = index.checked_sub(1).map_or(0, |before| self.ends[before])..self.ends[index];
        Sparse { columns: &self.columns[place.clone()], values: &self.values[place] }
    }

    pub fn push(&mut self, features: &[f32], urge: Urge, choice: Choice, log_share: f32, worth: f32) -> usize {
        for (column, value) in features.iter().enumerate().filter(|(_, value)| **value != 0.0) {
            self.columns.push(column as u16);
            self.values.push(*value);
        }
        self.ends.push(self.columns.len());
        self.urges.push(urge);
        self.choices.push(choice);
        self.log_shares.push(log_share);
        self.worths.push(worth);
        self.advantages.push(0.0);
        self.worths_learned.push(0.0);
        self.choices.len() - 1
    }
}

#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub fights: u64,
    pub fights_nobody_won: u64,
    pub broken_matches: u64,
    pub decisions_in_fights: u64,
    pub against_older_bots: Vec<(u64, f32)>,
    pub against_the_fixed_opponent: Vec<f32>,
    pub against_rivals: Vec<f32>,
    pub lost_on: Vec<(String, f32)>,
    pub habits: Habits,
}

impl Tally {
    pub fn add(&mut self, other: Self) {
        self.fights += other.fights;
        self.fights_nobody_won += other.fights_nobody_won;
        self.broken_matches += other.broken_matches;
        self.decisions_in_fights += other.decisions_in_fights;
        self.against_older_bots.extend(other.against_older_bots);
        self.against_the_fixed_opponent.extend(other.against_the_fixed_opponent);
        self.against_rivals.extend(other.against_rivals);
        self.lost_on.extend(other.lost_on);
        self.habits.add(&other.habits);
    }
}

#[derive(Default)]
struct Track {
    samples: Vec<usize>,
    rewards: Vec<f32>,
    is_end: Vec<bool>,
}

impl Track {
    fn weigh(&self, samples: &mut Samples, worth_of_what_follows: f32, settings: &LearningSettings) {
        let LearningSettings { discount, trace, trace_of_the_judge, .. } = *settings;
        let (mut advantage, mut miss, mut next) = (0.0, 0.0, worth_of_what_follows);
        for ((sample, reward), is_end) in self.samples.iter().zip(&self.rewards).zip(&self.is_end).rev() {
            let goes_on = if *is_end { 0.0 } else { 1.0 };
            let worth = samples.worths[*sample];
            let surprise = reward + discount * next * goes_on - worth;
            advantage = surprise + discount * trace * goes_on * advantage;
            miss = surprise + discount * trace_of_the_judge * goes_on * miss;
            samples.advantages[*sample] = advantage;
            samples.worths_learned[*sample] = worth + miss;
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
    opponent: Opponent,
    seat_of_the_learner: usize,
}

enum Opponent {
    Itself,
    Older(OlderBot),
    Fixed,
    Rivals(Vec<Rival>),
}

impl Opponent {
    fn choose(league: &League, settings: &LeagueSettings, players: usize, random: &mut fastrand::Rng) -> Self {
        let place = random.f32();
        if place < settings.share_against_the_fixed_opponent {
            return Self::Fixed;
        }
        let place = place - settings.share_against_the_fixed_opponent;
        if place < settings.share_against_rivals {
            return Self::Rivals((0..players).map(|_| Rival::draw(random)).collect());
        }
        let is_older = place - settings.share_against_rivals < settings.share_against_older_bots;
        league.choose(random).filter(|_| is_older).map_or(Self::Itself, Self::Older)
    }
}

pub struct Mind {
    mover: Activations,
    judge: Activations,
    pub features: Vec<f32>,
    columns: Vec<u16>,
    values: Vec<f32>,
}

impl Mind {
    pub fn of(shapes: Shapes) -> Self {
        Self {
            mover: Activations::of(shapes.mover),
            judge: Activations::of(shapes.judge),
            features: vec![0.0; FEATURES],
            columns: vec![],
            values: vec![],
        }
    }

    pub fn worth(&mut self, judge: &Network) -> f32 {
        self.note_what_is_seen();
        judge.forward(Sparse { columns: &self.columns, values: &self.values }, &mut self.judge);
        self.judge.outputs[0]
    }

    pub fn think(&mut self, mover: &Network, urge: Urge) -> &[f32] {
        self.note_what_is_seen();
        mover.forward(Sparse { columns: &self.columns, values: &self.values }, &mut self.mover);
        for (output, usual) in self.mover.outputs.iter_mut().zip(usual_shares(urge)) {
            *output += usual.max(f32::MIN_POSITIVE).ln();
        }
        &self.mover.outputs
    }

    fn note_what_is_seen(&mut self) {
        self.columns.clear();
        self.values.clear();
        for (column, value) in self.features.iter().enumerate().filter(|(_, value)| **value != 0.0) {
            self.columns.push(column as u16);
            self.values.push(*value);
        }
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
            opponent: Opponent::Itself,
            seat_of_the_learner: 0,
        }
    }

    pub fn play(&mut self, brain: &Brain, league: &League, starts: &Starts, settings: &Settings) {
        let began = Instant::now();
        let fight = AssertUnwindSafe(|| self.fight(brain, league, starts, settings));
        self.tally = catch_unwind(fight).unwrap_or_else(|_| self.give_up_a_broken_match(starts));
        self.took = began.elapsed();
    }

    // The game's physics now and then ends in numbers that are none. That costs this match and not the training.
    fn give_up_a_broken_match(&mut self, starts: &Starts) -> Result<Tally, String> {
        self.samples.clear();
        self.opponent = Opponent::Itself;
        self.arena.begin_again(starts)?;
        Ok(Tally { broken_matches: 1, ..Tally::default() })
    }

    fn fight(&mut self, brain: &Brain, league: &League, starts: &Starts, settings: &Settings) -> Result<Tally, String> {
        self.samples.clear();
        let players = self.arena.players;
        let mut tally = Tally::default();
        let mut tracks: Vec<Track> = (0..players).map(|_| Track::default()).collect();
        let mut mind = Mind::of(brain.shapes());
        for _ in 0..settings.decisions_per_round_of_learning {
            let (choices, aims, learns) = self.decide(brain, &mut tracks, &mut mind);
            let turn = self.arena.step(&choices, &aims);
            for seat in (0..players).filter(|seat| learns[*seat]) {
                let is_end = turn.ending.is_some() || !self.arena.is_alive(seat);
                tracks[seat].rewards.push(turn.rewards[seat]);
                tracks[seat].is_end.push(is_end);
            }
            tally.decisions_in_fights += 1;
            for (seat, habits) in turn.habits.iter().enumerate().filter(|(seat, _)| learns[*seat]) {
                tally.habits.add(habits);
                tally.habits.fights += u64::from(turn.ending.is_some() || !self.arena.is_alive(seat));
            }
            let is_lost = !matches!(self.opponent, Opponent::Itself) && !self.arena.is_alive(self.seat_of_the_learner);
            if turn.ending.is_none() && !is_lost {
                continue;
            }
            tally.fights += 1;
            tally.fights_nobody_won += u64::from(turn.ending == Some(Ending::Undecided));
            let score = match turn.ending {
                Some(Ending::Won(seat)) if seat == self.seat_of_the_learner => 1.0,
                Some(Ending::Undecided) => 0.5,
                Some(Ending::Won(_)) | None => 0.0,
            };
            match &self.opponent {
                Opponent::Itself => {}
                Opponent::Older(bot) => tally.against_older_bots.push((bot.name, score)),
                Opponent::Fixed => tally.against_the_fixed_opponent.push(score),
                Opponent::Rivals(_) => tally.against_rivals.push(score),
            }
            let lost = match &self.opponent {
                Opponent::Itself => {
                    f32::from(u8::from((0..players).any(|seat| died_by_itself(&self.arena.game, seat))))
                }
                _ => 1.0 - score,
            };
            tally.lost_on.push((map_of(&self.arena.game), lost));
            self.opponent = Opponent::choose(league, &settings.league, players, &mut self.random);
            self.seat_of_the_learner = self.random.usize(..players);
            self.arena.begin_again(starts)?;
            if matches!(self.opponent, Opponent::Rivals(_))
                && self.random.f32() < settings.league.share_of_rivals_with_a_gun
            {
                (0..players)
                    .filter(|seat| *seat != self.seat_of_the_learner)
                    .for_each(|seat| self.arena.hand_a_gun_to(seat));
            }
        }
        for (seat, track) in tracks.iter().enumerate() {
            let worth = if track.is_end.last().is_some_and(|is_end| !is_end) {
                self.arena.look(seat, &mut mind.features);
                mind.worth(&brain.judge)
            } else {
                0.0
            };
            track.weigh(&mut self.samples, worth, &settings.learning);
        }
        Ok(tally)
    }

    fn decide(&mut self, brain: &Brain, tracks: &mut [Track], mind: &mut Mind) -> (Vec<Choice>, Vec<Aims>, Vec<bool>) {
        let players = self.arena.players;
        let (mut choices, mut aims) = (vec![Choice::default(); players], no_aims(players));
        let mut learns = vec![false; players];
        for seat in (0..players).filter(|seat| self.arena.is_alive(*seat)).collect::<Vec<_>>() {
            if matches!(self.opponent, Opponent::Fixed) && seat != self.seat_of_the_learner {
                (choices[seat], aims[seat]) = sparring(&self.arena.game, &self.arena.eyes, seat);
                continue;
            }
            if let Opponent::Rivals(rivals) = &mut self.opponent
                && seat != self.seat_of_the_learner
            {
                (choices[seat], aims[seat]) = rivals[seat].choose(&self.arena, seat);
                continue;
            }
            aims[seat] = self.arena.look(seat, &mut mind.features);
            let urge = self.arena.urge(seat);
            let older = match &self.opponent {
                Opponent::Older(bot) if seat != self.seat_of_the_learner => Some(&bot.network),
                _ => None,
            };
            let mover = older.map_or(&brain.mover, |older| older);
            let (choice, log_share) = draw(mind.think(mover, urge), &mut self.random);
            choices[seat] = choice;
            if older.is_none() {
                learns[seat] = true;
                let worth = mind.worth(&brain.judge);
                tracks[seat].samples.push(self.samples.push(&mind.features, urge, choice, log_share, worth));
            }
        }
        (choices, aims, learns)
    }
}

#[cfg(test)]
mod tests {
    use super::{Samples, Track};
    use crate::actions::{Choice, Urge};
    use crate::settings::LearningSettings;

    #[test]
    fn a_reward_reaches_back_to_what_led_there_but_not_into_the_fight_before() {
        let mut samples = Samples::default();
        for worth in [0.0, 0.5, 0.25] {
            samples.push(&[0.0, 1.0, 0.0, 2.0], Urge::default(), Choice::default(), 0.0, worth);
        }
        let track = Track { samples: vec![0, 1, 2], rewards: vec![1.0, 0.0, -1.0], is_end: vec![true, false, false] };
        let settings = LearningSettings { discount: 0.5, trace: 0.5, trace_of_the_judge: 1.0, ..Default::default() };
        track.weigh(&mut samples, 0.5, &settings);
        let last = -1.0 + 0.5 * 0.5 - 0.25;
        let wanted: [f32; 3] = [1.0, 0.5 * 0.25 - 0.5 + 0.25 * last, last];
        assert_eq!(samples.advantages.iter().map(|own| own.to_bits()).collect::<Vec<_>>(), wanted.map(f32::to_bits));
        let learned: [f32; 3] = [1.0, 0.5 * (0.5 * 0.5 - 1.0), 0.5 * 0.5 - 1.0];
        assert_eq!(
            samples.worths_learned.iter().map(|own| own.to_bits()).collect::<Vec<_>>(),
            learned.map(f32::to_bits)
        );
        assert_eq!((samples.input(1).columns, samples.input(2).values), (&[1, 3][..], &[1.0, 2.0][..]));
    }
}
