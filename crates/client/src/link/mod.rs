use std::collections::VecDeque;
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sf_characters::Input;
use sf_game::multiplayer_manager::leaving::on_server_joined;
use sf_game::{ConnectedClientData, Game, LobbyType, SteamRequest, matchmaking_handler};
use sf_protocol::control::{Op, Request, accepted_select_ack};
use sf_protocol::p2p::{OutgoingPacket, SendMethod, read_message, write_message};
use sf_protocol::packet::timestamp_of;
use sf_protocol::reliable::{Arrived, Stream};
use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, Packet, SteamId, channel};

use snapshots::Snapshots;

mod game_messages;
mod snapshots;

const LARGEST_DATAGRAM: usize = 65_536;
const SELECT_INTERVAL: Duration = Duration::from_millis(250);
const VERSION_INTERVAL: Duration = Duration::from_secs(5);
const TOKEN_VERSION_INTERVAL: Duration = Duration::from_secs(2);
const HELLO_INTERVAL: Duration = Duration::from_secs(2);
const VIEWER_HELLO_INTERVAL: Duration = Duration::from_millis(250);
const INPUT_INTERVAL: Duration = Duration::from_nanos(16_666_667);
const SEATS: usize = 4;
const BEFORE_THE_SCENE_OF_A_WELCOME: usize = 7;
const BEFORE_THE_SCENE_OF_A_MAP: usize = 2;
const UNIVERSE: u64 = 1 << 56;
const LOBBY: SteamId = SteamId(UNIVERSE | (8 << 52) | (0x4_0000 << 32) | 1);
const SERVER: SteamId = SteamId(UNIVERSE | (3 << 52) | 1);

pub fn user_with_account(account: u32) -> SteamId {
    const INDIVIDUAL: u64 = 1 << 52;
    const DESKTOP: u64 = 1 << 32;
    SteamId(UNIVERSE | INDIVIDUAL | DESKTOP | u64::from(account))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Plays,
    OnlyWatches,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NoSuchLobby,
    NoSeat,
}

enum Far {
    Server { socket: UdpSocket, lobby: String },
    Recording { welcome: Vec<u8> },
}

/// The game reaches its host through Steam. A server is that host here: it is the owner of a lobby with everyone in it.
pub struct Link {
    far: Far,
    own: SteamId,
    role: Role,
    opened: Instant,
    select: Option<Select>,
    stream: Stream,
    arrived: VecDeque<Vec<u8>>,
    pub refusal: Option<Refusal>,
    has_entered: bool,
    has_a_seat: bool,
    is_ready: bool,
    start_is_held: bool,
    has_begun: bool,
    has_spawned: [bool; SEATS],
    scene: Option<u32>,
    round: Option<u32>,
    snapshots: Snapshots,
    token: Option<u32>,
    next_version: Instant,
    next_hello: Instant,
    next_input: Instant,
    input_sequence: u32,
    pending_input: Option<Input>,
    buffer: Vec<u8>,
}

struct Select {
    datagram: Vec<u8>,
    next: Instant,
}

fn unix_seconds() -> u32 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as u32)
}

fn pass_to_the_game(game: &mut Game, channel: u8, message: &[u8]) {
    let inbox = &mut game.multiplayer_manager.packet_handler.inbox;
    inbox.entry(channel).or_default().push_back((SERVER, message.to_vec()));
}

fn meet(user: SteamId, game: &mut Game) {
    let members = &mut game.multiplayer_manager.steam.lobby_members;
    if user != SteamId::UNASSIGNED && !members.contains(&user) {
        members.push(user);
    }
}

/// The game tells everyone who has a seat, and its host has one. A server has none, so who is alone would tell nobody.
fn seat_the_server(game: &mut Game) {
    let manager = &mut game.multiplayer_manager;
    if manager.has_been_initialized_from_server
        && let Some(seat) = manager.connected_clients.get_mut(SEATS)
        && seat.is_none()
    {
        *seat = Some(ConnectedClientData::new(SERVER));
    }
}

fn note_the_ping(seat: usize, milliseconds: u16, game: &mut Game) {
    let clients = &mut game.multiplayer_manager.connected_clients;
    if let Some(client) = clients.get_mut(seat).and_then(Option::as_mut) {
        client.ping_in_ms = f32::from(milliseconds);
    }
}

