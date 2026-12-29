use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use glam::{Quat, Vec2, Vec3};
use sf_characters::{Input, Limb, Means, PushKind};
use sf_protocol::control::{Op, Request, accepted_select_ack};
use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, Packet, channel};

use crate::place::facing;
use crate::shots::Fired;
use crate::weapons::{MapWeapon, NewWeapon, drop_request, put_away_request, throw_request};

const RESEND: Duration = Duration::from_millis(250);
const INPUT_INTERVAL: Duration = Duration::from_nanos(16_666_667);
const VERSION_INTERVAL: Duration = Duration::from_secs(5);
const TOKEN_VERSION_INTERVAL: Duration = Duration::from_secs(2);
const HELLO_INTERVAL: Duration = Duration::from_secs(2);
const LARGEST_DATAGRAM: usize = 65_536;
const NO_SNAKE: u16 = u16::MAX;
const HUNDREDTHS: f32 = 100.0;
const ATTACKING: u8 = 1;
const PLAYERS_AT_THIS_PC: u8 = 1;
const PLAYERS_READY: u8 = 1;
const SEND_TIME_FOLLOWS: u8 = 0x5f;
const KILLING_BLOW: f32 = 666.666;
const PLACE_BYTES: usize = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerState {
    pub position: [f32; 2],
    pub aim: [f32; 2],
    pub stick_up: i8,
    pub movement: u8,
    pub fighting: u8,
    pub weapon: u8,
}

pub fn network_position_package_size() -> usize {
    8
}

pub fn network_weapon_package_size(projectile_count: usize) -> usize {
    2 + (6 + 2 * projectile_count)
}

pub fn client_state_package_size(projectile_count: usize) -> usize {
    network_position_package_size() + network_weapon_package_size(projectile_count) + 2
}

pub fn encode_player_state(state: &PlayerState, shots: &[Fired]) -> Vec<u8> {
    state.encode(shots)
}

