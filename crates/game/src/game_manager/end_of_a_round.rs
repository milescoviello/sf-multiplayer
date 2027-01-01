use std::sync::Arc;

use sf_characters::{AchievementData, EAchievement, MAP, START};
use sf_maps::{Body, Destructible, Node, Part, Tree, UnityRandom};
use sf_physics::math::Vec3;
use sf_protocol::p2p::read_message;
use sf_protocol::{MsgType, SteamId};

use crate::answers::{Answers, compare, list, yes};
use crate::controller_handler::Device;
use crate::dice::Dice;
use crate::invented::{EDGE, files};
use crate::network_player::NetworkPlayer;
use crate::options_holder::WeaponsSpawn;
use crate::steam::SteamRequest;
use crate::travel::{Moving, Routine};
use crate::{ConnectedClientData, Controls, Game, Happening, MapWrapper, OnScreen};

const DEVICES: [Device; 4] = [Device::Keyboard, Device::Gamepad(0), Device::Gamepad(1), Device::Gamepad(2)];
const OWN: SteamId = SteamId(0x0110_0001_0000_0001);
const LOBBY: SteamId = SteamId(0x0184_0000_0000_0077);
const ACHIEVEMENTS: [EAchievement; 2] = [EAchievement::Walkover, EAchievement::IceAge];
const WORDS: [&str; 2] = ["WON", "GOT IT"];

struct Round {
    game: Game,
    players: Vec<usize>,
    words: Option<&'static str>,
    color: usize,
}

fn index(players: &[usize], player: Option<usize>) -> i32 {
    player.and_then(|player| players.iter().position(|own| *own == player)).map_or(-1, |place| place as i32)
}

fn map_in_words(MapWrapper { map_type, map_data }: &MapWrapper) -> String {
    let digits: Vec<String> = map_data.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{map_type}:x{}", digits.concat())
}

fn piece() -> Node {
    let body = Body {
        file_order: 0,
        mass: 1.0,
        drag: 0.0,
        angular_drag: 0.0,
        gravity: false,
        kinematic: true,
        is_smoothed: false,
        collides_continuously: false,
        constraints: 0,
    };
    Node {
        name: "piece".into(),
        parent: None,
        active: true,
        layer: 0,
        position: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
        parts: vec![Part::Body(body), Part::Destructible(Destructible::default())],
        file_orders: vec![],
    }
}

impl Round {
    fn prepare(is_online: bool, dice: &mut Dice) -> Self {
        const WHITE: usize = 1;
        let random = UnityRandom::new(dice.roll(1_000_000) as i32);
        let is_host = dice.chance();
        let in_the_lobby = 1 + dice.roll(3);
        let still_in_menu = dice.one_in(3);
        let weapons_spawn = WeaponsSpawn(dice.roll(4) as i32);
        let map_type = dice.roll(3) as u8;
        let map_data = u64::from(dice.roll(3)).to_le_bytes().to_vec();
        let is_of_ice = dice.chance();
        let pieces = dice.some(0, 3, |_, _| piece());
        let extra_spawn_weapon_time = dice.roll(4) as f32 / 3.0;
        let count = 2 + dice.roll(3) as usize;
        let mut files = files();
        for map in files.pack.maps.iter_mut().filter(|_| is_of_ice) {
            map.meta_data.push("IceWorld".into());
        }
        let mut game = Game::new(Arc::new(files), 1).expect("the invented files have a start scene");
        game.options.weapons_spawn = weapons_spawn;
        game.brawl.load(&mut game.stage, &Tree { name: "map".into(), nodes: pieces });
        game.frame(1.0 / 60.0, &Controls { pressed: DEVICES[..count].to_vec(), inputs: vec![] });
        let players = game.players();
        for player in &players {
            game.brawl.fighters[*player].controller.has_control = !dice.one_in(3);
        }
        game.manager.still_in_menu = still_in_menu;
        game.manager.in_fight = true;
        game.manager.last_map_number = MapWrapper { map_type, map_data };
        game.manager.extra_spawn_weapon_time = extra_spawn_weapon_time;
        game.manager.has_shown_the_win_text = true;
        game.manager.players_alive.clone_from(&players);
        let network = &mut game.multiplayer_manager;
        network.matchmaking_handler.is_network_match = is_online;
        network.matchmaking_handler.lobby = LOBBY;
        (network.steam.own, network.steam.lobby_owner) = (OWN, if is_host { OWN } else { SteamId(OWN.0 + 1) });
        let client = |seat| Some(ConnectedClientData::new(SteamId(OWN.0 + u64::from(seat))));
        network.connected_clients = (0..in_the_lobby).map(client).collect();
        if is_online {
            for player in &players {
                game.network_players.insert(*player, NetworkPlayer::default());
            }
        }
        game.stage.random = random;
        Self { game, players, words: None, color: WHITE }
    }

