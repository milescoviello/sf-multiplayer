use crate::controller::Controller;
use crate::memory_bucket::{BlockData, MemoryBucket};
use crate::steam_stats_and_achievements::{EAchievement, STAT_KILLS_KEY, SteamStatsAndAchievements};

const ROUND_KILLS: &str = "RoundKills";
const MULTI_KILL: &str = "MultiKill";
const KILLING_SPREE: &str = "KillingSpree";
const DAMAGE_TAKEN: &str = "DamageTaken";
const DEATHS_BY_FALLING: &str = "DeathsByFalling";
const LAST_KILL_TIME_STAMP: &str = "LastKillTimeStamp";
const DAMAGE_TAKEN_TIME_STAMP: &str = "DamageTakenTimeStamp";
const DAMAGE_GIVEN_TIME_STAMP: &str = "DamageGivenTimeStamp";
const BLOCK_DATA: &str = "BlockData";
const BLINK_DAGGER_KILLS: &str = "BlinkDaggerKills";

#[derive(Clone, Copy, Debug)]
pub enum CounterChanged {
    RoundKills,
    MultiKill,
    KillingSpree,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EMemoryBucketType {
    Transient,
    Persistent,
}

#[derive(Clone, Debug)]
pub(crate) struct Memories {
    transient: MemoryBucket<CounterChanged>,
    persistent: MemoryBucket<CounterChanged>,
}

impl Default for Memories {
    fn default() -> Self {
        let (mut transient, mut persistent) = (MemoryBucket::default(), MemoryBucket::default());
        transient.on_value_changed::<i32>(ROUND_KILLS, CounterChanged::RoundKills);
        transient.on_value_changed::<i32>(MULTI_KILL, CounterChanged::MultiKill);
        persistent.on_value_changed::<i32>(KILLING_SPREE, CounterChanged::KillingSpree);
        Self { transient, persistent }
    }
}

fn number(bucket: &MemoryBucket<CounterChanged>, key: &str) -> i32 {
    bucket.copy(key).ok().flatten().unwrap_or(0)
}

fn moment(bucket: &MemoryBucket<CounterChanged>, key: &str) -> f32 {
    bucket.copy(key).ok().flatten().unwrap_or(0.0)
}

impl Controller {
    pub fn get_memory_bucket(&mut self, bucket_type: EMemoryBucketType) -> &mut MemoryBucket<CounterChanged> {
        match bucket_type {
            EMemoryBucketType::Transient => &mut self.memories.transient,
            EMemoryBucketType::Persistent => &mut self.memories.persistent,
        }
    }

    fn count_one_more(
        &mut self,
        bucket_type: EMemoryBucketType,
        key: &'static str,
        steam: &mut SteamStatsAndAchievements,
    ) {
        let bucket = self.get_memory_bucket(bucket_type);
        let count = number(bucket, key) + 1;
        for changed in bucket.put(key, count) {
            match changed {
                CounterChanged::RoundKills => self.on_round_kill_counter_changed(count, steam),
                CounterChanged::MultiKill => Self::on_multi_kill(count, steam),
                CounterChanged::KillingSpree => Self::on_killing_spree_changed(count, steam),
            }
        }
    }

    pub fn on_round_kill_counter_changed(&self, new_value: i32, steam: &mut SteamStatsAndAchievements) {
        if new_value >= 3 {
            steam.unlock_achievement(EAchievement::Ace);
            if moment(&self.memories.transient, DAMAGE_TAKEN) <= 0.0 {
                steam.unlock_achievement(EAchievement::RoyalAce);
            }
        }
    }

    pub fn on_multi_kill(kill_count: i32, steam: &mut SteamStatsAndAchievements) {
        match kill_count {
            2 => steam.unlock_achievement(EAchievement::DoubleKill),
            3 => steam.unlock_achievement(EAchievement::TripleKill),
            _ => {}
        }
    }

    pub fn on_killing_spree_changed(new_value: i32, steam: &mut SteamStatsAndAchievements) {
        const FROM_FOUR_ON: [EAchievement; 7] = [
            EAchievement::KillingSpree,
            EAchievement::Rampage,
            EAchievement::Dominating,
            EAchievement::Unstoppable,
            EAchievement::Genocide,
            EAchievement::Godlike,
            EAchievement::WickedStick,
        ];
        if let Some(achievement) = usize::try_from(new_value - 4).ok().and_then(|above| FROM_FOUR_ON.get(above)) {
            steam.unlock_achievement(*achievement);
        }
    }

    pub fn on_killed_enemy(&mut self, enemy_is_ai: bool, since_level_load: f32, steam: &mut SteamStatsAndAchievements) {
        const STILL_THE_SAME_KILL: f32 = 2.0;
        if enemy_is_ai {
            return;
        }
        let since = since_level_load - moment(&self.memories.transient, LAST_KILL_TIME_STAMP);
        if self.has_control {
            if since > STILL_THE_SAME_KILL {
                let _ = self.memories.transient.take::<i32>(MULTI_KILL);
            }
            self.count_one_more(EMemoryBucketType::Transient, MULTI_KILL, steam);
            self.count_one_more(EMemoryBucketType::Transient, ROUND_KILLS, steam);
            self.count_one_more(EMemoryBucketType::Persistent, KILLING_SPREE, steam);
            steam.put_stat(STAT_KILLS_KEY, steam.stat(STAT_KILLS_KEY) + 1);
        }
        self.memories.transient.put(LAST_KILL_TIME_STAMP, since_level_load);
    }