pub fn decode_player_state(body: &[u8]) -> Option<(Vec<Fired>, PlayerState, Option<u16>)> {
    player_update(body)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrokenPiece {
    pub index: u16,
    pub force: Vec2,
    pub multiplier: f32,
}

impl BrokenPiece {
    fn read(body: &[u8]) -> Option<Self> {
        let mut data = Reader::new(body);
        let index = data.u16()?;
        let force = Vec2::new(f32::from(data.i16()?), f32::from(data.i16()?)) / HUNDREDTHS;
        Some(Self { index, force, multiplier: data.f32()? })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Platform {
    pub key: [f32; 2],
    pub state: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MovedObject {
    pub index: u16,
    pub position: [f32; 2],
    pub up: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpawnedObject {
    pub spawnable: u16,
    pub at: Vec2,
    pub degrees: [f32; 3],
    pub object: Option<u16>,
    pub weapon: Option<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub attacker: u8,
    pub target: u8,
    pub damage: f32,
    pub kills: bool,
    pub toward: Option<Vec2>,
    pub means: Means,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Push {
    pub limb: Limb,
    pub force: Vec2,
    pub kind: PushKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Joined { slot: u8, scene: u32 },
    Refused,
    NoSeat,
    MapChanged { scene: u32, winner: Option<u8>, round_id: Option<u32> },
    PlayerMoved { slot: u8, state: PlayerState, sent: Option<u16> },
    PlayerPushed { slot: u8, push: Push },
    PlayerHurt { slot: u8, attacker: u8, damage: f32, is_deadly: bool, toward: Option<Vec2> },
    PlayerBlocked { slot: u8 },
    PlayerFellOut { slot: u8, at: Vec3, turn: Quat },
    PlayerSpawned { slot: u8, waits: bool },
    PlacesGiven(Vec<(u8, u8)>),
    FightStarts,
    PlayerFired { slot: u8, shots: Vec<Fired> },
    PlayerLeft { slot: u8 },
    PlayerTalked { slot: u8, text: String },
    ObjectsMoved { tick: u32, objects: Vec<MovedObject>, platforms: Vec<Platform> },
    ObjectUpdated(MovedObject),
    PieceBroke(BrokenPiece),
    MapInfo(Vec<u8>),
    ObjectSpawned(SpawnedObject),
    SnakeChases { object: u16, slot: Option<u8> },
    WeaponAppeared { weapon: NewWeapon, by: Option<u8> },
    WeaponTaken { slot: u8, weapon: u16 },
    MapWeapons(Vec<MapWeapon>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Plays,
    OnlyWatches,
}

enum Phase {
    Selecting,
    Accepting,
    Indexing,
    Joined { slot: u8 },
}

pub struct Connection {
    socket: UdpSocket,
    lobby: String,
    steam_id: u64,
    role: Role,
    phase: Phase,
    opened: Instant,
    next_send: Instant,
    next_input: Instant,
    next_version: Instant,
    next_hello: Instant,
    input_sequence: u32,
    pending_input: Option<Input>,
    token: Option<u32>,
    spawned: bool,
    scene: u32,
    round_id: Option<u32>,
    buffer: Vec<u8>,
}

fn unix_seconds() -> u32 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as u32)
}

impl Connection {
    pub fn open(server: SocketAddr, lobby: &str, steam_id: u64, role: Role) -> io::Result<Self> {
        let socket = UdpSocket::bind(("0.0.0.0", 0))?;
        socket.connect(server)?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            lobby: lobby.to_owned(),
            steam_id,
            role,
            phase: Phase::Selecting,
            opened: Instant::now(),
            next_send: Instant::now(),
            next_input: Instant::now(),
            next_version: Instant::now(),
            next_hello: Instant::now(),
            input_sequence: 0,
            pending_input: None,
            token: None,
            spawned: false,
            scene: 0,
            round_id: None,
            buffer: vec![0; LARGEST_DATAGRAM],
        })
    }

    pub fn inject(&mut self, datagram: &[u8]) -> Vec<Event> {
        let mut events = Vec::new();
        self.handle(datagram, &mut events);
        events
    }

    pub fn is_joined(&self) -> bool {
        matches!(self.phase, Phase::Joined { .. })
    }

    pub fn poll(&mut self) -> io::Result<Vec<Event>> {
        let mut events = Vec::new();
        if Instant::now() >= self.next_send {
            self.resend()?;
            self.next_send = Instant::now() + RESEND;
        }
        self.tick_session()?;
        let mut buffer = std::mem::take(&mut self.buffer);
        let received = self.receive(&mut buffer, &mut events);
        self.buffer = buffer;
        received.map(|()| events)
    }

    fn receive(&mut self, buffer: &mut [u8], events: &mut Vec<Event>) -> io::Result<()> {
        loop {
            match self.socket.recv(buffer) {
                Ok(count) => self.handle(&buffer[..count], events),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(error) => return Err(error),
            }
        }
    }

    pub fn say(&self, text: &str) -> io::Result<()> {
        let Phase::Joined { slot } = self.phase else { return Ok(()) };
        let talked = Packet::new(MsgType::PLAYER_TALKED, text.as_bytes());
        self.send(&talked.from_user(self.steam_id).on(channel::player_event(slot)))
    }

    pub fn player_input(&mut self, slot: u8, input: Input) -> io::Result<()> {
        let Phase::Joined { slot: own } = self.phase else { return Ok(()) };
        if own != slot || self.role != Role::Plays {
            return Ok(());
        }
        let input = self.pending_input.take().map_or(input, |pending| Input {
            jump_pressed: pending.jump_pressed || input.jump_pressed,
            punch_pressed: pending.punch_pressed || input.punch_pressed,
            punch_held: pending.punch_held || input.punch_held,
            throw_pressed: pending.throw_pressed || input.throw_pressed,
            block_held: pending.block_held || input.block_held,
            ..input
        });
        let now = Instant::now();
        if now < self.next_input {
            self.pending_input = Some(input);
            return Ok(());
        }
        self.next_input = now + INPUT_INTERVAL;
        self.input_sequence = self.input_sequence.wrapping_add(1);
        let mut body = Writer::default();
        body.u32(self.input_sequence).u8(slot);
        for axis in [input.movement[0], input.movement[1], input.aim[0], input.aim[1]] {
            body.f32(axis.clamp(-1.0, 1.0));
        }
        let buttons = u32::from(input.jump_pressed)
            | (u32::from(input.punch_pressed || input.punch_held) << 1)
            | (u32::from(input.block_held) << 2)
            | (u32::from(input.throw_pressed) << 3);
        body.u32(buttons);
        self.send(&Packet::new(MsgType::PLAYER_INPUT, &body.finish()))
    }

    pub fn report(&self, state: &PlayerState, shots: &[Fired]) -> io::Result<()> {
        let Phase::Joined { slot } = self.phase else { return Ok(()) };
        let mut body = state.encode(shots);
        let sent = self.opened.elapsed().as_millis() as u16;
        body.extend(sent.to_le_bytes().into_iter().chain([SEND_TIME_FOLLOWS]));
        let update = Packet::new(MsgType::PLAYER_UPDATE, &body);
        self.send(&update.from_user(self.steam_id).on(channel::player_update(slot)))
    }

    fn tick_session(&mut self) -> io::Result<()> {
        if !matches!(self.phase, Phase::Joined { .. }) {
            return Ok(());
        }
        let now = Instant::now();
        if now >= self.next_version {
            self.send_version()?;
            self.next_version = now + if self.token.is_some() { TOKEN_VERSION_INTERVAL } else { VERSION_INTERVAL };
        }
        if self.token.is_some() && now >= self.next_hello {
            self.send_hello()?;
            self.next_hello = now + HELLO_INTERVAL;
        }
        Ok(())
    }

    fn send_version(&self) -> io::Result<()> {
        let version = env!("CARGO_PKG_VERSION").as_bytes();
        let mut body = Writer::default();
        body.u64(self.steam_id).u8(version.len() as u8).bytes(version);
        if let Some(token) = self.token {
            body.u32(token);
        }
        self.send(&Packet::new(MsgType::CLIENT_VERSION, &body.finish()))
    }

    fn send_hello(&self) -> io::Result<()> {
        let Some(token) = self.token else { return Ok(()) };
        let mut body = Writer::default();
        body.u64(self.steam_id).u32(token);
        self.send(&Packet::new(MsgType::GAME_HELLO, &body.finish()).from_user(self.steam_id))
    }

    pub fn map_is_loaded(&mut self, scene: u32) -> io::Result<()> {
        let round_id = self.round_id;
        self.map_is_loaded_with_round(scene, round_id)
    }

    pub fn map_is_loaded_with_round(&mut self, scene: u32, round_id: Option<u32>) -> io::Result<()> {
        let Phase::Joined { slot } = self.phase else { return Ok(()) };
        self.scene = scene;
        self.round_id = round_id;
        let mut body = vec![PLAYERS_READY, slot];
        body.extend(scene.to_le_bytes());
        if let Some(round_id) = round_id {
            body.extend(round_id.to_le_bytes());
        }
        self.send(&Packet::new(MsgType::CLIENT_READY_UP, &body).from_user(self.steam_id))
    }

    pub fn pick_up(&self, weapon: u16) -> io::Result<()> {
        let Phase::Joined { slot } = self.phase else { return Ok(()) };
        let mut body = Writer::default();
        body.u8(slot).u16(weapon);
        let body = body.finish();
        self.send(&Packet::new(MsgType::CLIENT_REQUESTING_WEAPON_PICK_UP, &body).from_user(self.steam_id))
    }

    pub fn drop_weapon(&self, weapon: u8, at: Vec2, toward: Vec2) -> io::Result<()> {
        let body = drop_request(weapon, at, toward);
        self.send(&Packet::new(MsgType::CLIENT_REQUEST_WEAPON_DROP, &body).from_user(self.steam_id))
    }

    pub fn throw_weapon(&self, weapon: u8, at: Vec2, toward: Vec2, aim: Vec2) -> io::Result<()> {
        self.let_go(&throw_request(weapon, at, toward, aim))
    }

    pub fn put_weapon_away(&self, weapon: u8, at: Vec2, degrees: Vec2) -> io::Result<()> {
        self.let_go(&put_away_request(weapon, at, degrees))
    }

    fn let_go(&self, request: &[u8]) -> io::Result<()> {
        let Phase::Joined { slot } = self.phase else { return Ok(()) };
        let packet = Packet::new(MsgType::REQUESTING_WEAPON_THROW, request);
        self.send(&packet.from_user(self.steam_id).on(channel::player_event(slot)))
    }

    pub fn hurt(&self, blow: &Blow) -> io::Result<()> {
        let mut body = Writer::default();
        body.u8(blow.attacker).f32(if blow.kills { KILLING_BLOW } else { blow.damage });
        body.u8(u8::from(blow.toward.is_some()));
        if let Some(toward) = blow.toward {
            body.f32(toward.x).f32(toward.y);
        }
        body.u8(match blow.means {
            Means::Punch => 0,
            Means::Throw | Means::Shot => 2,
        });
        self.tell_of(blow.target, MsgType::PLAYER_TOOK_DAMAGE, &body.finish())
    }

    pub fn push(&self, target: u8, push: &Push) -> io::Result<()> {
        let [up, across] = (push.force / HUNDREDTHS).to_array().map(|part| part as i8);
        let mut body = Writer::default();
        body.u8(push.limb as u8).i8(up).i8(across).u8(push.kind.to_unity());
        self.tell_of(target, MsgType::PLAYER_FORCE_ADDED, &body.finish())
    }

    pub fn break_a_piece(&self, BrokenPiece { index, force, multiplier }: BrokenPiece) -> io::Result<()> {
        let [up, across] = (force * HUNDREDTHS).to_array().map(|part| part as i16);
        let mut body = Writer::default();
        body.u16(index).i16(up).i16(across).f32(multiplier);
        let kind = MsgType::OBJECT_DESTRUCTION_COLLISION;
        self.send(&Packet::new(kind, &body.finish()).from_user(self.steam_id).on(channel::OBJECT_EVENT))
    }

    pub fn push_a_thing(&self, index: u16, impulse: Vec2) -> io::Result<()> {
        const WHOLE_THING: u8 = 0;
        let [up, across] = (impulse / HUNDREDTHS).to_array().map(|part| part as i8);
        let mut body = Writer::default();
        body.u16(index).u8(WHOLE_THING).i8(up).i8(across).u8(PushKind::Impulse.to_unity());
        self.send(
            &Packet::new(MsgType::PLAYER_FORCE_ADDED, &body.finish())
                .from_user(self.steam_id)
                .on(channel::OBJECT_EVENT),
        )
    }

    pub fn spawn(&self, spawnable: u16, at: Vec2, degrees: Vec3) -> io::Result<()> {
        const NOT_SYNCED: u8 = 0;
        let mut body = Writer::default();
        body.u16(spawnable).f32(at.x).f32(at.y).f32(degrees.x).f32(degrees.y).f32(degrees.z).u8(NOT_SYNCED);
        self.send(&Packet::new(MsgType::OBJECT_SPAWNED, &body.finish()).from_user(self.steam_id))
    }

    pub fn was_blocked(&self, attacker: u8, blocker: u8, impulse: Vec2) -> io::Result<()> {
        let mut body = Writer::default();
        body.u8(Limb::Torso as u8).f32(0.0).f32(impulse.x).f32(impulse.y);
        body.u8(PushKind::Impulse.to_unity()).u8(blocker);
        self.tell_of(attacker, MsgType::PLAYER_FORCE_ADDED_AND_BLOCK, &body.finish())
    }

    pub fn fell_out(&self, slot: u8, normal: Vec2, at: Vec2) -> io::Result<()> {
        let mut body = Writer::default();
        body.u8(slot);
        for part in facing(normal).to_array().into_iter().chain([0.0, at.x, at.y]) {
            body.f32(part);
        }
        self.tell_of(slot, MsgType::PLAYER_FALL_OUT, &body.finish())
    }

    fn tell_of(&self, player: u8, kind: MsgType, body: &[u8]) -> io::Result<()> {
        self.send(&Packet::new(kind, body).from_user(self.steam_id).on(channel::player_event(player)))
    }

    fn send(&self, packet: &Packet) -> io::Result<()> {
        self.socket.send(&packet.encode(unix_seconds())).map(|_| ())
    }

    fn resend(&self) -> io::Result<()> {
        match &self.phase {
            Phase::Selecting => self.socket.send(&Request::new(Op::Select, &self.lobby, 0).encode()).map(|_| ()),
            Phase::Accepting => self.send(&Packet::new(MsgType::CLIENT_REQUESTING_ACCEPTING, &[])),
            Phase::Indexing => {
                let mut body = Writer::default();
                body.u64(self.steam_id).u8(PLAYERS_AT_THIS_PC).u8(u8::from(self.role == Role::OnlyWatches));
                self.send(&Packet::new(MsgType::CLIENT_REQUESTING_INDEX, &body.finish()).from_user(self.steam_id))
            }
            Phase::Joined { slot } if !self.spawned && self.role == Role::Plays => {
                let mut body = Writer::default();
                body.u8(*slot).bytes(&[0; PLACE_BYTES]);
                self.send(&Packet::new(MsgType::CLIENT_REQUESTING_TO_SPAWN, &body.finish()).from_user(self.steam_id))
            }
            Phase::Joined { .. } if self.role == Role::OnlyWatches => {
                const NO_KEY_PRESSED: [u8; 2] = [0; 2];
                let mut body = Writer::default();
                body.u64(self.steam_id).bytes(&NO_KEY_PRESSED);
                self.send(&Packet::new(MsgType::VIEWER_HELLO, &body.finish()))
            }
            Phase::Joined { slot } => {
                let mut body = vec![PLAYERS_READY, *slot];
                body.extend(self.scene.to_le_bytes());
                if let Some(round_id) = self.round_id {
                    body.extend(round_id.to_le_bytes());
                }
                self.send(&Packet::new(MsgType::CLIENT_READY_UP, &body).from_user(self.steam_id))
            }
        }
    }

    fn note_session_token(&mut self, body: &mut Reader) {
        if let Some(token) = body.u32() {
            self.token = Some(token);
            self.next_version = Instant::now();
            self.next_hello = Instant::now();
        }
    }

    fn handle(&mut self, datagram: &[u8], events: &mut Vec<Event>) {
        if let Some(accepted) = accepted_select_ack(datagram) {
            match self.phase {
                Phase::Selecting if accepted => self.phase = Phase::Accepting,
                Phase::Selecting => events.push(Event::Refused),
                _ => {}
            }
            return;
        }
        let Some(packet) = Packet::parse(datagram) else { return };
        let mut body = Reader::new(packet.body);
        match packet.kind {
            MsgType::CLIENT_ACCEPTED if matches!(self.phase, Phase::Accepting) => self.phase = Phase::Indexing,
            MsgType::CLIENT_INIT if matches!(self.phase, Phase::Indexing) => {
                if let Some((slot, scene)) = welcome(packet.body) {
                    self.phase = Phase::Joined { slot };
                    events.push(Event::Joined { slot, scene });
                }
            }
            MsgType::SESSION_TOKEN => self.note_session_token(&mut body),
            MsgType::SESSION_UNKNOWN => self.token = None,
            MsgType::ANNOUNCE if matches!(self.phase, Phase::Indexing) => events.push(Event::NoSeat),
            MsgType::CLIENT_SPAWNED => {
                let spawned = body.u8().zip(body.bytes(PLACE_BYTES).and_then(|_place| body.u8()));
                if let Some((slot, waits)) = spawned {
                    self.spawned |= matches!(self.phase, Phase::Joined { slot: own } if own == slot);
                    events.push(Event::PlayerSpawned { slot, waits: waits != 0 });
                }
            }
            MsgType::MAP_CHANGE => {
                events.extend(map_change(packet.body));
            }
            MsgType::PLAYER_UPDATE => {
                let Some((slot, (shots, state, sent))) =
                    channel::slot_of(packet.channel).zip(player_update(packet.body))
                else {
                    return;
                };
                if !shots.is_empty() {
                    events.push(Event::PlayerFired { slot, shots });
                }
                events.push(Event::PlayerMoved { slot, state, sent });
            }
            MsgType::PLAYER_TOOK_DAMAGE => {
                let hurt = channel::slot_of(packet.channel).zip(body.u8().zip(body.f32()));
                let toward = body.u8().filter(|has| *has != 0).and_then(|_| Some(Vec2::new(body.f32()?, body.f32()?)));
                events.extend(hurt.map(|(slot, (attacker, damage))| Event::PlayerHurt {
                    slot,
                    attacker,
                    damage,
                    is_deadly: damage.to_bits() == KILLING_BLOW.to_bits(),
                    toward,
                }));
            }
            MsgType::ROUND_SPAWNS => {
                let places = body.u8().and_then(|count| (0..count).map(|_| body.u8().zip(body.u8())).collect());
                events.extend(places.map(Event::PlacesGiven));
            }
            MsgType::START_MATCH => events.push(Event::FightStarts),
            MsgType::PLAYER_FORCE_ADDED | MsgType::PLAYER_LAVA_FORCE_ADDED | MsgType::PLAYER_FORCE_ADDED_AND_BLOCK => {
                let pushed = channel::slot_of(packet.channel).zip(push(packet.kind, packet.body));
                events.extend(pushed.map(|(slot, push)| Event::PlayerPushed { slot, push }));
                if packet.kind == MsgType::PLAYER_FORCE_ADDED_AND_BLOCK {
                    const BEFORE_THE_BLOCKER: usize = 14;
                    let blocker = packet.body.get(BEFORE_THE_BLOCKER).copied();
                    events.extend(blocker.map(|slot| Event::PlayerBlocked { slot }));
                }
            }
            MsgType::PLAYER_FALL_OUT => events.extend(fall_out(packet.body)),
            MsgType::PLAYER_TALKED => {
                let slot = channel::slot_of(packet.channel);
                let text = String::from_utf8_lossy(packet.body).into_owned();
                events.extend(slot.map(|slot| Event::PlayerTalked { slot, text }));
            }
            MsgType::WORLD_STATE_SNAPSHOT => events.extend(moved_objects(packet.body)),
            MsgType::PLAYER_LEFT => events.extend(body.u8().map(|slot| Event::PlayerLeft { slot })),
            MsgType::OBJECT_UPDATE => {
                let object = updated_object(packet.body).map(Event::ObjectUpdated);
                events.extend(object.or_else(|| snake_target(packet.body)));
            }
            MsgType::MAP_INFO => events.push(Event::MapInfo(packet.body.to_vec())),
            MsgType::OBJECT_DESTRUCTION_COLLISION => {
                events.extend(BrokenPiece::read(packet.body).map(Event::PieceBroke));
            }
            MsgType::OBJECT_SPAWNED => events.extend(spawned_object(packet.body).map(Event::ObjectSpawned)),
            MsgType::WEAPON_SPAWNED | MsgType::WEAPON_DROPPED | MsgType::WEAPON_THROWN => {
                let (weapon, by) = match packet.kind {
                    MsgType::WEAPON_SPAWNED => (NewWeapon::spawned(packet.body), None),
                    MsgType::WEAPON_DROPPED => (NewWeapon::dropped(packet.body), None),
                    _ => (NewWeapon::thrown(packet.body), channel::slot_of(packet.channel)),
                };
                events.extend(weapon.map(|weapon| Event::WeaponAppeared { weapon, by }));
            }
            MsgType::GROUND_WEAPONS_INIT => events.extend(MapWeapon::all(packet.body).map(Event::MapWeapons)),
            MsgType::WEAPON_WAS_PICKED_UP => {
                let taken = body.u8().zip(body.u16());
                events.extend(taken.map(|(slot, weapon)| Event::WeaponTaken { slot, weapon }));
            }
            _ => {}
        }
    }
}

fn updated_object(body: &[u8]) -> Option<MovedObject> {
    let mut data = Reader::new(body);
    let index = data.u16()?;
    let mut pair = || Some([data.i16()?, data.i16()?].map(|part| f32::from(part) / HUNDREDTHS));
    Some(MovedObject { index, position: pair()?, up: pair()? })
}

fn fall_out(body: &[u8]) -> Option<Event> {
    let mut data = Reader::new(body);
    let slot = data.u8()?;
    let turn = Quat::from_xyzw(data.f32()?, data.f32()?, data.f32()?, data.f32()?);
    Some(Event::PlayerFellOut { slot, turn, at: Vec3::new(data.f32()?, data.f32()?, data.f32()?) })
}

fn snake_target(body: &[u8]) -> Option<Event> {
    const NOBODY: u8 = u8::MAX;
    let mut data = Reader::new(body);
    let (object, slot) = (data.u16()?, data.u8()?);
    Some(Event::SnakeChases { object, slot: Some(slot).filter(|slot| *slot != NOBODY) })
}

fn spawned_object(body: &[u8]) -> Option<SpawnedObject> {
    const WEAPON: u8 = 1;
    const SYNCED: u8 = 2;
    let mut data = Reader::new(body);
    let spawnable = data.u16()?;
    let at = Vec2::new(data.f32()?, data.f32()?);
    let degrees = [data.f32()?, data.f32()?, data.f32()?];
    let flags = data.u8()?;
    let mut number = |flag: u8| if flags & flag == 0 { Some(None) } else { data.u16().map(Some) };
    Some(SpawnedObject { spawnable, at, degrees, object: number(SYNCED)?, weapon: number(WEAPON)? })
}

fn moved_objects(body: &[u8]) -> Option<Event> {
    const PLAYER_BYTES: usize = 17;
    const PLATFORM_BYTES: usize = 20;
    let mut data = Reader::new(body);
    let tick = data.u32()?;
    let players = usize::from(data.u8()?);
    data.bytes(players * PLAYER_BYTES)?;
    let count = usize::from(data.u16()?);
    let mut objects = Vec::with_capacity(count);
    for _ in 0..count {
        let index = data.u16()?;
        data.f32()?;
        let position = [data.f32()?, data.f32()?];
        data.f32()?;
        objects.push(MovedObject { index, position, up: [1.0, 0.0] });
    }
    data.u16()?;
    let places = usize::from(data.u16()?);
    data.bytes(places * PLATFORM_BYTES)?;
    let mut platforms = Vec::new();
    for _ in 0..data.u16()? {
        let key = [data.f32()?, data.f32()?];
        let length = usize::from(data.u8()?);
        platforms.push(Platform { key, state: data.bytes(length)?.to_vec() });
    }
    for _ in 0..data.u16()? {
        let index = data.u16()?;
        let up = [data.f32()?, data.f32()?];
        objects.iter_mut().filter(|object| object.index == index).for_each(|object| object.up = up);
    }
    Some(Event::ObjectsMoved { tick, objects, platforms })
}

fn welcome(body: &[u8]) -> Option<(u8, u32)> {
    const AFTER_THE_SLOT: usize = 6;
    let mut data = Reader::new(body);
    data.u8()?;
    let slot = data.u8()?;
    data.bytes(AFTER_THE_SLOT)?;
    Some((slot, data.u32()?))
}

fn map_change(body: &[u8]) -> Option<Event> {
    const NOBODY: u8 = u8::MAX;
    let mut data = Reader::new(body);
    let winner = Some(data.u8()?).filter(|winner| *winner != NOBODY);
    data.u8()?;
    let scene = data.u32()?;
    let round_id = data.u32();
    Some(Event::MapChanged { scene, winner, round_id })
}

fn push(kind: MsgType, body: &[u8]) -> Option<Push> {
    let mut data = Reader::new(body);
    let limb = *Limb::ALL.get(usize::from(data.u8()?))?;
    let force = if kind == MsgType::PLAYER_FORCE_ADDED_AND_BLOCK {
        let _across = data.f32()?;
        Vec2::new(data.f32()?, data.f32()?)
    } else {
        let unit = if kind == MsgType::PLAYER_LAVA_FORCE_ADDED { 1.0 / HUNDREDTHS } else { HUNDREDTHS };
        Vec2::new(data.i8()?.into(), data.i8()?.into()) * unit
    };
    Some(Push { limb, force, kind: PushKind::of_unity(data.u8()?)? })
}

fn player_update(body: &[u8]) -> Option<(Vec<Fired>, PlayerState, Option<u16>)> {
    let mut data = Reader::new(body);
    let position = [data.i16()?, data.i16()?].map(|part| f32::from(part) / HUNDREDTHS);
    let aim = [data.i8()?, data.i8()?].map(|part| f32::from(part) / HUNDREDTHS);
    let (stick_up, movement, fighting) = (data.i8()?, data.u8()?, data.u8()?);
    let mut shots = Vec::new();
    for _ in 0..data.u16()? {
        let from = Vec2::new(data.i16()?.into(), data.i16()?.into()) / HUNDREDTHS;
        let toward = Vec2::new(data.i8()?.into(), data.i8()?.into()) / HUNDREDTHS;
        let snake = data.u16().map(|snake| Some(snake).filter(|snake| *snake != NO_SNAKE))?;
        shots.push(Fired { from, toward, snake });
    }
    if fighting != ATTACKING {
        shots.clear();
    }
    let state = PlayerState { position, aim, stick_up, movement, fighting, weapon: data.u8()? };
    let sent = data.u16().filter(|_| data.u8() == Some(SEND_TIME_FOLLOWS));
    Some((shots, state, sent))
}

impl PlayerState {
    fn encode(&self, shots: &[Fired]) -> Vec<u8> {
        let [up, across] = self.position.map(|part| (part * HUNDREDTHS) as i16);
        let [aim_up, aim_across] = self.aim.map(|part| (part * HUNDREDTHS) as i8);
        let mut body = Writer::default();
        body.i16(up).i16(across).i8(aim_up).i8(aim_across).i8(self.stick_up);
        body.u8(self.movement).u8(self.fighting).u16(shots.len() as u16);
        for shot in shots {
            let [up, across] = (shot.from * HUNDREDTHS).to_array().map(|part| part as i16);
            let [toward_up, toward_across] = (shot.toward * HUNDREDTHS).to_array().map(|part| part as i8);
            body.i16(up).i16(across).i8(toward_up).i8(toward_across).u16(shot.snake.unwrap_or(NO_SNAKE));
        }
        body.u8(self.weapon);
        body.finish()
    }
}

#[cfg(test)]
mod tests {
    use std::net::UdpSocket;
    use std::time::{Duration, Instant};

    use sf_characters::Input;
    use sf_protocol::wire::Reader;
    use sf_protocol::{MsgType, Packet};

    use super::{
        Connection, Event, Fired, MovedObject, PlayerState, Role, SEND_TIME_FOLLOWS, SpawnedObject, Vec2, Writer,
        client_state_package_size, decode_player_state, encode_player_state, network_position_package_size,
        network_weapon_package_size, player_update, snake_target, spawned_object,
    };

    #[test]
    fn network_package_sizes_match_the_game() {
        assert_eq!(network_position_package_size(), 8);
        assert_eq!(network_weapon_package_size(0), 8);
        assert_eq!(network_weapon_package_size(1), 10);
        assert_eq!(network_weapon_package_size(2), 12);
        assert_eq!(client_state_package_size(0), 18);
        assert_eq!(client_state_package_size(1), 20);
        assert_eq!(client_state_package_size(2), 22);
    }

    #[test]
    fn player_state_bytes_match_the_game_field_order() {
        let state = PlayerState {
            position: [1.5, -3.2],
            aim: [0.1, -0.05],
            stick_up: 100,
            movement: 1,
            fighting: 1,
            weapon: 7,
        };
        let shots = vec![Fired { from: Vec2::new(0.5, -1.0), toward: Vec2::new(0.25, -0.5), snake: Some(6) }];
        let expected = vec![
            0x96, 0x00, 0xc0, 0xfe, 0x0a, 0xfb, 0x64, 0x01, 0x01, 0x01, 0x00, 0x32, 0x00, 0x9c, 0xff, 0x19, 0xce, 0x06,
            0x00, 0x07,
        ];
        let bytes = encode_player_state(&state, &shots);
        assert_eq!(bytes, expected);
        let (decoded_shots, decoded, sent) = decode_player_state(&bytes).expect("a player state");
        assert_eq!(decoded, state);
        assert_eq!(decoded_shots, shots);
        assert_eq!(sent, None);
        let mut with_sent = bytes;
        with_sent.extend(42u16.to_le_bytes());
        with_sent.push(SEND_TIME_FOLLOWS);
        let (_, _, sent) = decode_player_state(&with_sent).expect("a player state with send time");
        assert_eq!(sent, Some(42));
    }

    #[test]
    fn an_update_carries_the_shots_and_then_the_weapon() {
        let state = PlayerState {
            position: [1.5, -3.2],
            aim: [0.1, -0.05],
            stick_up: 100,
            movement: 1,
            fighting: 1,
            weapon: 7,
        };
        let shots = vec![Fired { from: Vec2::new(1.5, -2.5), toward: Vec2::new(0.5, -0.25), snake: Some(7) }; 2];
        assert_eq!(player_update(&state.encode(&shots)), Some((shots.clone(), state, None)));
        let waits = PlayerState { fighting: 0, ..state };
        assert_eq!(player_update(&waits.encode(&shots)), Some((vec![], waits, None)), "only an attack fires");
    }

    #[test]
    fn a_spawned_snake_has_a_number_and_the_server_says_whom_it_chases() {
        let mut spawned = Writer::default();
        spawned.u16(3).f32(5.0).f32(-2.0).f32(0.0).f32(90.0).f32(0.0).u8(3).u16(41).u16(6);
        let expected = SpawnedObject {
            spawnable: 3,
            at: Vec2::new(5.0, -2.0),
            degrees: [0.0, 90.0, 0.0],
            object: Some(41),
            weapon: Some(6),
        };
        assert_eq!(spawned_object(&spawned.finish()), Some(expected));
        for (slot, wanted) in [(1, Some(1)), (u8::MAX, None)] {
            let mut told = Writer::default();
            told.u16(41).u8(slot);
            assert_eq!(snake_target(&told.finish()), Some(Event::SnakeChases { object: 41, slot: wanted }));
        }
    }

    #[test]
    fn player_input_carries_axes_buttons_and_sequence() {
        let server = UdpSocket::bind("127.0.0.1:0").expect("a server socket");
        let address = server.local_addr().expect("an address");
        let mut client = Connection::open(address, "MAIN", 1001, Role::Plays).expect("a client");
        client.phase = super::Phase::Joined { slot: 1 };
        let input = Input {
            movement: [2.0, -2.0],
            aim: [0.25, -0.5],
            jump_pressed: true,
            punch_pressed: true,
            throw_pressed: true,
            ..Input::default()
        };
        client.player_input(1, input).expect("input sent");
        let mut buffer = [0; 128];
        let (count, _) = server.recv_from(&mut buffer).expect("input received");
        let packet = Packet::parse(&buffer[..count]).expect("an input packet");
        assert_eq!(packet.kind, MsgType::PLAYER_INPUT);
        assert_eq!(packet.steam_id, 0);
        let mut body = Reader::new(packet.body);
        assert_eq!(body.u32(), Some(1));
        assert_eq!(body.u8(), Some(1));
        assert_eq!(body.f32(), Some(1.0));
        assert_eq!(body.f32(), Some(-1.0));
        assert_eq!(body.f32(), Some(0.25));
        assert_eq!(body.f32(), Some(-0.5));
        assert_eq!(body.u32(), Some(0b1011));
        assert_eq!(body.rest(), &[] as &[u8]);
    }

    #[test]
    fn input_that_arrives_during_the_rate_cap_is_not_lost() {
        let server = UdpSocket::bind("127.0.0.1:0").expect("a server socket");
        let address = server.local_addr().expect("an address");
        let mut client = Connection::open(address, "MAIN", 1001, Role::Plays).expect("a client");
        client.phase = super::Phase::Joined { slot: 0 };
        client.next_input = Instant::now() + Duration::from_secs(60);
        client.player_input(0, Input::default()).expect("first input pending");
        client.player_input(0, Input { jump_pressed: true, ..Input::default() }).expect("second input pending");
        client.next_input = Instant::now().checked_sub(Duration::from_millis(1)).unwrap();
        client.player_input(0, Input::default()).expect("pending input sent");
        let mut buffer = [0; 128];
        let (count, _) = server.recv_from(&mut buffer).expect("input received");
        let packet = Packet::parse(&buffer[..count]).expect("an input packet");
        let mut body = Reader::new(packet.body);
        assert_eq!(body.u32(), Some(1));
        assert_eq!(body.u8(), Some(0));
        for _ in 0..4 {
            assert_eq!(body.f32(), Some(0.0));
        }
        assert_eq!(body.u32(), Some(1));
        assert_eq!(body.rest(), &[] as &[u8]);
    }

    #[test]
    fn ready_messages_carry_the_loaded_scene() {
        let server = UdpSocket::bind("127.0.0.1:0").expect("a server socket");
        let address = server.local_addr().expect("an address");
        let mut client = Connection::open(address, "MAIN", 1001, Role::Plays).expect("a client");
        client.phase = super::Phase::Joined { slot: 0 };
        client.map_is_loaded(42).expect("ready sent");
        let mut buffer = [0; 64];
        let (count, _) = server.recv_from(&mut buffer).expect("ready received");
        let packet = Packet::parse(&buffer[..count]).expect("a ready packet");
        assert_eq!(packet.kind, MsgType::CLIENT_READY_UP);
        assert_eq!(packet.body, [1, 0, 42, 0, 0, 0]);
    }

    fn snapshot(objects: u16) -> Vec<u8> {
        let mut body = Writer::default();
        body.u32(5).u8(1).bytes(&[0; 17]).u16(objects);
        for index in 0..objects {
            body.u16(index).f32(0.0).f32(f32::from(index)).f32(-2.0).f32(0.0);
        }
        body.u16(0).u16(1).bytes(&[0; 20]).u16(1).bytes(&[0; 8]).u8(1).u8(1).u16(objects);
        for index in 0..objects {
            body.u16(index).f32(0.0).f32(1.0);
        }
        body.finish()
    }

    #[test]
    fn a_map_full_of_crates_fits_into_one_update() {
        const CRATES_ON_THE_FULLEST_MAP: u16 = 162;
        let server = UdpSocket::bind("127.0.0.1:0").expect("a server socket");
        let address = server.local_addr().expect("an address");
        let mut client = Connection::open(address, "MAIN", 1001, Role::OnlyWatches).expect("a client");
        client.poll().expect("asks for the lobby");
        let (_, from) = server.recv_from(&mut [0; 64]).expect("the question");
        let body = snapshot(CRATES_ON_THE_FULLEST_MAP);
        server.send_to(&Packet::new(MsgType::WORLD_STATE_SNAPSHOT, &body).encode(0), from).expect("sent");
        std::thread::sleep(Duration::from_millis(50));
        let events = client.poll().expect("a working socket");
        let [Event::ObjectsMoved { tick: 5, objects, .. }] = &events[..] else { panic!("got {events:?}") };
        assert_eq!(objects.len(), usize::from(CRATES_ON_THE_FULLEST_MAP));
        assert_eq!(objects[161], MovedObject { index: 161, position: [161.0, -2.0], up: [0.0, 1.0] });
    }
}
