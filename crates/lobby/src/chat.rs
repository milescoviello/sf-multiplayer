use std::net::SocketAddr;

use sf_protocol::{Packet, channel};

use crate::clients::Client;
use crate::lobby::{Lobby, Moment, OPERATOR};
use crate::maps::plain;

const LONGEST_CHAT: usize = 256;
const LOCKED_IN_COMP: [&str; 8] =
    ["/kick", "/next", "/map", "/restart", "/weapons", "/anticheat", "/tickrate", "/tick"];

impl Lobby {
    pub(crate) fn talked(&mut self, from: SocketAddr, packet: &Packet) {
        let text = String::from_utf8_lossy(packet.body);
        let text: String =
            text.chars().take(LONGEST_CHAT).map(|letter| if letter.is_control() { ' ' } else { letter }).collect();
        if text.starts_with('/') {
            self.typed(from, &text);
        }
        let is_own_channel = |client: &Client| {
            client.playing().iter().any(|player| channel::player_event(player.slot) == packet.channel)
        };
        if self.clients.at(from).is_some_and(is_own_channel) {
            self.broadcast_except(from, packet.from_user(0));
        }
    }

    fn typed(&mut self, from: SocketAddr, text: &str) {
        let (command, argument) = text.split_once(' ').unwrap_or((text, ""));
        self.command(from, &command.to_lowercase(), argument.trim());
    }

    pub fn operate(&mut self, moment: Moment, text: &str) -> Vec<String> {
        self.at(moment);
        self.typed(OPERATOR, text);
        std::mem::take(&mut self.operator_replies)
    }

    fn command(&mut self, from: SocketAddr, command: &str, argument: &str) {
        if self.playback.is_on() {
            return self.playback_command(from, command, argument);
        }
        if self.settings.comp.is_some() && LOCKED_IN_COMP.contains(&command) && from != OPERATOR {
            return self.tell(from, &format!("{command} is off in COMP (fair play). /score and /discount work."));
        }
        let reply = match command {
            "/code" | "/room" => format!("Lobby code: {}", self.settings.code),
            "/ping" | "/score" => match self.score_line() {
                Some(score) => format!("{score} | {}", self.ping_line()),
                None => self.ping_line(),
            },
            "/discount" => {
                let by = self.clients.at(from).and_then(Client::first_slot).unwrap_or_default();
                match self.discount(by) {
                    Ok(()) => return,
                    Err(why) => why.to_owned(),
                }
            }
            "/start" => return self.start_command(from),
            "/version" => format!("sf-multiplayer {} (v26 protocol)", env!("CARGO_PKG_VERSION")),
            "/restart" | "/next" if self.round.advance_at.is_some() => "Round advance already pending.".to_owned(),
            "/restart" | "/next" if !self.round.match_on => "No match is running. /start begins one.".to_owned(),
            "/restart" | "/next" => {
                self.round.advance_at = Some(self.now + 1.0);
                "Advancing to next map...".to_owned()
            }
            "/map" => return self.map_command(from, argument),
            "/listmaps" | "/maps" => self.map_list(),
            "/players" => {
                let alive = self.clients.players().filter(|player| player.dead.is_none()).count();
                format!("Players: {} connected, {alive} alive", self.clients.joined().count())
            }
            "/lobbies" if self.other_lobbies.is_empty() => "No other lobbies running.".to_owned(),
            "/lobbies" => format!("Other lobbies: {}", self.other_lobbies.join(", ")),
            "/admin" => self.admin_command(from, argument),
            "/kick" => self.kick_command(from, argument),
            "/anticheat" => self.checks_command(from, argument),
            "/weapons" => self.weapons_command(argument),
            "/tickrate" | "/tick" => format!(
                "Server physics: {:.0}Hz (stock). Snapshot broadcast: {:.0}Hz.",
                1.0 / self.files.pack.physics.step_seconds,
                self.settings.snapshots_per_second
            ),
            "/help" => {
                let banner = if self.settings.comp.is_some() {
                    "COMP commands: /score /ping /discount /code /version (match commands are off in COMP)"
                } else {
                    "Commands: /start /next /map <name> /listmaps /restart /score /ping /players /lobbies /discount \
                     /code /weapons /tickrate /version"
                };
                self.banner(from, banner);
                "Commands: top of your screen.".to_owned()
            }
            _ => "Unknown command. Type /help".to_owned(),
        };
        self.tell(from, &reply);
    }

