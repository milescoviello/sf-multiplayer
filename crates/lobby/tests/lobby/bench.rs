use std::net::SocketAddr;
use std::sync::Arc;

use sf_characters::puppet::puppet;
use sf_lobby::{Lobby, Moment, Settings};
use sf_maps::{EffectNumbers, GameMap, MapPack, Weapon};
use sf_protocol::wire::Writer;
use sf_protocol::{MsgType, Packet, channel};
use sf_world::GameFiles;

pub const START: u32 = 1_794_220_131;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub to: SocketAddr,
    pub kind: MsgType,
    pub channel: u8,
    pub steam_id: u64,
    pub body: Vec<u8>,
}

impl Heard {
    pub fn text(&self) -> &str {
        std::str::from_utf8(&self.body).expect("chat is text")
    }
}

pub struct Bench {
    pub lobby: Lobby,
    pub now: f64,
}

#[derive(Clone, Copy)]
pub struct Player {
    pub slot: u8,
    pub game: SocketAddr,
    pub plugin: SocketAddr,
    pub steam_id: u64,
}

pub fn player(number: u8) -> Player {
    let address = |port| SocketAddr::from(([203, 0, 113, number + 1], port));
    Player { slot: number, game: address(5000), plugin: address(6000), steam_id: 1000 + u64::from(number) }
}

pub fn files() -> GameFiles {
    let map = |scene, name: &str| GameMap { scene, name: name.into(), world: "Woods".into(), ..GameMap::default() };
    let weapon = |id, name: &str, selected| Weapon {
        id,
        name: name.into(),
        category: "Pistols".into(),
        rarity: 2,
        selected,
        category_active: true,
    };
    let pack = MapPack {
        maps: vec![map(6, "Woods1"), map(7, "Woods2"), map(104, "Xmas1")],
        weapons: vec![weapon(0, "PISTOL", true), weapon(61, "GOD PISTOL", false)],
        ..MapPack::default()
    };
    GameFiles { pack, anatomy: puppet(), effect_numbers: EffectNumbers::default() }
}

pub fn settings() -> Settings {
    Settings { record: false, ..Settings::default() }
}

impl Bench {
    pub fn new(settings: Settings) -> Self {
        Self::with(settings, files())
    }

    pub fn with(settings: Settings, files: GameFiles) -> Self {
        let lobby = Lobby::new(settings, Arc::new(files), 7).expect("the settings are valid");
        Self { lobby, now: 100.0 }
    }

    fn moment(&self) -> Moment {
        Moment { seconds: self.now, unix: START + self.now as u32 }
    }

    pub fn heard(&mut self) -> Vec<Heard> {
        self.heard_except(None)
    }

    pub fn heard_except(&mut self, dropped: Option<MsgType>) -> Vec<Heard> {
        let packets = self.lobby.take_outgoing();
        let read = |datagram: &sf_lobby::Datagram| {
            let packet = Packet::parse(&datagram.bytes).expect("a whole packet");
            let (kind, channel, steam_id) = (packet.kind, packet.channel, packet.steam_id);
            Heard { to: datagram.to, kind, channel, steam_id, body: packet.body.to_vec() }
        };
        packets
            .iter()
            .filter(|datagram| {
                let packet = Packet::parse(&datagram.bytes).expect("a whole packet");
                dropped != Some(packet.kind)
            })
            .map(read)
            .collect()
    }

    pub fn send(&mut self, from: SocketAddr, packet: Packet) -> Vec<Heard> {
        self.lobby.receive(self.moment(), from, &packet.encode(0));
        self.heard()
    }

    pub fn wait(&mut self, seconds: f64) -> Vec<Heard> {
        self.wait_except(seconds, None)
    }

    pub fn wait_except(&mut self, seconds: f64, dropped: Option<MsgType>) -> Vec<Heard> {
        let end = self.now + seconds;
        let mut heard = Vec::new();
        while self.now < end {
            self.now = (self.now + 0.05).min(end);
            self.lobby.tick(self.moment());
            heard.extend(self.heard_except(dropped));
        }
        heard
    }

    pub fn join(&mut self, player: Player) -> Vec<Heard> {
        let mut heard = self.send(player.game, Packet::new(MsgType::CLIENT_REQUESTING_ACCEPTING, &[]));
        let mut request = Writer::default();
        request.u64(player.steam_id).u8(1);
        heard.extend(self.send(player.game, Packet::new(MsgType::CLIENT_REQUESTING_INDEX, &request.finish())));
        heard.extend(self.input(player));
        let spawn = [&[player.slot][..], &[0; 24]].concat();
        heard.extend(self.send(player.game, Packet::new(MsgType::CLIENT_REQUESTING_TO_SPAWN, &spawn)));
        heard
    }

    pub fn input(&mut self, player: Player) -> Vec<Heard> {
        let mut body = Writer::default();
        body.u32(9).u8(player.slot).f32(0.0).f32(0.0).f32(0.0).f32(0.0).u32(0);
        self.send(player.plugin, Packet::new(MsgType::PLAYER_INPUT, &body.finish()))
    }

    pub fn ready(&mut self, player: Player) -> Vec<Heard> {
        self.send(player.game, Packet::new(MsgType::CLIENT_READY_UP, &[1, player.slot]))
    }

    pub fn ready_scene(&mut self, player: Player, scene: u32) -> Vec<Heard> {
        let mut body = vec![1, player.slot];
        body.extend(scene.to_le_bytes());
        self.send(player.game, Packet::new(MsgType::CLIENT_READY_UP, &body))
    }

    pub fn ready_round(&mut self, player: Player, scene: u32, round_id: u32) -> Vec<Heard> {
        let mut body = vec![1, player.slot];
        body.extend(scene.to_le_bytes());
        body.extend(round_id.to_le_bytes());
        self.send(player.game, Packet::new(MsgType::CLIENT_READY_UP, &body))
    }

    pub fn dies(&mut self, player: Player) -> Vec<Heard> {
        let packet = Packet::new(MsgType::PLAYER_FALL_OUT, &[1]);
        self.send(player.game, packet.on(channel::player_event(player.slot)))
    }

    pub fn says(&mut self, player: Player, text: &str) -> Vec<Heard> {
        let packet = Packet::new(MsgType::PLAYER_TALKED, text.as_bytes());
        self.send(player.game, packet.on(channel::player_event(player.slot)))
    }

    pub fn answers_pings_after(&mut self, player: Player, seconds: f64) {
        let pings = self.wait(1.0);
        let ping = pings.iter().rfind(|heard| heard.kind == MsgType::PING && heard.to == player.game);
        let body = ping.expect("the lobby pings its players").body.clone();
        self.now += seconds;
        self.send(player.game, Packet::new(MsgType::PING_RESPONSE, &body));
    }

    pub fn fight(&mut self, players: &[Player]) -> Vec<Heard> {
        let mut heard = self.wait(7.0);
        for player in players {
            heard.extend(self.ready(*player));
        }
        heard.extend(self.wait(0.1));
        assert!(find(&heard, MsgType::START_MATCH).is_some(), "the round starts once everyone is ready");
        heard
    }
}

pub fn find(heard: &[Heard], kind: MsgType) -> Option<&Heard> {
    heard.iter().find(|heard| heard.kind == kind)
}

pub fn chat(heard: &[Heard]) -> Vec<&str> {
    heard.iter().filter(|heard| heard.kind == MsgType::PLAYER_TALKED).map(Heard::text).collect()
}
