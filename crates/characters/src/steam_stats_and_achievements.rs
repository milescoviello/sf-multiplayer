use std::collections::BTreeMap;

use crate::memory_bucket::MemoryBucket;

pub const STAT_KILLS_KEY: &str = "STAT_Kills";
pub const STAT_SNIPERKILLS_KEY: &str = "STAT_SniperKills";
pub const STAT_LEVELSCOMPLETED: &str = "STAT_LevelsCompleted";
pub const STAT_LEVELSWON: &str = "STAT_LevelsWon";
const LEVELS_OF_THE_GAME: u32 = 94;
const LEVELS_IN_A_GROUP: i32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ELevelGroup {
    From1To32,
    From33To64,
    From65To96,
    From97To128,
    From129To160,
}

impl ELevelGroup {
    pub const ALL: [Self; 5] =
        [Self::From1To32, Self::From33To64, Self::From65To96, Self::From97To128, Self::From129To160];

    pub fn of(self, stat_prefix: &str) -> String {
        const NAMES: [&str; 5] = ["_1to32", "_33to64", "_65to96", "_97to128", "_129to160"];
        format!("{stat_prefix}{}", NAMES[self as usize])
    }
}

macro_rules! achievements {
    ($($name:ident),*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum EAchievement {
            $($name),*
        }

        impl EAchievement {
            pub const ALL: [Self; [$(stringify!($name)),*].len()] = [$(Self::$name),*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$name => stringify!($name)),*
                }
            }
        }
    };
}

