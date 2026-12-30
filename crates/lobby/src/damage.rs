use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;

use sf_protocol::wire::Reader;
use sf_protocol::{Packet, channel};

use crate::clients::Reported;
use crate::comp::color;
use crate::lobby::Lobby;
use crate::rounds::NOBODY;

const KILLING_BLOW: f32 = 666.666;
const MOST_DAMAGE: f32 = 1000.0;
const FARTHEST_HIT: f32 = 150.0;
const MELEE_REACH: f32 = 4.0;
const SUSPECT_ROUNDS: usize = 3;
const FRESH_POSITION: f64 = 1.0;

#[derive(Default)]
pub struct KillChecks {
    round: u32,
    hit_this_round: HashSet<u8>,
    suspect_rounds: HashMap<u8, HashSet<u32>>,
}

impl KillChecks {
    pub fn next_round(&mut self) {
        self.round += 1;
        self.hit_this_round.clear();
    }
}

impl Lobby {
    /// The attacker's game decides a hit and reports it on the victim's channel; damage without an attacker comes from
    /// the victim itself. The echo is what applies it, so everyone gets it, the sender included.
    pub(crate) fn took_damage(&mut self, from: SocketAddr, packet: &Packet) {
        let mut reader = Reader::new(packet.body);
        let (Some(attacker), Some(damage)) = (reader.u8(), reader.f32()) else { return };
        let Some(victim) = channel::slot_of(packet.channel).filter(|slot| *slot < 4) else { return };
        let Some(sender) = self.clients.at(from) else { return };
        let is_the_attackers = sender.has_seat(attacker);
        let involved = is_the_attackers || sender.has_seat(victim);
        if !involved || !(0.0..=MOST_DAMAGE).contains(&damage) || !(attacker < 4 || attacker == NOBODY) {
            return;
        }
        let distance = self.distance_between(attacker, victim);
        if let Some(distance) = distance.filter(|distance| *distance > FARTHEST_HIT) {
            self.log.push(format!("{} hit {} from {distance:.0} away", color(attacker), color(victim)));
            if self.settings.enforce_checks {
                return;
            }
        }
        let killed = (damage - KILLING_BLOW).abs() < 0.01;
        if killed && is_the_attackers {
            self.check_kill(attacker, victim, distance);
        } else if !killed {
            self.kills.hit_this_round.insert(victim);
        }
        self.broadcast(packet.from_user(0));
        if killed {
            self.reported_death(from, packet.channel);
        }
    }

    fn distance_between(&self, attacker: u8, victim: u8) -> Option<f32> {
        let place = |slot| -> Option<Reported> {
            let reported = self.clients.players().find(|player| player.slot == slot)?.reported?;
            (self.now - reported.at < FRESH_POSITION).then_some(reported)
        };
        let (attacker, victim) = (place(attacker)?, place(victim)?);
        Some((attacker.y - victim.y).hypot(attacker.z - victim.z))
    }

    /// The game sends at most one damage message per 0.2 s, so a kill with one hit before it is normal. One with none
    /// is not, but a push into a hazard looks the same: kicking for it is off unless the lobby asks.
    fn check_kill(&mut self, attacker: u8, victim: u8, distance: Option<f32>) {
        let earned = self.kills.hit_this_round.contains(&victim);
        if earned || attacker == victim || attacker == NOBODY || distance.is_some_and(|far| far > MELEE_REACH) {
            return;
        }
        let rounds = self.kills.suspect_rounds.entry(attacker).or_default();
        rounds.insert(self.kills.round);
        let count = rounds.len();
        self.log.push(format!("{} killed {} without a hit before it, round {count}", color(attacker), color(victim)));
        if count < SUSPECT_ROUNDS || !self.settings.kick_impossible_kills {
            return;
        }
        self.kills.suspect_rounds.remove(&attacker);
        self.announce(&format!("Player {} kicked: instant melee kills (impossible without cheats)", attacker + 1));
        if let Some(address) = self.clients.in_slot(attacker).map(|client| client.address) {
            self.kick(address);
        }
    }
}
