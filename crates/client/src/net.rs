use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sf_protocol::control::{Op, Request, accepted_select_ack};
use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, Packet, channel};

const RESEND: Duration = Duration::from_millis(250);
const BUFFER: usize = 4096;
const HUNDREDTHS: f32 = 100.0;
const SHOT_BYTES: usize = 8;
const PLAYERS_AT_THIS_PC: u8 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerState {
    pub position: [f32; 2],
    pub aim: [f32; 2],
    pub stick_up: i8,
    pub movement: u8,
    pub fighting: u8,
    pub weapon: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Joined { slot: u8 },
    Refused,
    NoSeat,
    MapChanged { scene: u32 },
    PlayerMoved { slot: u8, state: PlayerState },
    PlayerLeft { slot: u8 },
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
    next_send: Instant,
    spawned: bool,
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
            next_send: Instant::now(),
            spawned: false,
        })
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
        let mut buffer = [0; BUFFER];
        loop {
            match self.socket.recv(&mut buffer) {
                Ok(count) => self.handle(&buffer[..count], &mut events),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) => return Err(error),
            }
        }
        Ok(events)
    }

    pub fn say(&self, text: &str) -> io::Result<()> {
        let Phase::Joined { slot } = self.phase else { return Ok(()) };
        let talked = Packet::new(MsgType::PLAYER_TALKED, text.as_bytes());
        self.send(&talked.from_user(self.steam_id).on(channel::player_event(slot)))
    }

    pub fn report(&self, state: &PlayerState) -> io::Result<()> {
        let Phase::Joined { slot } = self.phase else { return Ok(()) };
        let body = state.encode();
        let update = Packet::new(MsgType::PLAYER_UPDATE, &body);
        self.send(&update.from_user(self.steam_id).on(channel::player_update(slot)))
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
                body.u8(*slot).bytes(&[0; 24]);
                self.send(&Packet::new(MsgType::CLIENT_REQUESTING_TO_SPAWN, &body.finish()).from_user(self.steam_id))
            }
            Phase::Joined { .. } => Ok(()),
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
                if let Some(slot) = client_init_slot(packet.body) {
                    self.phase = Phase::Joined { slot };
                    events.push(Event::Joined { slot });
                }
            }
            MsgType::ANNOUNCE if matches!(self.phase, Phase::Indexing) => events.push(Event::NoSeat),
            MsgType::CLIENT_SPAWNED => {
                self.spawned |= matches!(self.phase, Phase::Joined { slot } if body.u8() == Some(slot));
            }
            MsgType::MAP_CHANGE => {
                events.extend(map_change_scene(packet.body).map(|scene| Event::MapChanged { scene }));
            }
            MsgType::PLAYER_UPDATE => {
                let moved = channel::slot_of(packet.channel).zip(PlayerState::parse(packet.body));
                events.extend(moved.map(|(slot, state)| Event::PlayerMoved { slot, state }));
            }
            MsgType::PLAYER_LEFT => events.extend(body.u8().map(|slot| Event::PlayerLeft { slot })),
            _ => {}
        }
    }
}

fn client_init_slot(body: &[u8]) -> Option<u8> {
    let mut data = Reader::new(body);
    data.u8()?;
    data.u8()
}

fn map_change_scene(body: &[u8]) -> Option<u32> {
    let mut data = Reader::new(body);
    data.u8()?;
    data.u8()?;
    data.u32()
}

impl PlayerState {
    fn parse(body: &[u8]) -> Option<Self> {
        let mut data = Reader::new(body);
        let position = [data.i16()?, data.i16()?].map(|part| f32::from(part) / HUNDREDTHS);
        let aim = [data.i8()?, data.i8()?].map(|part| f32::from(part) / HUNDREDTHS);
        let (stick_up, movement, fighting) = (data.i8()?, data.u8()?, data.u8()?);
        let shots = data.u16()?;
        data.bytes(usize::from(shots) * SHOT_BYTES)?;
        Some(Self { position, aim, stick_up, movement, fighting, weapon: data.u8()? })
    }

    fn encode(&self) -> Vec<u8> {
        let no_shots = 0;
        let [up, across] = self.position.map(|part| (part * HUNDREDTHS) as i16);
        let [aim_up, aim_across] = self.aim.map(|part| (part * HUNDREDTHS) as i8);
        let mut body = Writer::default();
        body.i16(up).i16(across).i8(aim_up).i8(aim_across).i8(self.stick_up);
        body.u8(self.movement).u8(self.fighting).u16(no_shots).u8(self.weapon);
        body.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::{PlayerState, Writer};

    #[test]
    fn the_weapon_follows_the_shots_in_an_update() {
        let mut body = Writer::default();
        body.i16(150).i16(-320).i8(10).i8(-5).i8(100).u8(1).u8(1).u16(2);
        body.bytes(&[9; 16]).u8(7);
        let expected = PlayerState {
            position: [1.5, -3.2],
            aim: [0.1, -0.05],
            stick_up: 100,
            movement: 1,
            fighting: 1,
            weapon: 7,
        };
        assert_eq!(PlayerState::parse(&body.finish()), Some(expected));
    }
}