achievements!(
    Ace,
    RoyalAce,
    Explorer,
    Conqueror,
    Blackhole,
    DoubleKill,
    TripleKill,
    KillingSpree,
    Rampage,
    Dominating,
    Unstoppable,
    Genocide,
    Godlike,
    WickedStick,
    Snake,
    StickIrvin,
    Ricochet,
    Riposte,
    YourKungFuIsStrong,
    Lightsaber,
    Headshot,
    WhiteDeath,
    Bounce,
    Walkover,
    IceAge,
    BlinkDagger,
    APoultryMeal,
    XiaoXiao
);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AchievementData {
    pub name: String,
    pub description: String,
    pub is_achieved: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UserStatsRequest {
    RequestCurrentStats,
    SetStat(String, i32),
    StoreStats,
    SetAchievement(&'static str),
}

#[derive(Clone, Debug, Default)]
pub struct SteamUserStats {
    pub is_initialized: bool,
    pub takes_requests: bool,
    pub stats: BTreeMap<String, i32>,
    pub achievements: BTreeMap<String, AchievementData>,
    pub requests: Vec<UserStatsRequest>,
}

impl SteamUserStats {
    fn request_current_stats(&mut self) -> bool {
        self.requests.push(UserStatsRequest::RequestCurrentStats);
        self.takes_requests
    }

    fn store_stats(&mut self) -> bool {
        self.requests.push(UserStatsRequest::StoreStats);
        self.takes_requests
    }

    fn get_stat(&self, name: &str) -> i32 {
        self.stats.get(name).copied().unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EResult {
    Ok,
    InvalidParam,
    Fail,
}

#[derive(Clone, Copy, Debug)]
pub enum StatChanged {
    Kills,
    SniperKills,
}

#[derive(Clone, Debug, Default)]
pub struct SteamStatsAndAchievements {
    pub achievements: BTreeMap<EAchievement, AchievementData>,
    pub transient_memory: MemoryBucket,
    persistent_memory: MemoryBucket<StatChanged>,
    pub steam: SteamUserStats,
    has_requested_stats: bool,
    are_stats_valid: bool,
    is_to_store_stats: bool,
}

impl SteamStatsAndAchievements {
    pub fn on_enable(&mut self) {
        if !self.steam.is_initialized {
            return;
        }
        self.has_requested_stats = false;
        self.are_stats_valid = false;
        self.persistent_memory.on_value_changed::<i32>(STAT_SNIPERKILLS_KEY, StatChanged::SniperKills);
        self.persistent_memory.on_value_changed::<i32>(STAT_KILLS_KEY, StatChanged::Kills);
    }

    pub fn state(&self) -> [bool; 3] {
        [self.has_requested_stats, self.are_stats_valid, self.is_to_store_stats]
    }

    pub fn stat(&self, key: &str) -> i32 {
        self.persistent_memory.copy(key).ok().flatten().unwrap_or(0)
    }

    pub fn put_stat(&mut self, key: impl Into<crate::memory_bucket::Key>, value: i32) {
        for changed in self.persistent_memory.put(key, value) {
            match changed {
                StatChanged::Kills => self.on_kills_changed(value),
                StatChanged::SniperKills => self.on_sniper_kills_changed(value),
            }
        }
    }

    fn on_kills_changed(&mut self, value: i32) {
        if value >= 99 {
            self.unlock_achievement(EAchievement::APoultryMeal);
        }
    }

    fn on_sniper_kills_changed(&mut self, value: i32) {
        if value >= 77 {
            self.unlock_achievement(EAchievement::WhiteDeath);
        }
    }

    pub fn update(&mut self) {
        if !self.steam.is_initialized {
            return;
        }
        if !self.has_requested_stats {
            self.has_requested_stats = self.steam.request_current_stats();
        }
        if self.are_stats_valid && self.is_to_store_stats {
            let levels = ELevelGroup::ALL
                .into_iter()
                .flat_map(|group| [group.of(STAT_LEVELSCOMPLETED), group.of(STAT_LEVELSWON)]);
            for name in [STAT_KILLS_KEY.to_owned(), STAT_SNIPERKILLS_KEY.to_owned()].into_iter().chain(levels) {
                let value = self.stat(&name);
                self.steam.requests.push(UserStatsRequest::SetStat(name, value));
            }
            self.is_to_store_stats = !self.steam.store_stats();
        }
    }

    fn get_level_flag_count(&self, stat_prefix: &str) -> u32 {
        ELevelGroup::ALL.into_iter().map(|group| self.stat(&group.of(stat_prefix)).count_ones()).sum()
    }

    fn set_level_flag(&mut self, stat_prefix: &str, level_group: ELevelGroup, bit: i32) {
        let key = level_group.of(stat_prefix);
        let value = self.stat(&key) | 1_i32.wrapping_shl(bit as u32);
        self.put_stat(key, value);
    }

    pub fn on_match_ended(&mut self, level: i32, is_won_here: bool) {
        let group = usize::try_from(level / LEVELS_IN_A_GROUP).ok().and_then(|group| ELevelGroup::ALL.get(group));
        let Some(group) = group.copied() else { return };
        let bit = level % LEVELS_IN_A_GROUP;
        self.set_level_flag(STAT_LEVELSCOMPLETED, group, bit);
        if self.get_level_flag_count(STAT_LEVELSCOMPLETED) >= LEVELS_OF_THE_GAME {
            self.unlock_achievement(EAchievement::Explorer);
        }
        if is_won_here {
            self.set_level_flag(STAT_LEVELSWON, group, bit);
            if self.get_level_flag_count(STAT_LEVELSWON) >= LEVELS_OF_THE_GAME {
                self.unlock_achievement(EAchievement::Conqueror);
            }
        }
    }

    pub fn clean_up_and_store_stats(&mut self) {
        self.transient_memory.clear_memory();
        self.is_to_store_stats = true;
    }

    pub fn unlock_achievement(&mut self, achievement: EAchievement) {
        let Some(own) = self.achievements.get_mut(&achievement).filter(|own| !own.is_achieved) else { return };
        own.is_achieved = true;
        self.steam.requests.push(UserStatsRequest::SetAchievement(achievement.name()));
        self.is_to_store_stats = true;
        let is_achieved = |own: &EAchievement| self.achievements.get(own).is_some_and(|own| own.is_achieved);
        let (last, others) = EAchievement::ALL.split_last().expect("achievements");
        if !is_achieved(last) && others.iter().all(is_achieved) {
            self.unlock_achievement(*last);
        }
    }

    pub fn on_user_stats_received(&mut self, result: EResult) {
        if !self.steam.is_initialized || result != EResult::Ok {
            return;
        }
        self.are_stats_valid = true;
        let known = |own: &EAchievement| self.steam.achievements.get(own.name()).cloned().unwrap_or_default();
        self.achievements = EAchievement::ALL.iter().map(|own| (*own, known(own))).collect();
        let levels = ELevelGroup::ALL
            .into_iter()
            .flat_map(|group| [STAT_LEVELSCOMPLETED, STAT_LEVELSWON].map(|own| group.of(own)));
        for name in [STAT_KILLS_KEY.to_owned(), STAT_SNIPERKILLS_KEY.to_owned()].into_iter().chain(levels) {
            let value = self.steam.get_stat(&name);
            self.put_stat(name, value);
        }
    }

    pub fn on_user_stats_stored(&mut self, result: EResult) {
        if result == EResult::InvalidParam {
            self.on_user_stats_received(EResult::Ok);
        }
    }
}