    pub fn on_death(&mut self) {
        if self.has_control {
            let _ = self.memories.persistent.take::<i32>(KILLING_SPREE);
        }
    }

    pub fn on_unload_map(&mut self) {
        if self.has_control {
            self.memories.transient.clear_memory();
        }
    }

    pub fn on_take_damage(&mut self, damage_taken: f32, since_level_load: f32) {
        if self.has_control {
            let bucket = &mut self.memories.transient;
            bucket.put(DAMAGE_TAKEN, moment(bucket, DAMAGE_TAKEN) + damage_taken);
            bucket.put(DAMAGE_TAKEN_TIME_STAMP, since_level_load);
        }
    }

    pub(crate) fn remember_the_block(&mut self, own: usize, since_level_load: f32) {
        if self.has_control {
            let data = BlockData { blocker: Some(own), block_time_stamp: since_level_load };
            self.memories.transient.put(BLOCK_DATA, data);
        }
    }

    /// The game counts a kill with any weapon for the Blink Dagger, and holds a moment against a length of time.
    pub(crate) fn remember_the_blow(
        &mut self,
        own: usize,
        kills_with: Option<Kill>,
        since_level_load: f32,
        steam: &mut SteamStatsAndAchievements,
    ) {
        let bucket = &mut self.memories.transient;
        match kills_with {
            Some(Kill::WithBareHands) => {
                let nobody = BlockData { blocker: None, block_time_stamp: 0.0 };
                let block = bucket.copy(BLOCK_DATA).ok().flatten().unwrap_or(nobody);
                let since_the_block = since_level_load - block.block_time_stamp;
                let since_damage = since_level_load - moment(bucket, DAMAGE_TAKEN_TIME_STAMP);
                let gave_damage_at = moment(bucket, DAMAGE_GIVEN_TIME_STAMP);
                if since_the_block < since_damage && gave_damage_at < since_the_block && block.blocker == Some(own) {
                    steam.unlock_achievement(EAchievement::Riposte);
                }
            }
            Some(Kill::WithAWeapon) => {
                let kills = number(bucket, BLINK_DAGGER_KILLS) + 1;
                bucket.put(BLINK_DAGGER_KILLS, kills);
                if kills >= 3 {
                    steam.unlock_achievement(EAchievement::BlinkDagger);
                }
            }
            None => {}
        }
        bucket.put(DAMAGE_GIVEN_TIME_STAMP, since_level_load);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kill {
    WithBareHands,
    WithAWeapon,
}

impl SteamStatsAndAchievements {
    pub fn deaths_by_falling(&self) -> i32 {
        self.transient_memory.copy(DEATHS_BY_FALLING).ok().flatten().unwrap_or(0)
    }

    pub fn on_fall_out(&mut self, was_the_last_one: impl FnOnce(i32) -> bool) {
        let deaths = self.deaths_by_falling() + 1;
        self.transient_memory.put(DEATHS_BY_FALLING, deaths);
        if was_the_last_one(deaths) {
            self.unlock_achievement(EAchievement::Walkover);
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::math::vec3;

    use crate::body_part::{BodyPart, Wound};
    use crate::puppet::{SWORD, two_players};
    use crate::{BlockHandler, Brawl, EAchievement, EResult, Fighting};

    fn unlocked(brawl: &Brawl) -> Vec<EAchievement> {
        let known = brawl.steam_stats.achievements.iter();
        known.filter(|(_, data)| data.is_achieved).map(|(own, _)| *own).collect()
    }

    fn kill(brawl: &mut Brawl, stage: &mut sf_stage::Stage) {
        let up = vec3(0.0, 1.0, 0.0);
        let body = brawl.fighters[1].bodies[0];
        brawl.fighters[1].revive();
        brawl.fighters[1].health_handler.health = 1.0;
        brawl.fighters[1].health_handler.since_spawn = 1.0;
        let wound = Wound { damage: 50.0, position: up, direction: up, damager: Some(0) };
        BodyPart::take_physical_damage_with_particle(brawl, stage, body, wound);
        assert!(brawl.fighters[1].info.is_dead);
    }

    #[test]
    fn a_deadly_blow_after_a_block_is_a_riposte_and_three_with_any_weapon_count_for_the_dagger() {
        let (mut stage, mut brawl) = two_players(false);
        brawl.steam_stats.steam.is_initialized = true;
        brawl.steam_stats.on_user_stats_received(EResult::Ok);
        brawl.time_since_level_load = 10.0;
        BlockHandler::do_block(&mut brawl, &mut stage.random, 0);
        brawl.time_since_level_load = 11.0;
        kill(&mut brawl, &mut stage);
        assert_eq!(unlocked(&brawl), [EAchievement::Riposte]);
        Fighting::pick_up_weapon(&mut brawl.fighters[0], &brawl.anatomy, &mut stage, SWORD, 0.02);
        (0..3).for_each(|_| kill(&mut brawl, &mut stage));
        assert_eq!(unlocked(&brawl), [EAchievement::Riposte, EAchievement::BlinkDagger]);
    }
}
