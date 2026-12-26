use std::collections::BTreeMap;

use sf_protocol::wire::Writer;
use sf_protocol::{MsgType, Packet};

use crate::lobby::Lobby;
use crate::rounds::NOBODY;
use crate::settings::CompSpawns;

const COLORS: [&str; 4] = ["Yellow", "Blue", "Red", "Green"];

pub fn color(slot: u8) -> &'static str {
    COLORS.get(slot as usize).copied().unwrap_or("?")
}

#[derive(Default)]
pub struct Score {
    finished_sets: u32,
    set: BTreeMap<u8, u32>,
    sets_won: BTreeMap<u8, u32>,
    rounds_won: BTreeMap<u8, u32>,
    points: Vec<u8>,
    turn: Option<usize>,
    pub match_over: bool,
}

impl Score {
    fn restart(&mut self) {
        *self = Self { turn: self.turn, match_over: true, ..Self::default() };
    }

    fn result(&self) -> String {
        let sets = |slot: u8| self.sets_won.get(&slot).copied().unwrap_or(0);
        let mut ranking: Vec<_> = self.rounds_won.iter().map(|(slot, rounds)| (sets(*slot), *rounds, *slot)).collect();
        ranking.sort_unstable_by(|a, b| b.cmp(a));
        let verdict = match ranking[..] {
            [first, second, ..] if (first.0, first.1) == (second.0, second.1) => "The match is tied".to_owned(),
            [first, ..] => format!("{} wins the match", color(first.2)),
            [] => "The match is over".to_owned(),
        };
        let summary: Vec<_> = self
            .rounds_won
            .iter()
            .map(|(slot, rounds)| format!("{}: {} set(s), {rounds} round(s)", color(*slot), sets(*slot)))
            .collect();
        format!("{verdict}! {}. New match starting.", summary.join(", "))
    }
}

impl Lobby {
    /// The stock game always gives a player the same side, which favours one of them on lopsided maps. A coin flip per
    /// round gave runs of five on one side, so COMP alternates.
    pub(crate) fn send_spawns(&mut self) {
        let Some(comp) = &self.settings.comp else { return };
        let slots = self.clients.player_slots();
        if slots.is_empty() {
            return;
        }
        let mut places: Vec<usize> = (0..slots.len()).collect();
        if comp.spawns == CompSpawns::Random {
            self.random.shuffle(&mut places);
        } else {
            let turn = self.score.turn.unwrap_or_else(|| self.random.usize(..slots.len()));
            places.rotate_left(turn % slots.len());
            self.score.turn = Some(turn + 1);
        }
        let mut body = Writer::default();
        body.u8(slots.len() as u8);
        for (slot, place) in slots.iter().zip(places) {
            body.u8(*slot).u8(place as u8);
        }
        self.round.placed = slots;
        self.broadcast_to_plugins(Packet::new(MsgType::ROUND_SPAWNS, &body.finish()));
    }

    pub(crate) fn score_line(&self) -> Option<String> {
        let comp = self.settings.comp.as_ref()?;
        let mut slots = self.clients.player_slots();
        slots.extend(self.score.set.keys().copied());
        slots.sort_unstable();
        slots.dedup();
        let points = |slot: &u8| self.score.set.get(slot).copied().unwrap_or(0);
        let scores: Vec<_> = slots.iter().map(|slot| format!("{} {}", color(*slot), points(slot))).collect();
        let set = self.score.finished_sets + 1;
        Some(format!("Set {set}/{} (first to {}): {}", comp.sets, comp.first_to, scores.join(" - ")))
    }

    pub(crate) fn record_point(&mut self, winner: u8) {
        let Some((first_to, sets)) = self.settings.comp.as_ref().map(|comp| (comp.first_to, comp.sets)) else { return };
        if winner == NOBODY {
            return;
        }
        *self.score.rounds_won.entry(winner).or_default() += 1;
        self.score.points.push(winner);
        let points = self.score.set.entry(winner).or_default();
        *points += 1;
        let set_won = *points >= first_to;
        let line = self.score_line().unwrap_or_default();
        if !set_won {
            return self.announce(&line);
        }
        *self.score.sets_won.entry(winner).or_default() += 1;
        self.announce(&format!("{} wins set {}! {line}", color(winner), self.score.finished_sets + 1));
        self.score.finished_sets += 1;
        if self.score.finished_sets < sets {
            self.score.set.clear();
            self.score.points.clear();
            let set = self.score.finished_sets + 1;
            self.announce(&format!("Set {set} of {sets} starts now: first to {first_to}."));
        } else {
            self.announce(&self.score.result());
            self.score.restart();
        }
    }

    pub(crate) fn discount(&mut self, by: u8) -> Result<(), &'static str> {
        if self.settings.comp.is_none() {
            return Err("Discounts only apply in the COMP lobby.");
        }
        let winner = self.score.points.pop().ok_or("Nothing to discount in this set.")?;
        for tally in [&mut self.score.set, &mut self.score.rounds_won] {
            if let Some(points) = tally.get_mut(&winner) {
                *points = points.saturating_sub(1);
            }
        }
        let line = self.score_line().unwrap_or_default();
        self.announce(&format!("Last round discounted ({} -1, by {}). {line}", color(winner), color(by)));
        Ok(())
    }
}
