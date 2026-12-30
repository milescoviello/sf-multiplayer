use sf_characters::{CharacterStats, MAP};
use sf_maps::{StatPiece, StatWords, UnityRandom};
use sf_stage::Level;

use crate::game::Game;
use crate::map_wrapper::MapWrapper;

const STAT_LEVEL: &str = "StatLevel";
const TIME_BETWEEN_MESSAGES: f64 = 8.0;

type Count = fn(&CharacterStats) -> u32;

struct Check {
    name: &'static str,
    counts: Count,
    looks_for_the_least: bool,
}

const fn most(name: &'static str, counts: Count) -> Check {
    Check { name, counts, looks_for_the_least: false }
}

const CHECKS: [Check; 11] = [
    most("CheckForBestKiller", |stats| stats.kills),
    Check { name: "CheckForWorstKiller", counts: |stats| stats.kills, looks_for_the_least: true },
    most("CheckForFallOut", |stats| stats.falls),
    most("CheckForBulletHits", |stats| stats.bullets_hit),
    most("CheckForPickups", |stats| stats.weapons_picked_up),
    most("CheckForBulletFired", |stats| stats.bullets_shot),
    most("CheckForPunches", |stats| stats.punches_landed),
    most("CheckForBlocks", |stats| stats.blocks),
    most("CheckForBulletMissed", |stats| stats.bullets_missed),
    most("CheckForCrownSteals", |stats| stats.crown_steals),
    most("CheckForThrows", |stats| stats.weapons_thrown),
];
const CHECKS_THAT_PLAY: usize = 10;

#[derive(Clone, Debug)]
enum PlayText {
    Types { text: Vec<char>, displayed: usize, t: f32 },
    Stays { text: Vec<char>, until: f64, t: f32 },
    Erases { text: Vec<char>, displayed: usize, t: f32 },
}

#[derive(Clone, Debug)]
pub struct StatLevel {
    pub text: String,
    next: usize,
    plays_next_at: f64,
    texts: Vec<PlayText>,
}

impl Check {
    fn who_and_how_many(&self, players: &[(usize, CharacterStats)]) -> (usize, u32) {
        const FEWER_THAN: u32 = 99;
        let mut found = (0, if self.looks_for_the_least { FEWER_THAN } else { 0 });
        for (player_id, stats) in players {
            let count = (self.counts)(stats);
            if if self.looks_for_the_least { count < found.1 } else { count > found.1 } {
                found = (*player_id, count);
            }
        }
        found
    }
}

fn say(words: &StatWords, wording: &[StatPiece], (player_id, count): (usize, u32)) -> String {
    let color = words.colors.get(player_id).or(words.colors.last());
    let piece = |piece: &StatPiece| match piece {
        StatPiece::Text(text) => text.clone(),
        StatPiece::Player => color.cloned().unwrap_or_default(),
        StatPiece::Number => count.to_string(),
    };
    wording.iter().map(piece).collect()
}

impl PlayText {
    fn pass(self, displays: &mut String, seconds: f32, now: f64) -> Option<Self> {
        const TYPES_EVERY: f32 = 0.05;
        const ERASES_EVERY: f32 = 0.025;
        const STAYS_FOR: f64 = 2.0;
        match self {
            Self::Types { text, displayed, .. } if displayed == text.len() => {
                Some(Self::Stays { text, until: now + STAYS_FOR, t: 0.0 })
            }
            Self::Types { text, displayed, t } => {
                let t = t + seconds;
                if t <= TYPES_EVERY {
                    return Some(Self::Types { text, displayed, t });
                }
                *displays = text[..=displayed].iter().collect();
                Some(Self::Types { displayed: displayed + 1, text, t: 0.0 })
            }
            Self::Stays { until, .. } if now < until => Some(self),
            Self::Stays { text, t, .. } => Self::Erases { displayed: text.len(), text, t }.pass(displays, seconds, now),
            Self::Erases { displayed: 0, .. } => None,
            Self::Erases { text, displayed, t } => {
                let t = t + seconds;
                if t <= ERASES_EVERY {
                    return Some(Self::Erases { text, displayed, t });
                }
                *displays = text[..displayed - 1].iter().collect();
                Some(Self::Erases { displayed: displayed - 1, text, t: 0.0 })
            }
        }
    }
}

impl StatLevel {
    pub fn start_stat_level(now: f64) -> Self {
        const FIRST_AFTER: f64 = 1.0;
        Self { text: String::new(), next: 0, plays_next_at: now + FIRST_AFTER, texts: vec![] }
    }

    pub fn play_stats(
        &mut self,
        (seconds, now): (f32, f64),
        words: &StatWords,
        players: &[(usize, CharacterStats)],
        random: &mut UnityRandom,
    ) {
        let texts = std::mem::take(&mut self.texts);
        self.texts.extend(texts.into_iter().filter_map(|text| text.pass(&mut self.text, seconds, now)));
        if self.next < CHECKS_THAT_PLAY && now >= self.plays_next_at {
            let text = Self::check_for(self.next, words, players, random).chars().collect();
            (self.next, self.plays_next_at) = (self.next + 1, now + TIME_BETWEEN_MESSAGES);
            let begins = PlayText::Types { text, displayed: 0, t: 0.0 };
            self.texts.extend(begins.pass(&mut self.text, seconds, now));
        }
    }

    pub fn check_for(
        check: usize,
        words: &StatWords,
        players: &[(usize, CharacterStats)],
        random: &mut UnityRandom,
    ) -> String {
        let check = &CHECKS[check];
        let wordings = words.wordings.get(check.name).map(Vec::as_slice).unwrap_or_default();
        let choice = random.range(0, wordings.len() as i32) as usize;
        let found = check.who_and_how_many(players);
        wordings.get(choice).map_or_else(String::new, |wording| say(words, wording, found))
    }
}

impl Game {
    pub(crate) fn note_the_stat_level(&mut self, next: &MapWrapper, set_aside: Option<u64>) {
        let named = |map: &Level| map.tree.nodes.iter().position(|node| node.name == STAT_LEVEL);
        let statistics = self.start_scene().map(|start| start.statistics.scene);
        self.stat_level_at = if statistics.is_some() && next.scene() == statistics {
            self.brawl.levels.get(&MAP).and_then(named).map(|node| (MAP, node))
        } else {
            self.stat_level_at.and_then(|(_, node)| Some((set_aside?, node)))
        };
    }

    fn is_on_the_stat_level(&self) -> bool {
        let Some((level, node)) = self.stat_level_at else { return false };
        self.brawl.levels.get(&level).is_some_and(|level| level.is_active(node))
    }

    pub(crate) fn update_the_stat_level(&mut self, seconds: f32) {
        if !self.is_on_the_stat_level() {
            self.stat_level = None;
            return;
        }
        let now = self.clock.time;
        let mut own = self.stat_level.take().unwrap_or_else(|| StatLevel::start_stat_level(now));
        let files = self.files.clone();
        if let Some(start) = &files.pack.start {
            let players = self.players_newest_first();
            own.play_stats((seconds, now), &start.words_for_statistics, &players, &mut self.stage.random);
        }
        self.stat_level = Some(own);
    }

    /// The engine lists objects by their numbers, and what comes later gets a lower one.
    fn players_newest_first(&self) -> Vec<(usize, CharacterStats)> {
        let players = self.controller_handler.players.iter().rev();
        players.map(|player| (player.player_id, self.brawl.fighters[player.fighter].stats)).collect()
    }
}
