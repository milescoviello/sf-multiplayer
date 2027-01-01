use serde::{Deserialize, Serialize};

use crate::foresight::Foresight;

pub const FRAMES_A_SECOND: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub seed: u64,
    pub threads: usize,
    pub matches_per_thread: usize,
    pub decisions_per_round_of_learning: usize,
    pub frames_per_decision: usize,
    pub longest_fight_seconds: f32,
    pub hidden: [usize; 2],
    pub matches: MatchSettings,
    pub reward: RewardSettings,
    pub learning: LearningSettings,
    pub league: LeagueSettings,
    pub school: SchoolSettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MatchSettings {
    pub share_with_three_players: f32,
    pub share_with_four_players: f32,
    pub share_with_other_rules: f32,
    pub share_with_delay: f32,
    pub longest_delay_in_frames: usize,
    pub share_with_another_frame_rate: f32,
    pub frame_rates: [f32; 2],
    pub share_of_situations: f32,
    pub starts: usize,
    pub new_starts_per_round: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RewardSettings {
    pub win: f32,
    pub death: f32,
    pub full_health_of_damage: f32,
    pub undecided: f32,
    pub block: f32,
    pub wasted_magazine: f32,
    pub weapon: f32,
    pub guidance: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LearningSettings {
    pub rate: f32,
    pub discount: f32,
    pub trace: f32,
    pub clip: f32,
    pub exploration: f32,
    pub value: f32,
    pub passes: usize,
    pub batch: usize,
    pub largest_gradient: f32,
    pub largest_change: f32,
    pub rounds_averaged: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SchoolSettings {
    pub desks_per_thread: usize,
    pub decisions_per_round: usize,
    pub most_lessons: usize,
    pub batches_per_round: usize,
    pub batch: usize,
    pub weight: f32,
    pub foresight: Foresight,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LeagueSettings {
    pub share_against_older_bots: f32,
    pub share_against_the_fixed_opponent: f32,
    pub share_against_rivals: f32,
    pub share_of_rivals_with_a_gun: f32,
    pub keep_a_bot_every: u64,
    pub most_bots: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            seed: 1,
            threads: 0,
            matches_per_thread: 8,
            decisions_per_round_of_learning: 256,
            frames_per_decision: 2,
            longest_fight_seconds: 45.0,
            hidden: [256, 256],
            matches: MatchSettings::default(),
            reward: RewardSettings::default(),
            learning: LearningSettings::default(),
            league: LeagueSettings::default(),
            school: SchoolSettings::default(),
        }
    }
}

impl Default for SchoolSettings {
    fn default() -> Self {
        Self {
            desks_per_thread: 0,
            decisions_per_round: 12,
            most_lessons: 6000,
            batches_per_round: 2,
            batch: 2048,
            weight: 0.3,
            foresight: Foresight::default(),
        }
    }
}

impl Default for MatchSettings {
    fn default() -> Self {
        Self {
            share_with_three_players: 0.125,
            share_with_four_players: 0.125,
            share_with_other_rules: 0.5,
            share_with_delay: 0.25,
            longest_delay_in_frames: 9,
            share_with_another_frame_rate: 0.7,
            frame_rates: [20.0, 1000.0],
            share_of_situations: 0.6,
            starts: 240,
            new_starts_per_round: 2,
        }
    }
}

impl Default for RewardSettings {
    fn default() -> Self {
        Self {
            win: 1.0,
            death: 1.0,
            full_health_of_damage: 0.4,
            undecided: 0.5,
            block: 0.08,
            wasted_magazine: 0.1,
            weapon: 0.25,
            guidance: 1.0,
        }
    }
}

impl Default for LearningSettings {
    fn default() -> Self {
        Self {
            rate: 1e-4,
            discount: 0.997,
            trace: 0.95,
            clip: 0.2,
            exploration: 0.003,
            value: 0.5,
            passes: 3,
            batch: 16_384,
            largest_gradient: 0.5,
            largest_change: 0.015,
            rounds_averaged: 400,
        }
    }
}

impl Default for LeagueSettings {
    fn default() -> Self {
        Self {
            share_against_older_bots: 0.2,
            share_against_the_fixed_opponent: 0.05,
            share_against_rivals: 0.35,
            share_of_rivals_with_a_gun: 0.5,
            keep_a_bot_every: 100,
            most_bots: 40,
        }
    }
}

fn unknown_in(given: &toml::Table, known: &toml::Table) -> Option<String> {
    given.iter().find_map(|(name, value)| match (value, known.get(name)) {
        (_, None) => Some(name.clone()),
        (toml::Value::Table(given), Some(toml::Value::Table(known))) => unknown_in(given, known),
        _ => None,
    })
}

impl MatchSettings {
    #[must_use]
    pub fn as_in_a_window(self, frames_a_second: f32) -> Self {
        Self {
            share_with_other_rules: 0.0,
            share_with_delay: 0.0,
            share_of_situations: 0.0,
            share_with_another_frame_rate: 1.0,
            frame_rates: [frames_a_second; 2],
            ..self
        }
    }
}

impl Settings {
    pub fn read(text: &str) -> Result<Self, String> {
        let given: toml::Table = toml::from_str(text).map_err(|error| error.to_string())?;
        let known = toml::Table::try_from(Self::default()).map_err(|error| error.to_string())?;
        if let Some(name) = unknown_in(&given, &known) {
            return Err(format!("there is no setting called {name}"));
        }
        let own: Self = given.try_into().map_err(|error: toml::de::Error| error.to_string())?;
        own.check()?;
        Ok(own)
    }

    pub fn check(&self) -> Result<(), String> {
        let is_share = |share: f32| (0.0..=1.0).contains(&share);
        let Self { matches, reward, learning, league, .. } = self;
        let counts = [
            self.matches_per_thread,
            self.decisions_per_round_of_learning,
            self.frames_per_decision,
            self.hidden[0],
            self.hidden[1],
            learning.passes,
            learning.batch,
            league.most_bots,
            matches.starts,
        ];
        let sizes = [
            self.longest_fight_seconds,
            learning.rate,
            learning.clip,
            learning.largest_gradient,
            learning.largest_change,
            matches.frame_rates[0],
            matches.frame_rates[1] - matches.frame_rates[0] + 1.0,
        ];
        let weights = [
            reward.win,
            reward.death,
            reward.full_health_of_damage,
            reward.undecided,
            reward.block,
            reward.wasted_magazine,
            reward.weapon,
            reward.guidance,
            learning.exploration,
            learning.value,
            self.school.weight,
        ];
        if counts.contains(&0) || league.keep_a_bot_every == 0 || learning.rounds_averaged == 0 {
            return Err("matches, decisions, frames, sizes, passes, batches and bots have to be at least 1".into());
        }
        if !sizes.iter().all(|size| size.is_finite() && *size > 0.0) {
            return Err("lengths, rates and limits have to be more than 0".into());
        }
        if !weights.iter().all(|weight| weight.is_finite() && *weight >= 0.0) {
            return Err("rewards and weights cannot be less than 0".into());
        }
        let shares = [
            learning.discount,
            learning.trace,
            league.share_against_older_bots + league.share_against_the_fixed_opponent + league.share_against_rivals,
            league.share_against_the_fixed_opponent,
            league.share_against_rivals,
            matches.share_with_other_rules,
            matches.share_with_delay,
            matches.share_with_another_frame_rate,
            matches.share_of_situations,
            matches.share_with_three_players + matches.share_with_four_players,
        ];
        if !shares.into_iter().all(is_share)
            || matches.share_with_three_players.min(matches.share_with_four_players) < 0.0
        {
            return Err(
                "discount, trace and shares go from 0 to 1, also those of three and four players together".into()
            );
        }
        Ok(())
    }

    pub fn seconds_per_decision(&self) -> f32 {
        self.frames_per_decision as f32 / FRAMES_A_SECOND
    }

    pub fn threads(&self) -> usize {
        let all = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        if self.threads == 0 { all } else { self.threads }
    }

    pub fn count_of_matches(&self) -> usize {
        self.threads() * self.matches_per_thread
    }

    pub fn players_in(&self, place: usize) -> usize {
        let MatchSettings { share_with_three_players: three, share_with_four_players: four, .. } = self.matches;
        let share = (place as f32 + 0.5) / self.count_of_matches() as f32;
        if share < four {
            4
        } else if share < four + three {
            3
        } else {
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;

    #[test]
    fn what_a_file_leaves_out_keeps_its_value() {
        let own = Settings::read("seed = 4\n[learning]\nrate = 0.001").expect("settings");
        let wanted = Settings { seed: 4, ..Settings::default() };
        assert_eq!((own.seed, own.hidden, own.learning.rate.to_bits()), (4, wanted.hidden, 0.001_f32.to_bits()));
        assert_eq!(own.league, wanted.league);
        let own = Settings::read("[school.foresight]\nideas = 3").expect("settings of a bot from before");
        assert_eq!((own.school.foresight.ideas, own.school.foresight.tries_of_each), (3, 2));
    }

    #[test]
    fn settings_that_cannot_work_are_refused() {
        for text in [
            "matches_per_thread = 0",
            "hidden = [0, 8]",
            "[learning]\nrate = -1.0",
            "[learning]\ndiscount = 2.0",
            "speed = 1",
            "[school.foresight]\nspeed = 1",
        ] {
            assert!(Settings::read(text).is_err(), "{text}");
        }
    }
}