    fn freeze_some(&mut self, dice: &mut Dice) {
        for body in self.game.brawl.levels[&MAP].added.bodies.iter().flatten() {
            self.game.stage.scene.bodies[*body].is_kinematic = dice.one_in(3);
        }
    }

    fn forget_the_last_step(&mut self, falls: i32) {
        self.game.happened.clear();
        self.game.manager.routines.clear();
        self.game.multiplayer_manager.packet_handler.outbox.clear();
        let stats = &mut self.game.brawl.steam_stats;
        for own in ACHIEVEMENTS {
            let (name, description) = (own.name().into(), String::new());
            stats.achievements.insert(own, AchievementData { name, description, is_achieved: false });
        }
        stats.transient_memory.put("DeathsByFalling", falls);
    }

    fn tell_what_happened(&mut self, answers: &mut Answers) {
        let mut next = self.game.manager.routines.iter().find_map(|routine| match routine {
            Routine::StartMapSequence { next, move_players, .. } => Some((map_in_words(next), *move_players)),
            _ => None,
        });
        let achievements = &self.game.brawl.steam_stats.achievements;
        let mut unlocked = ACHIEVEMENTS.into_iter().filter(|own| achievements[own].is_achieved);
        let packets = &self.game.multiplayer_manager.packet_handler.outbox;
        if let Some(message) = packets.first().and_then(|packet| read_message(&packet.bytes)) {
            assert_eq!(message.kind, MsgType::MAP_CHANGE);
            let map = MapWrapper { map_type: message.body[1], map_data: message.body[2..].to_vec() };
            answers.say(format_args!("tells of {} {}", map_in_words(&map), message.body[0]));
        }
        for happening in &self.game.happened {
            match happening {
                Happening::Won { winner, text, sound, .. } => {
                    answers.say(format_args!("plays clip{sound}"));
                    self.words = text.map(|text| WORDS[text]).or(self.words);
                    self.color = winner.map_or(self.color, |winner| index(&self.players, Some(winner)) as usize);
                    unlocked.by_ref().for_each(|own| answers.say(format_args!("unlocks {}", own.name())));
                }
                Happening::OnScreen(OnScreen::WinTextsChange) => answers.say("refreshes the wins"),
                Happening::MatchEnds { is_network_match, is_custom_match } => {
                    tell_of_the_next(answers, &mut next);
                    let [is_network_match, is_custom_match] = [*is_network_match, *is_custom_match].map(yes);
                    answers.say(format_args!("counts a match {is_network_match} {is_custom_match}"));
                }
                Happening::OffersToSubscribe => {
                    tell_of_the_next(answers, &mut next);
                    answers.say("offers to subscribe");
                }
                other => panic!("{other:?} is not of the end of a round"),
            }
        }
    }

    fn tell(&self, answers: &mut Answers) {
        let Self { game, players, words, color } = self;
        for player in players {
            let stats = &game.brawl.fighters[*player].stats;
            let [wins, kills, deaths] = [stats.wins, stats.kills, stats.deaths];
            answers.say(format_args!("{wins} {kills} {deaths} {} {}", stats.suicides, stats.crown_steals));
        }
        let alive = list(game.manager.players_alive.iter().map(|player| index(players, Some(*player))));
        let [winner, king] = [game.manager.last_winner, game.crown.crown_barrer].map(|own| index(players, own));
        answers.say(format_args!("{alive} {winner} {king}"));
        let edge = game.brawl.levels[&START].tree.nodes[EDGE as usize].active;
        let clocks = [game.manager.random_weapon_counter, game.manager.seconds_before_suddendeath].map(f32::to_bits);
        let [in_fight, edge, has_started] = [game.manager.in_fight, edge, game.online_room.has_started].map(yes);
        answers.say(format_args!("{in_fight} {edge} {:08x} {:08x} {has_started}", clocks[0], clocks[1]));
        answers.say(format_args!("{} {} {color}", yes(words.is_some()), words.unwrap_or("nothing")));
    }
}

fn tell_of_the_next(answers: &mut Answers, next: &mut Option<(String, bool)>) {
    if let Some((map, move_players)) = next.take() {
        answers.say(format_args!("goes to {map} {}", yes(move_players)));
    }
}

