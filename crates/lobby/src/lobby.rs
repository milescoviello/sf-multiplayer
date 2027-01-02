use std::net::SocketAddr;
use std::sync::Arc;

use sf_maps::UnityRandom;
use sf_protocol::{MsgType, Packet, channel};
use sf_world::{GameFiles, PlayerUpdate, World};

use crate::checks::RateGuards;
use crate::clients::{Client, Clients};
use crate::comp::{Score, color};
use crate::damage::KillChecks;
use crate::maps::Rotation;
use crate::pings::PingClock;
use crate::playback::Playback;
use crate::recorder::Recorder;
use crate::rounds::Round;
use crate::sessions::Strangers;
use crate::settings::Settings;
use crate::snapshot::SnapshotClock;
use crate::streams::Streams;
use crate::weapons::{DropTimer, WeaponBag};

pub const OPERATOR: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED), 0);
const CLIENT_TIMEOUT: f64 = 30.0;
const SWEEP_EVERY: f64 = 5.0;

#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub seconds: f64,
    pub unix: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Datagram {
    pub to: SocketAddr,
    pub bytes: Vec<u8>,
}

pub struct Lobby {
    pub(crate) settings: Settings,
    pub(crate) files: Arc<GameFiles>,
    pub(crate) world: World,
    pub(crate) random: fastrand::Rng,
    pub(crate) now: f64,
    pub(crate) unix: u32,
    pub(crate) clients: Clients,
    pub(crate) outgoing: Vec<Datagram>,
    pub(crate) streams: Streams,
    pub(crate) round: Round,
    pub(crate) rotation: Rotation,
    pub(crate) score: Score,
    pub(crate) bag: WeaponBag,
    pub(crate) drops: DropTimer,
    pub(crate) guards: RateGuards,
    pub(crate) kills: KillChecks,
    pub(crate) pings: PingClock,
    pub(crate) strangers: Strangers,
    pub(crate) snapshots: SnapshotClock,
    pub(crate) recorder: Recorder,
    pub(crate) playback: Playback,
    pub(crate) other_lobbies: Vec<String>,
    pub(crate) log: Vec<String>,
    pub(crate) operator_replies: Vec<String>,
    next_sweep: f64,
}

impl Lobby {
    pub fn new(settings: Settings, files: Arc<GameFiles>, seed: u64) -> Result<Self, String> {
        settings.validate()?;
        let mut random = fastrand::Rng::with_seed(seed);
        let lobby = Self {
            world: World::new(files.clone(), UnityRandom::new(random.i32(..))),
            random,
            now: 0.0,
            unix: 0,
            clients: Clients::default(),
            outgoing: vec![],
            streams: Streams::default(),
            round: Round::default(),
            rotation: Rotation::new(&settings, &files.pack)?,
            score: Score::default(),
            bag: WeaponBag::new(&settings, &files.pack)?,
            drops: DropTimer::default(),
            guards: RateGuards::default(),
            kills: KillChecks::default(),
            pings: PingClock::default(),
            strangers: Strangers::default(),
            snapshots: SnapshotClock::default(),
            recorder: Recorder::new(&settings),
            playback: Playback::new(&settings),
            other_lobbies: vec![],
            log: vec![],
            operator_replies: vec![],
            next_sweep: 0.0,
            settings,
            files,
        };
        Ok(lobby)
    }

    pub fn code(&self) -> &str {
        &self.settings.code
    }

    pub fn capacity(&self) -> u8 {
        self.settings.players
    }

    pub fn player_count(&self) -> u8 {
        self.clients.players().count() as u8
    }

    pub fn is_idle(&self) -> bool {
        self.clients.is_empty()
    }

    pub fn set_other_lobbies(&mut self, others: Vec<String>) {
        self.other_lobbies = others;
    }

    pub fn take_outgoing(&mut self) -> Vec<Datagram> {
        std::mem::take(&mut self.outgoing)
    }