/// The game sends a message to one after the other before it sends the next, which may say the same again.
fn once_for_all(told: Vec<OutgoingPacket>, own: SteamId) -> Vec<OutgoingPacket> {
    let mut once: Vec<OutgoingPacket> = vec![];
    for packet in told {
        let is_a_copy = once.iter().rfind(|sent| SteamId(sent.remote) != own).is_some_and(|sent| {
            sent.remote != packet.remote && (sent.channel, &sent.bytes) == (packet.channel, &packet.bytes)
        });
        if SteamId(packet.remote) == own || !is_a_copy {
            once.push(packet);
        }
    }
    once
}

impl Link {
    pub fn open(server: SocketAddr, lobby: &str, own: SteamId, role: Role) -> io::Result<Self> {
        let socket = UdpSocket::bind(("0.0.0.0", 0))?;
        socket.connect(server)?;
        socket.set_nonblocking(true)?;
        Ok(Self::to(Far::Server { socket, lobby: lobby.to_owned() }, own, role))
    }

    pub fn to_a_recording(roster: &[(u8, SteamId)], options: [u8; 4]) -> Self {
        const NOBODY_THERE: u32 = 1;
        let welcome = game_messages::welcome_to_a_recording(roster, options);
        Self::to(Far::Recording { welcome }, user_with_account(NOBODY_THERE), Role::OnlyWatches)
    }

    fn to(far: Far, own: SteamId, role: Role) -> Self {
        let now = Instant::now();
        Self {
            far,
            own,
            role,
            opened: now,
            select: None,
            stream: Stream::new(fastrand::u32(..)),
            arrived: VecDeque::new(),
            refusal: None,
            has_entered: false,
            has_a_seat: false,
            is_ready: false,
            start_is_held: false,
            has_begun: false,
            has_spawned: [false; SEATS],
            scene: None,
            round: None,
            snapshots: Snapshots::default(),
            token: None,
            next_version: now,
            next_hello: now,
            next_input: now,
            input_sequence: 0,
            pending_input: None,
            buffer: vec![0; LARGEST_DATAGRAM],
        }
    }

    pub fn join(&mut self, game: &mut Game) -> io::Result<()> {
        let steam = &mut game.multiplayer_manager.steam;
        (steam.is_initialized, steam.own, steam.lobby_member_limit) = (true, self.own, SEATS + 1);
        game.multiplayer_manager.packet_handler.init();
        matchmaking_handler::join_specific_server(game, LOBBY);
        self.answer_what_the_game_asks_of_steam(game)
    }

    pub fn plays(&self) -> bool {
        self.role == Role::Plays
    }

    pub fn has_a_seat(&self) -> bool {
        self.has_a_seat
    }

