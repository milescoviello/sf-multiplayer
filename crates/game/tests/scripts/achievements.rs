use sf_characters::{
    AchievementData, Controller, EAchievement, ELevelGroup, EMemoryBucketType, EResult, InvalidCast, MemoryBucket,
    Remembered, SteamStatsAndAchievements, UserStatsRequest,
};

use crate::answers::Answers;
use crate::dice::Dice;
use crate::level_selection::start;
use crate::{compare, yes};

const COMPLETED: &str = "STAT_LevelsCompleted";
const WON: &str = "STAT_LevelsWon";

fn change_a_bucket(
    own: &mut MemoryBucket<usize>,
    (what, key, whole, turn): (u32, &'static str, i32, usize),
    dice: &mut Dice,
    told: &mut Answers,
) -> Result<(), InvalidCast> {
    let part = ((f64::from(whole) + 0.5) / 7.0) as f32;
    let changed = |calls: Vec<usize>, value: String, told: &mut Answers| {
        for turn in calls {
            told.say(format_args!("changed {turn} {key} {value}"));
        }
    };
    match what {
        0 | 1 => changed(own.put(key, whole), whole.to_string(), told),
        2 | 3 => changed(own.put(key, part), format!("{:08x}", part.to_bits()), told),
        4 => tell(own.copy(key)?, whole, told),
        5 => tell(own.copy(key)?, part, told),
        6 => take(own, key, whole, told)?,
        7 => take(own, key, part, told)?,
        8 => own.on_value_changed::<i32>(key, turn),
        9 => own.on_value_changed::<f32>(key, turn),
        10 => own.on_value_removed::<i32>(key, turn),
        11 => own.on_value_removed::<f32>(key, turn),
        12 => {
            if dice.one_in(3) {
                own.clear_memory();
            }
        }
        13 => {
            if dice.one_in(3) {
                own.clear_event_bindings();
            }
        }
        _ => {
            if dice.one_in(3) {
                *own = MemoryBucket::default();
            }
        }
    }
    Ok(())
}

trait InBits: Remembered {
    fn in_bits(self) -> String;
}

impl InBits for i32 {
    fn in_bits(self) -> String {
        self.to_string()
    }
}

impl InBits for f32 {
    fn in_bits(self) -> String {
        format!("{:08x}", self.to_bits())
    }
}

fn tell<T: InBits>(found: Option<T>, otherwise: T, told: &mut Answers) {
    told.say(format_args!("{} {}", yes(found.is_some()), found.unwrap_or(otherwise).in_bits()));
}

fn take<T: InBits>(
    own: &mut MemoryBucket<usize>,
    key: &str,
    otherwise: T,
    told: &mut Answers,
) -> Result<(), InvalidCast> {
    let (found, calls) = own.take::<T>(key)?;
    for turn in calls {
        told.say(format_args!("removed {turn} {key}"));
    }
    tell(found, otherwise, told);
    Ok(())
}

#[test]
fn a_bucket_keeps_values_and_calls_who_waits_for_them() {
    compare("MemoryBucket", |dice, told| {
        let mut own = MemoryBucket::default();
        for turn in 0..25 {
            let key = dice.of(&["a", "b", "c"]);
            let whole = dice.roll(9) as i32 - 4;
            let what = dice.roll(15);
            told.say(format_args!("{what} {key} {whole}"));
            if change_a_bucket(&mut own, (what, key, whole, turn), dice, told).is_err() {
                told.say("it fails");
            }
        }
        own.log().iter().for_each(|line| told.say(format_args!("logs {line}")));
    });
}

fn fresh(dice: &mut Dice) -> SteamStatsAndAchievements {
    start(dice);
    let mut own = SteamStatsAndAchievements::default();
    let nearly_all = dice.chance();
    own.steam.is_initialized = !dice.one_in(8);
    own.steam.takes_requests = !dice.one_in(4);
    let stats = &mut own.steam.stats;
    stats.insert("STAT_Kills".into(), 90 + dice.roll(15) as i32);
    stats.insert("STAT_SniperKills".into(), 70 + dice.roll(12) as i32);
    for kind in [COMPLETED, WON] {
        for group in ELevelGroup::ALL {
            if !dice.one_in(6) {
                let levels = if nearly_all { !1_i32.wrapping_shl(dice.roll(32)) } else { dice.roll(1000) as i32 };
                stats.insert(group.of(kind), levels);
            }
        }
    }
    for achievement in EAchievement::ALL {
        if !dice.one_in(20) {
            let is_achieved = if nearly_all { !dice.one_in(12) } else { dice.one_in(3) };
            let [name, description] = ["name", "desc"].map(|key| format!("{key} of {}", achievement.name()));
            let data = AchievementData { name, description, is_achieved };
            own.steam.achievements.insert(achievement.name().into(), data);
        }
    }
    own
}

fn tell_what_steam_was_asked(own: &mut SteamStatsAndAchievements, told: &mut Answers) {
    let takes = yes(own.steam.takes_requests);
    for asked in own.steam.requests.drain(..) {
        match asked {
            UserStatsRequest::RequestCurrentStats => told.say(format_args!("requests {takes}")),
            UserStatsRequest::StoreStats => told.say(format_args!("stores {takes}")),
            UserStatsRequest::SetStat(name, value) => told.say(format_args!("sets {name} {value}")),
            UserStatsRequest::SetAchievement(name) => told.say(format_args!("achieves {name}")),
        }
    }
}

fn result(dice: &mut Dice) -> EResult {
    dice.of(&[EResult::Ok, EResult::Ok, EResult::InvalidParam, EResult::Fail])
}

fn change_the_stats(own: &mut SteamStatsAndAchievements, dice: &mut Dice, told: &mut Answers) {
    let what = dice.roll(11);
    told.say(what);
    match what {
        0 | 1 => own.update(),
        2..=5 => {
            let is_ours = !dice.one_in(6);
            if what == 5 {
                dice.roll(2);
                return;
            }
            let result = result(dice);
            match what {
                _ if !is_ours => {}
                4 => own.on_user_stats_stored(result),
                _ => own.on_user_stats_received(result),
            }
        }
        6 => own.unlock_achievement(EAchievement::ALL[dice.roll(28) as usize]),
        7 => own.put_stat("STAT_Kills", own.stat("STAT_Kills") + dice.roll(4) as i32),
        8 => own.put_stat("STAT_SniperKills", own.stat("STAT_SniperKills") + dice.roll(4) as i32),
        9 => {
            own.on_fall_out(|_| false);
            own.clean_up_and_store_stats();
            told.say(yes(own.deaths_by_falling() > 0));
        }
        _ => end_a_match(own, dice, told),
    }
}

fn end_a_match(own: &mut SteamStatsAndAchievements, dice: &mut Dice, told: &mut Answers) {
    let level = dice.roll(170) as i32;
    let is_of_the_game = !dice.one_in(6);
    let alive = if dice.one_in(8) {
        vec![]
    } else {
        dice.some(0, 2, |dice, _| if dice.one_in(6) { None } else { Some(dice.chance()) })
    };
    told.say(format_args!("level {level}"));
    if is_of_the_game {
        own.on_match_ended(level, alive.first().copied().flatten().unwrap_or(false));
    }
    tell_what_steam_was_asked(own, told);
    for group in ELevelGroup::ALL {
        told.say(format_args!("{} {}", own.stat(&group.of(COMPLETED)), own.stat(&group.of(WON))));
    }
}

#[test]
fn steam_hears_of_the_same_achievements() {
    compare("SteamStatsAndAchievements", |dice, told| {
        let mut own = fresh(dice);
        own.on_enable();
        for _ in 0..25 {
            change_the_stats(&mut own, dice, told);
            tell_what_steam_was_asked(&mut own, told);
            let [asked, valid, stores] = own.state().map(yes);
            let achieved = own.achievements.values().filter(|known| known.is_achieved).count();
            told.say(format_args!("{asked} {valid} {stores} {achieved}"));
        }
        for (own, AchievementData { name, description, is_achieved }) in &own.achievements {
            told.say(format_args!("{} {name} {description} {}", own.name(), yes(*is_achieved)));
        }
        told.say("yes");
    });
}

fn counters(own: &mut Controller) -> String {
    let count = |own: &mut Controller, bucket, key| {
        own.get_memory_bucket(bucket).copy::<i32>(key).expect("a number").unwrap_or(0).to_string()
    };
    let part = |own: &mut Controller, key| {
        own.get_memory_bucket(EMemoryBucketType::Transient).copy::<f32>(key).expect("a part").unwrap_or(0.0).in_bits()
    };
    let counts = [
        count(own, EMemoryBucketType::Transient, "MultiKill"),
        count(own, EMemoryBucketType::Transient, "RoundKills"),
        count(own, EMemoryBucketType::Persistent, "KillingSpree"),
        part(own, "DamageTaken"),
        part(own, "DamageTakenTimeStamp"),
        part(own, "LastKillTimeStamp"),
    ];
    counts.join(" ")
}

#[test]
fn kills_falls_and_damage_count_for_the_same_achievements() {
    compare("Controller.Achievements", |dice, told| {
        let mut stats = fresh(dice);
        stats.steam.is_initialized = true;
        stats.on_enable();
        stats.on_user_stats_received(EResult::Ok);
        tell_what_steam_was_asked(&mut stats, told);
        let mut all = dice.some(2, 4, |dice, at| {
            let mut own = Controller::default();
            own.has_control = at == 0 || dice.one_in(3);
            own.is_ai = dice.one_in(8);
            own
        });
        let mut now = 0.0_f32;
        for _ in 0..40 {
            now += dice.roll(12) as f32 / 4.0;
            let index = if dice.chance() { 0 } else { dice.roll(all.len() as u32) as usize };
            let other = dice.roll(all.len() as u32) as usize;
            let what = dice.roll(11);
            told.say(format_args!("{what} {index} {other}"));
            let (players, enemy_is_ai) = (all.len() as i32, all[other].is_ai);
            match what {
                0 => all[index].on_death(),
                1 => {
                    if dice.one_in(3) {
                        all[index].on_unload_map();
                    }
                }
                2 => all[index].on_take_damage(dice.roll(40) as f32 / 8.0, now),
                3 => {
                    let in_fight = dice.chance();
                    let winner_is_here = !dice.one_in(4) && all[other].has_control;
                    stats.on_fall_out(|deaths| !in_fight && winner_is_here && deaths >= players - 1);
                }
                4 => {
                    if dice.one_in(4) {
                        stats.clean_up_and_store_stats();
                    }
                }
                _ => all[index].on_killed_enemy(enemy_is_ai, now, &mut stats),
            }
            tell_what_steam_was_asked(&mut stats, told);
            told.say(format_args!("{} {}", counters(&mut all[index]), stats.stat("STAT_Kills")));
        }
    });
}

#[test]
fn nobody_is_kicked_for_doing_nothing() {
    compare("Controller.CheckForKick", |dice, told| {
        start(dice);
        let mut own = Controller::default();
        let is_network_match = dice.chance();
        let is_a_guest = !dice.chance() && is_network_match;
        for _ in 0..20 {
            let (what, seconds) = (dice.roll(4), dice.roll(30) as f32);
            told.say(format_args!("{what} {seconds}"));
            let is_kicked = match what {
                0 => own.late_update(is_a_guest, seconds),
                1 if dice.chance() => {
                    own.reset_kick_timer();
                    false
                }
                _ => own.increment_kick_timer(seconds),
            };
            if is_kicked {
                told.say("disconnects no");
                told.say("fails Kicked ");
            }
            told.say(format_args!("{} {:08x}", yes(Controller::check_for_input()), own.kick_counter().to_bits()));
        }
    });
}