    pub fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }

    pub fn close(&mut self) {
        self.recorder.stop();
    }

    pub(crate) fn at(&mut self, moment: Moment) {
        self.now = moment.seconds;
        self.unix = moment.unix;
    }

    pub fn tick(&mut self, moment: Moment) {
        self.at(moment);
        self.sweep_clients();
        self.tick_round();
        self.tick_pings();
        self.tick_versions();
        self.tick_tokens();
        self.tick_playback();
        self.tick_equalizer();
        self.tick_weapon_drops();
        self.tick_world();
        self.tick_streams();
    }

    pub fn receive(&mut self, moment: Moment, from: SocketAddr, datagram: &[u8]) {
        self.at(moment);
        let Some(packet) = Packet::parse(datagram) else { return };
        match packet.kind {
            MsgType::RELIABLE => self.receive_in_order(from, packet.body),
            MsgType::RELIABLE_HEARD => self.streams.was_heard(self.now, from, packet.body),
            _ => self.receive_one(from, datagram),
        }
    }

    pub(crate) fn receive_one(&mut self, from: SocketAddr, datagram: &[u8]) {
        let Some(packet) = Packet::parse(datagram) else { return };
        if self.guards.exceeds_limits(self.now, from, packet.kind) && self.settings.enforce_checks {
            return;
        }
        match packet.kind {
            MsgType::PLAYER_INPUT => self.player_input(from, packet.body),
            MsgType::CLIENT_VERSION => self.client_version(from, packet.body),
            MsgType::VIEWER_HELLO => self.viewer_hello(from, packet.body),
            MsgType::GAME_HELLO => self.game_hello(from, packet.body),
            MsgType::PING => {
                self.note_seen(from);
                self.send(from, Packet::new(MsgType::PING_RESPONSE, packet.body));
            }
            MsgType::CLIENT_REQUESTING_ACCEPTING | MsgType::CLIENT_REQUESTING_INDEX => self.knock(from, &packet),
            _ => {
                self.note_seen(from);
                self.gameplay(from, &packet);
            }
        }
    }

    fn note_seen(&mut self, from: SocketAddr) {
        let now = self.now;
        if let Some(client) = self.clients.at_mut(from) {
            client.last_seen = now;
        }
    }

    fn knock(&mut self, from: SocketAddr, packet: &Packet) {
        if self.clients.at(from).is_none() {
            if self.clients.is_full() {
                return;
            }
            self.clients.add(Client::new(from, self.now));
        }
        self.note_seen(from);
        if packet.kind == MsgType::CLIENT_REQUESTING_ACCEPTING {
            self.send(from, Packet::new(MsgType::CLIENT_ACCEPTED, &[]).from_user(packet.steam_id));
        } else {
            self.requesting_index(from, packet.body);
        }
    }

    fn gameplay(&mut self, from: SocketAddr, packet: &Packet) {
        let Some(client) = self.clients.at(from).filter(|client| client.joined()) else { return };
        let Some(slot) = Self::speaker(client, packet.channel) else { return };
        match packet.kind {
            MsgType::PING_RESPONSE => return self.ping_response(from, packet.body),
            MsgType::CLIENT_REQUESTING_TO_SPAWN => return self.requesting_to_spawn(from, packet.body),
            MsgType::CLIENT_READY_UP => return self.ready_up(from, packet.body),
            MsgType::PLAYER_TALKED => return self.talked(from, packet),
            MsgType::CLIENT_LEFT => return self.client_left(from),
            _ if client.spectator => return,
            _ => {}
        }
        match packet.kind {
            MsgType::PLAYER_UPDATE => self.player_update(from, slot, packet),
            MsgType::PLAYER_TOOK_DAMAGE => self.took_damage(from, packet),
            MsgType::PLAYER_WON_WITH_RICOCHET => self.broadcast(packet.from_user(0)),
            MsgType::PLAYER_FALL_OUT => {
                self.broadcast_except(from, packet.from_user(0));
                self.reported_death(from, packet.channel);
            }
            MsgType::PLAYER_FORCE_ADDED => {
                if packet.channel == channel::OBJECT_EVENT {
                    self.push_object(from, packet.body);
                }
                self.broadcast_except(from, packet.from_user(0));
            }
            MsgType::PLAYER_FORCE_ADDED_AND_BLOCK
            | MsgType::PLAYER_LAVA_FORCE_ADDED
            | MsgType::LERP_PLAYER
            | MsgType::COLOR_CHANGED => self.broadcast_except(from, packet.from_user(0)),
            MsgType::OBJECT_SIMPLE_DESTRUCTION
            | MsgType::OBJECT_INVOKE_DESTRUCTION_EVENT
            | MsgType::OBJECT_DESTRUCTION_COLLISION => {
                self.broadcast(packet.from_user(0));
                self.world.destroy(packet.kind, packet.body);
            }
            MsgType::OBJECT_SPAWNED => self.client_spawned_object(from, packet),
            MsgType::OBJECT_HELLO => self.object_hello(from, packet),
            MsgType::CLIENT_REQUESTING_WEAPON_PICK_UP => self.pickup_requested(from, packet.body),
            MsgType::CLIENT_REQUEST_WEAPON_DROP => self.drop_requested(from, packet.body),
            MsgType::REQUESTING_WEAPON_THROW => self.throw_requested(from, slot, packet.body),
            _ => {}
        }
    }

    /// Several players at one computer share its address, and each speaks on the channel of its slot. What comes on
    /// another channel is from the first of them.
    fn speaker(client: &Client, on_channel: u8) -> Option<u8> {
        channel::slot_of(on_channel).filter(|slot| client.has_seat(*slot)).or_else(|| client.first_slot())
    }

    fn client_left(&mut self, from: SocketAddr) {
        if let Some(client) = self.clients.remove(from) {
            self.departed(vec![client]);
        }
    }

    fn sweep_clients(&mut self) {
        if self.now < self.next_sweep {
            return;
        }
        self.next_sweep = self.now + SWEEP_EVERY;
        let oldest = self.now - CLIENT_TIMEOUT;
        self.guards.forget_before(oldest);
        let gone = self.clients.take_where(|client| client.last_seen < oldest);
        self.streams.forget_strangers_before(oldest, |address| self.clients.at(address).is_some());
        self.departed(gone);
    }

    fn departed(&mut self, gone: Vec<Client>) {
        let mut player_left = false;
        for client in gone {
            for player in client.playing().iter().rev() {
                player_left = true;
                self.log.push(format!("{} left", color(player.slot)));
                self.world.remove_player(player.slot);
                self.tell_player_left(player.slot, client.steam_id);
            }
        }
        if player_left {
            self.player_left_round();
        }
        if self.clients.joined().next().is_none() && self.round.match_on {
            self.reset_match();
        }
    }

    fn player_update(&mut self, from: SocketAddr, slot: u8, packet: &Packet) {
        if packet.channel != channel::player_update(slot) {
            return;
        }
        let Some(client) = self.clients.at_mut(from) else { return };
        let steam_id = client.steam_id;
        let Some(player) = client.player_mut(slot) else { return };
        if let Some(update) = PlayerUpdate::parse(packet.body) {
            let [y, z] = update.place;
            player.reported = Some(crate::clients::Reported { at: self.now, y, z });
            // An update names the weapon held after its shots, so an emptied gun reads as bare hands: the shots belong
            // to the weapon from the update before.
            let weapon = player.weapon.or(update.report.weapon);
            player.weapon = update.report.weapon;
            if player.dead.is_none() {
                self.world.hear(slot, &update);
                if let Some(weapon) = weapon {
                    self.world.shoot(slot, weapon, &update.shots);
                }
            }
        }
        self.broadcast_except(from, packet.from_user(steam_id));
    }
}
