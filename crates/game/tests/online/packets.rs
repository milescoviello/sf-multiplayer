use sf_game::{ClientStats, ConnectedClientData, MultiplayerManager, P2PPackageHandler, Steam, Way};
use sf_protocol::SteamId;
use sf_protocol::p2p::{channel_for_msg_type, write_message};

use crate::{bytes, hex, number, packet, user, yes};

#[derive(Default)]
pub struct Packets {
    steam: Steam,
    handler: P2PPackageHandler,
    manager: MultiplayerManager,
    client: ConnectedClientData,
    stats: ClientStats,
    hides_pings: bool,
    told: Vec<String>,
}

impl Packets {
    pub fn new() -> Self {
        let persona_names = ["a", "b", "c"].map(|own| (user(own), own.into())).into();
        let (own, lobby_owner) = (user("a"), user("a"));
        Self {
            steam: Steam { own, lobby_owner, server_real_time: 7, persona_names, ..Steam::default() },
            ..Self::default()
        }
    }

    pub fn play(mut self, steps: &str) -> String {
        for step in steps.split("; ") {
            let words: Vec<&str> = step.split(' ').collect();
            assert!(self.prepare(&words) || self.speak_of_a_client(&words) || self.send(&words), "no step {step}");
            let sent = std::mem::take(&mut self.handler.outbox);
            self.told.extend(sent.into_iter().map(packet));
        }
        self.told.join("; ")
    }

    fn gives(&mut self, own: impl std::fmt::Display) {
        self.told.push(format!("gives {own}"));
    }

    fn prepare(&mut self, words: &[&str]) -> bool {
        match *words {
            ["own", own] => self.steam.own = user(own),
            ["owner", owner] => self.steam.lobby_owner = user(owner),
            ["realtime", time] => self.steam.server_real_time = number(time),
            ["at", time] => self.manager.packet_handler.unscaled_time = number(time),
            ["clients", ref clients @ ..] => {
                self.manager.connected_clients =
                    clients.iter().map(|own| Some(ConnectedClientData::new(user(own)))).collect();
            }
            ["make", "ConnectedClientData"] => self.client = ConnectedClientData::default(),
            ["make", "ConnectedClientData", "true"] => {
                self.client = ConnectedClientData::default();
                self.client.set_control(false);
            }
            ["make", "Landfall.Network.Sockets.ConnectedClientData", name] => {
                self.client = ConnectedClientData::over_a_socket(SteamId::UNASSIGNED, name.into());
            }
            ["make", "ClientStats" | "Landfall.Network.Sockets.ClientStats"] => self.stats = ClientStats::default(),
            ["make", "ClientStats" | "Landfall.Network.Sockets.ClientStats", kills, deaths, points] => {
                self.stats = ClientStats { kills: number(kills), deaths: number(deaths), points: number(points) };
            }
            ["set", "it.ClientID", own] => self.client.client_id = user(own),
            ["set", "it.PlayerObject", _] => self.client.player_object = Some(0),
            ["set", "OptionsHolder.ping", ping] => self.hides_pings = ping == "1",
            ["pings"] => {
                let pings = self.manager.connected_clients.iter().flatten().map(|own| own.ping_in_ms.to_string());
                let pings = pings.collect::<Vec<_>>().join(" ");
                self.told.push(format!("pings {pings}"));
            }
            _ => return false,
        }
        true
    }

    fn speak_of_a_client(&mut self, words: &[&str]) -> bool {
        match *words {
            ["it.SetControl", control] => self.client.set_control(control == "true"),
            ["it.UpdatePing", ping] => self.client.update_ping(number(ping)),
            ["it.set_Stats", _] => self.client.stats = ClientStats { kills: 1, deaths: 2, points: 3 },
            ["it.AddKill"] => self.stats.add_kill(),
            ["it.AddDeath"] => self.stats.add_death(),
            ["it.Clear"] => self.stats.clear(),
            [what] => {
                let ClientStats { kills, deaths, points } = self.client.stats;
                let answer = match what {
                    "it.get_ControlledLocally" => yes(self.client.controlled_locally(&self.steam)).into(),
                    "it.get_Spawned" => yes(self.client.spawned()).into(),
                    "it.get_PlayerName" => self.client.player_name(&self.steam).into(),
                    "it.get_Ping" => self.client.ping(&self.steam, self.hides_pings),
                    "it.get_Stats" => format!("{kills} {deaths} {points}"),
                    "it.get_Kills" => self.stats.kills.to_string(),
                    "it.get_Deaths" => self.stats.deaths.to_string(),
                    "it.get_Points" => self.stats.points.to_string(),
                    _ => return false,
                };
                self.gives(answer);
            }
            _ => return false,
        }
        true
    }

    fn send(&mut self, words: &[&str]) -> bool {
        let Self { steam, handler, manager, .. } = self;
        match *words {
            ["PingHandler.Init", ..] => {}
            ["PingHandler.AddPingMessage", own, data] => {
                let P2PPackageHandler { ping_handler, unscaled_time, .. } = &mut manager.packet_handler;
                ping_handler.add_ping_message(user(&own["USER".len()..]), &bytes(data), *unscaled_time);
            }
            ["PingHandler.PingMessageRecieved", own, data] => {
                manager.ping_message_recieved(user(&own["USER".len()..]), &bytes(data));
            }
            ["packets.WriteMessageBuffer", data, kind] => {
                let written = hex(&write_message(&bytes(data), crate::kind(kind), steam.server_real_time));
                self.gives(written);
            }
            ["packets.SendP2PPacketToUser", to, data, kind] => {
                handler.send_p2p_packet_to_user(steam, user(to), &bytes(data), crate::kind(kind), Way::default());
            }
            ["packets.SendP2PPacketToUser", to, data, kind, method, channel] => {
                let way = Way { method: crate::method(method), channel: number(channel) };
                handler.send_p2p_packet_to_user(steam, user(to), &bytes(data), crate::kind(kind), way);
            }
            ["packets.SendP2PPacketToServer", data, kind] => {
                handler.send_p2p_packet_to_server(steam, &bytes(data), crate::kind(kind), None);
            }
            ["packets.SendP2PPacketToServer", data, kind, method, channel] => {
                let way = Way { method: crate::method(method), channel: number(channel) };
                handler.send_p2p_packet_to_server(steam, &bytes(data), crate::kind(kind), Some(way));
            }
            ["packets.GetChannelForMsgType", kind] => {
                let channel = channel_for_msg_type(crate::kind(kind)).expect("a channel");
                self.gives(channel);
            }
            _ => return false,
        }
        true
    }
}