#[test]
fn a_death_counts_and_ends_a_round_as_in_the_game() {
    compare("GameManager.KillPlayer", |dice, answers| {
        let is_online = dice.one_in(3);
        let mut round = Round::prepare(is_online, dice);
        for _ in 0..7 {
            if dice.one_in(4) {
                round.game.manager.players_alive.clone_from(&round.players);
                for player in &round.players {
                    round.game.brawl.fighters[*player].info.is_dead = false;
                }
            }
            round.freeze_some(dice);
            round.forget_the_last_step(dice.roll(4) as i32);
            let victim = dice.of(&round.players);
            let killer = dice.of(&round.players);
            let damager = (!dice.one_in(4)).then_some(killer);
            round.game.brawl.fighters[victim].controller.damager = damager;
            round.game.brawl.fighters[killer].controller.is_ai = dice.one_in(6);
            round.game.brawl.fighters[victim].info.is_dead = !dice.one_in(5);
            let [victim_index, damager] = [Some(victim), damager].map(|own| index(&round.players, own));
            answers.say(format_args!("kills {victim_index} {damager}"));
            round.game.kill_player(victim);
            round.tell_what_happened(answers);
            answers.ask("KillPlayer", Some("nothing".into()));
            round.tell(answers);
        }
    });
}

#[test]
fn a_host_ends_a_round_as_in_the_game() {
    const NOBODY: u32 = 255;
    compare("GameManager.NetworkAllPlayersDiedButOne", |dice, answers| {
        let mut round = Round::prepare(true, dice);
        for next in 0..5 {
            round.freeze_some(dice);
            round.forget_the_last_step(dice.roll(4) as i32);
            round.game.manager.in_fight = dice.chance();
            for player in &round.players {
                round.game.set_active(*player, true);
            }
            let winner = if dice.one_in(4) { NOBODY } else { dice.roll(5) };
            answers.say(format_args!("the host says {winner}"));
            round.game.stage.random.range(0, 2);
            round.game.multiplayer_manager.packet_handler.statistics.start_recording();
            let known = (winner != NOBODY).then_some(winner as usize);
            round.game.network_all_players_died_but_one(MapWrapper::of_scene(1 + next % 2), known);
            assert_eq!(round.game.multiplayer_manager.packet_handler.statistics.update(2.0), None);
            answers.say("stops counting bytes");
            round.tell_what_happened(answers);
            answers.ask("NetworkAllPlayersDiedButOne", Some("nothing".into()));
            let players = &round.game.network_players;
            answers.say(list(round.players.iter().map(|player| yes(players[player].is_active))));
            round.tell(answers);
        }
    });
}

#[test]
fn a_restart_begins_as_the_first_start_did_as_in_the_game() {
    compare("GameManager.RestartGame", |dice, answers| {
        dice.roll(1_000_000);
        let mut game = Game::new(Arc::new(files()), 1).expect("the invented files have a start scene");
        game.happened.clear();
        let network = &mut game.multiplayer_manager;
        network.matchmaking_handler.is_network_match = dice.chance();
        network.matchmaking_handler.lobby = LOBBY;
        game.manager.still_in_menu = dice.chance();
        game.is_paused = dice.chance();
        game.manager.in_fight = dice.chance();
        let to_be_moved = dice.roll(3) as usize;
        game.manager.moving = (0..to_be_moved).map(|player| Moving::begin(player, Vec3::ZERO, Vec3::ZERO)).collect();
        game.time.time_scale = dice.of(&[0.0, 0.5, 1.0]);
        game.time.manager_time = dice.of(&[0.25, 1.0]);
        game.time.pause_time = dice.of(&[0.0, 1.0]);
        game.stage.has_played = dice.chance();
        game.restart_game();
        if matches!(game.steam_requests[..], [SteamRequest::LeaveLobby(LOBBY)]) {
            answers.say("disconnects no");
        }
        if matches!(game.happened.last(), Some(Happening::OnScreen(OnScreen::Restarts))) {
            answers.say("loads level 0");
        }
        answers.ask("RestartGame", Some("nothing".into()));
        let [still_in_menu, is_paused, in_fight, has_played] =
            [game.manager.still_in_menu, game.is_paused, game.manager.in_fight, game.stage.has_played].map(yes);
        let moved = game.manager.moving.len();
        let times = [game.time.time_scale, game.time.manager_time, game.time.pause_time];
        let times = times.map(|time| format!("{:08x}", time.to_bits())).join(" ");
        answers.say(format_args!("{still_in_menu} {is_paused} {in_fight} {moved} {times} {has_played}"));
    });
}