    fn answer_what_the_game_asks_of_steam(&mut self, game: &mut Game) -> io::Result<()> {
        for request in std::mem::take(&mut game.steam_requests) {
            match request {
                SteamRequest::JoinLobby(_) => match &self.far {
                    Far::Server { lobby, .. } => {
                        let datagram = Request::new(Op::Select, lobby, 0).encode();
                        self.select = Some(Select { datagram, next: Instant::now() });
                        self.stream = Stream::new(fastrand::u32(..));
                    }
                    Far::Recording { .. } => self.enter(game),
                },
                SteamRequest::LeaveLobby(_) => {
                    self.say_goodbye()?;
                    (self.has_entered, self.has_a_seat, self.select) = (false, false, None);
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn send(&self, packet: &Packet) -> io::Result<()> {
        self.send_datagram(&packet.encode(unix_seconds()))
    }

    fn send_datagram(&self, datagram: &[u8]) -> io::Result<()> {
        if let Far::Server { socket, .. } = &self.far { socket.send(datagram).map(|_| ()) } else { Ok(()) }
    }

    /// Nobody listens to the line any more who could hear that the server missed it.
    fn say_goodbye(&self) -> io::Result<()> {
        const TIMES: usize = 3;
        let left = self.own.0.to_le_bytes();
        (0..TIMES).try_for_each(|_| self.send(&Packet::new(MsgType::CLIENT_LEFT, &left).from_user(self.own.0)))
    }

    fn seconds(&self) -> f64 {
        self.opened.elapsed().as_secs_f64()
    }

    /// In one frame the game hears of a new map before it hears of the deaths that led there, and then no longer listens for
    /// them.
    pub fn receive(&mut self, game: &mut Game) -> io::Result<()> {
        self.say_again()?;
        while let Some(datagram) = self.next_datagram()? {
            self.put_in_order(datagram)?;
        }
        let mut is_first = true;
        while let Some(datagram) = self.arrived.pop_front() {
            if !is_first && Packet::parse(&datagram).is_some_and(|packet| packet.kind == MsgType::MAP_CHANGE) {
                self.arrived.push_front(datagram);
                break;
            }
            self.hear(&datagram, game);
            is_first = false;
        }
        let time = game.multiplayer_manager.steam.server_real_time;
        for message in self.snapshots.objects_due(game) {
            pass_to_the_game(game, channel::OBJECT_UPDATE, &write_message(&message, MsgType::OBJECT_UPDATE, time));
        }
        self.answer_what_the_game_asks_of_steam(game)
    }

    fn say_again(&mut self) -> io::Result<()> {
        let now = Instant::now();
        if let Some(select) = self.select.as_mut().filter(|select| now >= select.next) {
            select.next = now + SELECT_INTERVAL;
            let datagram = select.datagram.clone();
            self.send_datagram(&datagram)?;
        }
        let now = self.seconds();
        self.stream.due(now).iter().try_for_each(|datagram| self.send_datagram(datagram))
    }

    fn put_in_order(&mut self, datagram: Vec<u8>) -> io::Result<()> {
        let now = self.seconds();
        match Packet::parse(&datagram) {
            Some(Packet { kind: MsgType::RELIABLE, body, .. }) => {
                let Arrived { datagrams, answer } = self.stream.hear(body, unix_seconds());
                self.arrived.extend(datagrams);
                answer.map_or(Ok(()), |answer| self.send_datagram(&answer))
            }
            Some(Packet { kind: MsgType::RELIABLE_HEARD, body, .. }) => {
                self.stream.was_heard(now, body);
                Ok(())
            }
            _ => {
                self.arrived.push_back(datagram);
                Ok(())
            }
        }
    }

    fn next_datagram(&mut self) -> io::Result<Option<Vec<u8>>> {
        let Far::Server { socket, .. } = &self.far else { return Ok(None) };
        match socket.recv(&mut self.buffer) {
            Ok(count) => Ok(Some(self.buffer[..count].to_vec())),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub fn hear(&mut self, datagram: &[u8], game: &mut Game) {
        if let Some(is_accepted) = accepted_select_ack(datagram) {
            if self.select.take().is_some() && is_accepted {
                self.enter(game);
            } else if !self.has_entered && !is_accepted {
                self.refusal = Some(Refusal::NoSuchLobby);
            }
            return;
        }
        let Some(packet) = Packet::parse(datagram) else { return };
        let time = timestamp_of(datagram).unwrap_or_default();
        let steam = &mut game.multiplayer_manager.steam;
        steam.server_real_time = steam.server_real_time.max(time);
        if !self.hear_what_only_the_server_says(&packet, game)
            && let Some(body) = self.as_the_game_knows_it(&packet, game)
            && !(packet.kind == MsgType::OBJECT_UPDATE && self.snapshots.hold_an_object(&body))
        {
            pass_to_the_game(game, packet.channel, &write_message(&body, packet.kind, time));
        }
    }

    fn enter(&mut self, game: &mut Game) {
        self.has_entered = true;
        let steam = &mut game.multiplayer_manager.steam;
        (steam.lobby_owner, steam.lobby_members) = (SERVER, vec![SERVER, self.own]);
        let data = [
            (matchmaking_handler::VERSION_KEY, matchmaking_handler::VERSION_VALUE),
            (matchmaking_handler::LOBBY_TYPE_KEY, LobbyType::FriendsOnly.name()),
        ];
        let data = data.map(|(key, value)| (key.to_owned(), value.to_owned()));
        steam.lobby_data.insert(LOBBY, data.into_iter().collect());
        on_server_joined(game, false, LOBBY);
    }

    fn hear_what_only_the_server_says(&mut self, packet: &Packet, game: &mut Game) -> bool {
        let mut body = Reader::new(packet.body);
        match packet.kind {
            MsgType::SESSION_TOKEN => {
                self.token = body.u32().or(self.token);
                (self.next_version, self.next_hello) = (Instant::now(), Instant::now());
            }
            MsgType::SESSION_UNKNOWN => self.token = None,
            MsgType::ANNOUNCE => {
                if !self.has_a_seat {
                    self.refusal = Some(Refusal::NoSeat);
                }
            }
            MsgType::ROUND_SPAWNS => {
                let count = body.u8().unwrap_or_default();
                let places = (0..count).map_while(|_| Some((usize::from(body.u8()?), usize::from(body.u8()?))));
                game.multiplayer_manager.places = places.collect();
            }
            MsgType::PLAYER_LEFT => {
                if let Some((seat, user)) = body.u8().zip(body.u64()) {
                    self.see_off(usize::from(seat), SteamId(user), game);
                }
            }
            MsgType::PLAYER_PINGS => {
                for _ in 0..body.u8().unwrap_or_default() {
                    let Some((seat, milliseconds)) = body.u8().zip(body.u16()) else { break };
                    note_the_ping(usize::from(seat), milliseconds, game);
                }
            }
            MsgType::WORLD_STATE_SNAPSHOT => {
                let time = game.multiplayer_manager.steam.server_real_time;
                for message in self.snapshots.hear(packet.body, game) {
                    pass_to_the_game(game, channel::DEFAULT, &write_message(&message, MsgType::MAP_INFO_SYNC, time));
                }
            }
            _ => return false,
        }
        true
    }

    fn see_off(&mut self, seat: usize, user: SteamId, game: &mut Game) {
        const LEFT: u32 = 2;
        if let Some(has_spawned) = self.has_spawned.get_mut(seat) {
            *has_spawned = false;
        }
        game.multiplayer_manager.steam.lobby_members.retain(|member| *member != user);
        matchmaking_handler::on_lobby_chat_update(game, user, LEFT);
    }

    /// The messages of the server have grown since the game's own, and who is late hears of a round twice.
    fn as_the_game_knows_it(&mut self, packet: &Packet, game: &mut Game) -> Option<Vec<u8>> {
        let body = packet.body;
        match packet.kind {
            MsgType::CLIENT_INIT => {
                let Some((welcome, users)) = game_messages::welcome(body, self.own) else {
                    self.refusal = Some(Refusal::NoSeat);
                    return None;
                };
                (self.has_a_seat, self.scene) =
                    (true, welcome.get(BEFORE_THE_SCENE_OF_A_WELCOME..).and_then(game_messages::scene_in));
                for user in users {
                    meet(user, game);
                }
                Some(welcome)
            }
            MsgType::CLIENT_JOINED => {
                let mut joined = Reader::new(body);
                let (_, user) = joined.u8().zip(joined.u64())?;
                meet(SteamId(user), game);
                Some(body.to_vec())
            }
            MsgType::CLIENT_SPAWNED => {
                let seat = usize::from(*body.first()?);
                (!std::mem::replace(self.has_spawned.get_mut(seat)?, true)).then(|| body.to_vec())
            }
            MsgType::MAP_CHANGE => {
                let (map, round) = game_messages::map_and_round(body)?;
                if round.is_some() && round <= self.round {
                    return None;
                }
                self.round = round.or(self.round);
                (self.is_ready, self.start_is_held, self.has_begun) = (false, false, false);
                self.scene = map.get(BEFORE_THE_SCENE_OF_A_MAP..).and_then(game_messages::scene_in);
                self.snapshots.forget();
                Some(map)
            }
            MsgType::START_MATCH => {
                self.start_is_held = !self.is_ready;
                (self.is_ready && self.begins(game)).then(Vec::new)
            }
            MsgType::GROUND_WEAPONS_INIT => game_messages::ground_weapons(body, game),
            _ => Some(body.to_vec()),
        }
    }

    fn begins(&mut self, game: &Game) -> bool {
        !std::mem::replace(&mut self.has_begun, true) && !game.manager.in_fight
    }

    pub fn tell(&mut self, game: &mut Game) -> io::Result<()> {
        seat_the_server(game);
        let told = std::mem::take(&mut game.multiplayer_manager.packet_handler.outbox);
        for OutgoingPacket { remote, channel, method, bytes } in once_for_all(told, self.own) {
            let Some(message) = read_message(&bytes) else { continue };
            if SteamId(remote) == self.own {
                if !game_messages::comes_back_from_the_server(message.kind) {
                    pass_to_the_game(game, channel, &bytes);
                }
                continue;
            }
            if let Far::Recording { welcome } = &self.far {
                let answer = game_messages::answer_of_a_recording(message.kind, welcome);
                self.is_ready |= message.kind == MsgType::CLIENT_READY_UP;
                if let Some(answer) = answer {
                    self.hear(&answer, game);
                }
                continue;
            }
            self.tell_the_server(message.kind, message.body, channel, method)?;
        }
        if self.is_ready && std::mem::take(&mut self.start_is_held) && self.begins(game) {
            let time = game.multiplayer_manager.steam.server_real_time;
            pass_to_the_game(game, channel::EVENTS, &write_message(&[], MsgType::START_MATCH, time));
        }
        self.keep_the_session()?;
        self.answer_what_the_game_asks_of_steam(game)
    }

    fn tell_the_server(&mut self, kind: MsgType, body: &[u8], channel: u8, method: SendMethod) -> io::Result<()> {
        let watches = self.role == Role::OnlyWatches;
        let mut body = body.to_vec();
        match kind {
            MsgType::PING => return Ok(()),
            MsgType::CLIENT_REQUESTING_INDEX => body.push(u8::from(watches)),
            MsgType::CLIENT_REQUESTING_TO_SPAWN if watches => return Ok(()),
            MsgType::CLIENT_READY_UP => {
                self.is_ready = true;
                body.extend(self.scene.into_iter().flat_map(u32::to_le_bytes));
                body.extend(self.round.filter(|_| self.scene.is_some()).into_iter().flat_map(u32::to_le_bytes));
            }
            MsgType::PLAYER_UPDATE => {
                let sent = self.opened.elapsed().as_millis() as u16;
                game_messages::add_the_time_of_sending(&mut body, sent);
            }
            _ => {}
        }
        let datagram = Packet::new(kind, &body).from_user(self.own.0).on(channel).encode(unix_seconds());
        let may_be_lost = matches!(method, SendMethod::Unreliable | SendMethod::UnreliableNoDelay);
        let now = self.seconds();
        let datagram = if may_be_lost { datagram } else { self.stream.send(now, &datagram) };
        self.send_datagram(&datagram)
    }

    pub fn send_the_input(&mut self, seat: u8, input: Input) -> io::Result<()> {
        if !self.has_a_seat || self.role != Role::Plays {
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
        self.send(&Packet::new(MsgType::PLAYER_INPUT, &game_messages::input(self.input_sequence, seat, input)))
    }

    fn keep_the_session(&mut self) -> io::Result<()> {
        let now = Instant::now();
        if !self.has_a_seat {
            return Ok(());
        }
        if now >= self.next_version {
            let version = env!("CARGO_PKG_VERSION").as_bytes();
            let mut body = Writer::default();
            body.u64(self.own.0).u8(version.len() as u8).bytes(version);
            self.token.into_iter().for_each(|token| {
                body.u32(token);
            });
            self.send(&Packet::new(MsgType::CLIENT_VERSION, &body.finish()))?;
            self.next_version = now + if self.token.is_some() { TOKEN_VERSION_INTERVAL } else { VERSION_INTERVAL };
        }
        if now < self.next_hello {
            return Ok(());
        }
        if self.role == Role::OnlyWatches {
            const NO_KEY_PRESSED: [u8; 2] = [0; 2];
            let mut body = Writer::default();
            body.u64(self.own.0).bytes(&NO_KEY_PRESSED);
            self.next_hello = now + VIEWER_HELLO_INTERVAL;
            return self.send(&Packet::new(MsgType::VIEWER_HELLO, &body.finish()));
        }
        self.next_hello = now + HELLO_INTERVAL;
        let Some(token) = self.token else { return Ok(()) };
        let mut body = Writer::default();
        body.u64(self.own.0).u32(token);
        self.send(&Packet::new(MsgType::GAME_HELLO, &body.finish()).from_user(self.own.0))
    }
}

#[cfg(test)]
mod tests {
    use sf_protocol::SteamId;
    use sf_protocol::p2p::{OutgoingPacket, SendMethod};

    use super::once_for_all;

    #[test]
    fn two_equal_blows_in_a_frame_are_two_messages() {
        const OWN: u64 = 1;
        let packet =
            |remote, blow: u8| OutgoingPacket { remote, channel: 5, method: SendMethod::Reliable, bytes: vec![blow] };
        let to_everyone = |blow| [2, OWN, 3, 4].map(|remote| packet(remote, blow));
        let told = [to_everyone(7), to_everyone(7), to_everyone(8)].concat();
        let once = [packet(2, 7), packet(OWN, 7), packet(2, 7), packet(OWN, 7), packet(2, 8), packet(OWN, 8)];
        assert_eq!(once_for_all(told, SteamId(OWN)), once);
    }
}
