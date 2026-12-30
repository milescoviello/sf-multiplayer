use std::collections::BTreeMap;
use std::sync::Arc;

use sf_characters::{Fighter, Input};
use sf_game::callback::Thrown;
use sf_game::multiplayer_manager::leaving::{on_player_left, on_server_created, on_server_joined};
use sf_game::{Controls, Device, Game, SteamRequest, matchmaking_handler};
use sf_protocol::SteamId;
use sf_world::GameFiles;

pub const HOST: usize = 0;
pub const GUEST: usize = 1;
const FRAME_SECONDS: f32 = 1.0 / 60.0;
const LOBBY: SteamId = SteamId((1 << 56) | (8 << 52) | (0x4_0000 << 32) | 9);

fn user(number: usize) -> SteamId {
    SteamId((1 << 56) | (1 << 52) | (1 << 32) | (number as u64 + 1))
}

struct Packet {
    arrives_at: f64,
    to: usize,
    from: SteamId,
    channel: u8,
    bytes: Vec<u8>,
}

pub struct Internet {
    pub games: Vec<Game>,
    pub inputs: [Input; 2],
    pub now: f64,
    pub thrown: Vec<Thrown>,
    lobby_data: BTreeMap<String, String>,
    on_the_way: Vec<Packet>,
    delay: f64,
}

impl Internet {
    pub fn new(files: &Arc<GameFiles>, seed: i32, ping_seconds: f64) -> Self {
        let game = |number: usize| {
            let mut game = Game::new(files.clone(), seed + number as i32).expect("a start scene");
            let steam = &mut game.multiplayer_manager.steam;
            (steam.is_initialized, steam.own, steam.lobby_member_limit) = (true, user(number), 4);
            game.multiplayer_manager.packet_handler.init();
            game.frame(FRAME_SECONDS, &Controls { pressed: vec![Device::Keyboard], inputs: vec![] });
            game
        };
        Self {
            games: vec![game(HOST), game(GUEST)],
            inputs: [Input::default(); 2],
            now: 0.0,
            thrown: vec![],
            lobby_data: BTreeMap::new(),
            on_the_way: vec![],
            delay: ping_seconds / 2.0,
        }
    }

    pub fn meet(&mut self) {
        matchmaking_handler::create_steam_lobby(&mut self.games[HOST], 4, true);
        self.answer(HOST);
        self.run_until("the fighter of the host", |own| own.fighter(HOST, HOST).is_some());
        matchmaking_handler::join_specific_server(&mut self.games[GUEST], LOBBY);
        self.answer(GUEST);
        let sees_both = |own: &Self, on| own.fighter(on, HOST).is_some() && own.fighter(on, GUEST).is_some();
        self.run_until("the meeting", |own| sees_both(own, HOST) && sees_both(own, GUEST));
    }

    pub fn answer(&mut self, who: usize) {
        while !self.games[who].steam_requests.is_empty() {
            for request in std::mem::take(&mut self.games[who].steam_requests) {
                self.answer_one(who, &request);
            }
        }
    }

    fn answer_one(&mut self, who: usize, request: &SteamRequest) {
        const ENTERED: u32 = 1;
        const OK: u32 = 1;
        match request {
            SteamRequest::CreateLobby { .. } => {
                self.enter(who);
                on_server_created(&mut self.games[who], false, OK, LOBBY);
            }
            SteamRequest::SetLobbyData { key, value, .. } => {
                self.lobby_data.insert((*key).into(), (*value).into());
            }
            SteamRequest::JoinLobby(_) => {
                self.enter(who);
                on_server_joined(&mut self.games[who], false, LOBBY);
                matchmaking_handler::on_lobby_chat_update(&mut self.games[HOST], user(who), ENTERED);
            }
            SteamRequest::LeaveLobby(_) => {
                for game in &mut self.games {
                    game.multiplayer_manager.steam.lobby_members.retain(|member| *member != user(who));
                }
                on_player_left(&mut self.games[1 - who], user(who));
            }
            _ => {}
        }
    }

    fn enter(&mut self, who: usize) {
        for game in &mut self.games {
            let steam = &mut game.multiplayer_manager.steam;
            steam.lobby_owner = user(HOST);
            steam.lobby_members.push(user(who));
            steam.lobby_data.insert(LOBBY, self.lobby_data.clone());
        }
    }

    pub fn frame(&mut self) {
        self.now += f64::from(FRAME_SECONDS);
        for Packet { to, from, channel, bytes, .. } in self.on_the_way.extract_if(.., |own| own.arrives_at <= self.now)
        {
            let inbox = &mut self.games[to].multiplayer_manager.packet_handler.inbox;
            inbox.entry(channel).or_default().push_back((from, bytes));
        }
        for who in [HOST, GUEST] {
            let game = &mut self.games[who];
            game.multiplayer_manager.steam.server_real_time = 1_000 + self.now as u32;
            let inputs = vec![(Device::Keyboard, self.inputs[who])];
            game.frame(FRAME_SECONDS, &Controls { pressed: vec![], inputs });
            self.thrown.append(&mut game.thrown);
            for packet in std::mem::take(&mut game.multiplayer_manager.packet_handler.outbox) {
                let to = usize::from(packet.remote == user(GUEST).0);
                let arrives_at = if to == who { self.now } else { self.now + self.delay };
                let (from, channel, bytes) = (user(who), packet.channel, packet.bytes);
                self.on_the_way.push(Packet { arrives_at, to, from, channel, bytes });
            }
            self.answer(who);
        }
    }

    pub fn run_until(&mut self, what: &str, is_true: impl Fn(&Self) -> bool) {
        const LONGEST_SECONDS: f64 = 30.0;
        let end = self.now + LONGEST_SECONDS;
        while !is_true(self) {
            assert!(self.now < end, "{what} never came");
            self.frame();
        }
    }

    pub fn fighter(&self, on: usize, seat: usize) -> Option<&Fighter> {
        let game = &self.games[on];
        game.controller_handler.player_with_id(seat).map(|player| &game.brawl.fighters[player.fighter])
    }

    pub fn distance_between_both_views(&self, seat: usize) -> f32 {
        let [host, guest] = [HOST, GUEST].map(|on| {
            let fighter = self.fighter(on, seat).expect("a fighter");
            fighter.middle(&self.games[on].stage.scene)
        });
        let away = host - guest;
        away.y.hypot(away.z)
    }
}
