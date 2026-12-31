use serde::{Deserialize, Serialize};
use sf_game::{ActionLimits, MAX_PLAYERS};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub seed: u64,
    pub threads: usize,
    pub matches_per_thread: usize,
    pub decisions_per_round_of_learning: usize,
    pub players: usize,
    pub frames_per_decision: usize,
    pub longest_fight_seconds: f32,
    pub reaction_seconds: f32,
    pub max_aim_turn_degrees_per_second: f32,
    pub hidden: [usize; 2],
    pub reward: RewardSettings,
    pub learning: LearningSettings,
    pub league: LeagueSettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RewardSettings {
    pub win: f32,
    pub death: f32,
    pub full_health_of_damage: f32,
    pub weapon: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LearningSettings {
    pub rate: f32,
    pub discount: f32,
    pub trace: f32,
    pub clip: f32,
    pub entropy: f32,
    pub value: f32,
    pub passes: usize,
    pub batch: usize,
    pub largest_gradient: f32,
    pub largest_change: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LeagueSettings {
    pub share_against_older_bots: f32,
    pub keep_a_bot_every: u64,
    pub most_bots: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            seed: 1,
            threads: 0,
            matches_per_thread: 8,
            decisions_per_round_of_learning: 128,
            players: 2,
            frames_per_decision: 3,
            longest_fight_seconds: 45.0,
            reaction_seconds: 0.1,
            max_aim_turn_degrees_per_second: 720.0,
            hidden: [256, 256],
            reward: RewardSettings::default(),
            learning: LearningSettings::default(),
            league: LeagueSettings::default(),
        }
    }
}

impl Default for RewardSettings {
    fn default() -> Self {
        Self { win: 1.0, death: 1.0, full_health_of_damage: 0.4, weapon: 0.02 }
    }
}

impl Default for LearningSettings {
    fn default() -> Self {
        Self {
            rate: 3e-4,
            discount: 0.995,
            trace: 0.95,
            clip: 0.2,
            entropy: 0.01,
            value: 0.5,
            passes: 3,
            batch: 8192,
            largest_gradient: 0.5,
            largest_change: 0.03,
        }
    }
}

impl Default for LeagueSettings {
    fn default() -> Self {
        Self { share_against_older_bots: 0.25, keep_a_bot_every: 100, most_bots: 40 }
    }
}

impl Settings {
    pub fn read(text: &str) -> Result<Self, String> {
        let own: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        own.check()?;
        Ok(own)
    }

    pub fn check(&self) -> Result<(), String> {
        let is_share = |share: f32| (0.0..=1.0).contains(&share);
        let Self { players, reward, learning, league, .. } = self;
        let counts = [
            self.matches_per_thread,
            self.decisions_per_round_of_learning,
            self.frames_per_decision,
            self.hidden[0],
            self.hidden[1],
            learning.passes,
            learning.batch,
            league.most_bots,
        ];
        let sizes = [
            self.longest_fight_seconds,
            learning.rate,
            learning.clip,
            learning.largest_gradient,
            learning.largest_change,
        ];
        let weights = [
            self.reaction_seconds,
            self.max_aim_turn_degrees_per_second,
            reward.win,
            reward.death,
            reward.full_health_of_damage,
            reward.weapon,
            learning.entropy,
            learning.value,
        ];
        if !(2..=MAX_PLAYERS).contains(players) {
            return Err(format!("players has to be 2 to {MAX_PLAYERS}"));
        }
        if counts.contains(&0) || league.keep_a_bot_every == 0 {
            return Err("matches, decisions, frames, sizes, passes, batches and bots have to be at least 1".into());
        }
        if !sizes.iter().all(|size| size.is_finite() && *size > 0.0) {
            return Err("lengths, rates and limits have to be more than 0".into());
        }
        if !weights.iter().all(|weight| weight.is_finite() && *weight >= 0.0) {
            return Err("rewards and weights cannot be less than 0".into());
        }
        if ![learning.discount, learning.trace, league.share_against_older_bots].into_iter().all(is_share) {
            return Err("discount, trace and the share against older bots go from 0 to 1".into());
        }
        Ok(())
    }

    pub fn threads(&self) -> usize {
        let all = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        if self.threads == 0 { all } else { self.threads }
    }

    pub fn limits(&self) -> Vec<ActionLimits> {
        let Self { reaction_seconds, max_aim_turn_degrees_per_second, players, .. } = *self;
        vec![ActionLimits { reaction_seconds, max_aim_turn_degrees_per_second }; players]
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;

    #[test]
    fn what_a_file_leaves_out_keeps_its_value() {
        let own = Settings::read("players = 4\n[learning]\nrate = 0.001").expect("settings");
        let wanted = Settings { players: 4, ..Settings::default() };
        assert_eq!((own.players, own.hidden, own.learning.rate.to_bits()), (4, wanted.hidden, 0.001_f32.to_bits()));
        assert_eq!(own.league, wanted.league);
    }

    #[test]
    fn settings_that_cannot_work_are_refused() {
        for text in
            ["players = 1", "hidden = [0, 8]", "[learning]\nrate = -1.0", "[learning]\ndiscount = 2.0", "speed = 1"]
        {
            assert!(Settings::read(text).is_err(), "{text}");
        }
    }
}