    fn start_command(&mut self, from: SocketAddr) {
        if self.round.match_on {
            return self.tell(from, "Match already in progress.");
        }
        if self.settings.comp.is_some() && !self.full() {
            let text = "COMP is 1 v 1: the match starts when your opponent is in. To play alone, use CASUAL or MAIN.";
            return self.tell(from, text);
        }
        self.tell(from, "Starting match...");
        self.start_match();
    }

    fn map_command(&mut self, from: SocketAddr, wanted: &str) {
        if wanted.is_empty() {
            let current = self.rotation.name(self.round.scene).unwrap_or("the lobby");
            return self.tell(from, &format!("Current map: {current}. Usage: /map <name or number>. Random: /next."));
        }
        let Some(scene) = self.rotation.find(wanted) else {
            return self.tell(from, &format!("There is no map {wanted} in this lobby. /listmaps shows them."));
        };
        if !self.round.match_on {
            return self.tell(from, "No match is running. /start begins one.");
        }
        let name = self.rotation.name(scene).unwrap_or_default().to_owned();
        self.tell(from, &format!("Map set to {name}. Switching now..."));
        self.switch_map(scene);
    }

    fn map_list(&self) -> String {
        let mut worlds: Vec<(String, usize)> = Vec::new();
        for name in self.rotation.names() {
            let world = name.trim_end_matches(|letter: char| letter.is_ascii_digit());
            match worlds.iter_mut().find(|(known, _)| known == world) {
                Some((_, maps)) => *maps += 1,
                None => worlds.push((world.to_owned(), 1)),
            }
        }
        let worlds: Vec<_> = worlds.iter().map(|(world, maps)| format!("{world} ({maps})")).collect();
        format!("Maps: {}. Example: /map {}", worlds.join(", "), self.rotation.names().next().unwrap_or_default())
    }

    fn is_admin(&self, address: SocketAddr) -> bool {
        let trusted = |client: &Client| client.admin || self.settings.admin_steam_ids.contains(&client.steam_id);
        address == OPERATOR || self.clients.at(address).is_some_and(trusted)
    }

    fn admin_command(&mut self, from: SocketAddr, password: &str) -> String {
        match &self.settings.admin_password {
            None => "Admin login is not configured on this server.".to_owned(),
            Some(right) if right == password => {
                if let Some(client) = self.clients.at_mut(from) {
                    client.admin = true;
                }
                "Admin granted for this session.".to_owned()
            }
            Some(_) => "Wrong password.".to_owned(),
        }
    }

    fn kick_command(&mut self, from: SocketAddr, argument: &str) -> String {
        if !self.is_admin(from) {
            return "/kick is admin-only. Authenticate with /admin <password>.".to_owned();
        }
        let named = |slot: &u8| plain(crate::comp::color(*slot)) == plain(argument);
        let slot = argument.parse().ok().filter(|slot| *slot < 4).or_else(|| (0..4).find(named));
        let Some(target) = slot.and_then(|slot| self.clients.in_slot(slot)).map(|client| client.address) else {
            return "Usage: /kick <slot 0-3 or color>. Nobody is in that slot.".to_owned();
        };
        if target == from {
            return "Can't kick yourself. Use Disconnect.".to_owned();
        }
        self.kick(target);
        format!("Kicked {argument}.")
    }

    fn checks_command(&mut self, from: SocketAddr, argument: &str) -> String {
        if !self.is_admin(from) {
            return "/anticheat is admin-only. Authenticate with /admin <password>.".to_owned();
        }
        match argument.to_lowercase().as_str() {
            "on" | "1" | "true" | "enforce" => self.settings.enforce_checks = true,
            "off" | "0" | "false" | "observe" => self.settings.enforce_checks = false,
            _ => {}
        }
        let state = if self.settings.enforce_checks { "on (impossible packets are dropped)" } else { "off" };
        format!("Anticheat: {state}. Change: /anticheat on|off")
    }

    fn weapons_command(&mut self, argument: &str) -> String {
        match argument.to_lowercase().as_str() {
            "" => match self.bag.allowed() {
                Some(names) => format!("Weapons: {names}"),
                None => "Weapons: all (random, weighted by rarity like stock). Set: /weapons pistol, ak 47".to_owned(),
            },
            "all" | "clear" | "default" => {
                self.bag.allow_all();
                "Weapons reset to default (all).".to_owned()
            }
            _ => match self.bag.allow_only(argument) {
                Ok(()) => format!("Weapons set to: {}", self.bag.allowed().unwrap_or_default()),
                Err(why) => why,
            },
        }
    }
}
