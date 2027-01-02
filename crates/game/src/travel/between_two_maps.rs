use std::sync::Arc;

use sf_characters::{Limb, MAP};
use sf_maps::{BuiltByHand, Curve, GameMap, Key, Source, UnityRandom};
use sf_protocol::SteamId;

use crate::answers::{Answers, compare, list, yes};
use crate::controller_handler::Device;
use crate::dice::Dice;
use crate::invented::files;
use crate::multiplayer_manager::elsewhere::Elsewhere;
use crate::network_player::NetworkPlayer;
use crate::options_holder::WeaponsSpawn;
use crate::{ConnectedClientData, ConnectionErrorType, Controls, Game, Happening, MapType, MapWrapper, OnScreen};

const DEVICES: [Device; 4] = [Device::Keyboard, Device::Gamepad(0), Device::Gamepad(1), Device::Gamepad(2)];
const OWN: SteamId = SteamId(0x0110_0001_0000_0001);
const OWN_MAP: u32 = 7;
const KNOWN: u64 = OWN_MAP as u64;
const UNKNOWN: u64 = KNOWN + 1;
const LOBBY: SteamId = SteamId(0x0184_0000_0000_0077);

fn steps(from: f32, to: f32) -> Curve {
    let key = |step: u8| {
        let time = f32::from(step) / 4.0;
        Key { time, value: from + (to - from) * time, slope_in: f32::INFINITY, slope_out: f32::INFINITY }
    };
    Curve { keys: (0..5).map(key).collect() }
}

fn prepare(dice: &mut Dice) -> Game {
    dice.roll(1_000_000);
    let is_online = dice.chance();
    let mut files = files();
    if let Some(start) = &mut files.pack.start {
        start.travel.map.first.curve = steps(40.0, 0.0);
        start.travel.map.second.curve = steps(0.0, 40.0);
        start.travel.players = steps(0.0, 1.0);
    }
    let own_map = GameMap {
        scene: OWN_MAP,
        map_size: Some(20.0),
        source: Some(Source::Workshop(KNOWN)),
        ..files.pack.maps[0].clone()
    };
    files.pack.maps.push(own_map);
    let mut game = Game::new(Arc::new(files), 1).expect("the invented files have a start scene");
    game.options.weapons_spawn = WeaponsSpawn::NEVER;
    let count = 1 + dice.roll(4) as usize;
    game.frame(1.0 / 64.0, &Controls { pressed: DEVICES[..count].to_vec(), inputs: vec![] });
    let players = game.players();
    for player in &players {
        game.brawl.fighters[*player].controller.has_control = !dice.one_in(3);
    }
    if is_online {
        for (seat, player) in players.iter().enumerate() {
            let mut own = NetworkPlayer::default();
            own.init_network_spawn_id(seat as u16);
            own.has_local_control = true;
            game.network_players.insert(*player, own);
        }
    }
    let network = &mut game.multiplayer_manager;
    network.matchmaking_handler.is_network_match = is_online;
    network.matchmaking_handler.lobby = LOBBY;
    (network.steam.own, network.steam.lobby_owner) = (OWN, OWN);
    network.connected_clients = players.iter().map(|_| Some(ConnectedClientData::new(OWN))).collect();
    game.manager.in_fight = false;
    game.unscaled_seconds = 0.0;
    game
}

fn next(trip: u32, dice: &mut Dice) -> MapWrapper {
    let kind = dice.roll(4);
    if trip == 0 || kind > 1 {
        return MapWrapper::of_scene(1 + trip % 2);
    }
    let number = if kind == 0 && trip == 1 { KNOWN } else { UNKNOWN };
    MapWrapper { map_type: MapType::CustomOnline as u8, map_data: number.to_le_bytes().to_vec() }
}

fn in_words(MapWrapper { map_type, map_data }: &MapWrapper) -> String {
    let digits: Vec<String> = map_data.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{map_type}:x{}", digits.concat())
}

fn hold_something(game: &mut Game) {
    for player in game.players() {
        let own = &mut game.brawl.fighters[player];
        own.rigidbody_settings.drag_handlers[Limb::Hip as usize].extra_drag = 1.0;
        own.fighting.has_requested_throw = true;
    }
}

fn holds_nothing(game: &Game, player: usize) -> bool {
    let own = &game.brawl.fighters[player];
    own.rigidbody_settings.drag_handlers[Limb::Hip as usize].extra_drag == 0.0 && !own.fighting.has_requested_throw
}

fn tell(game: &Game, has_ever_come: &mut bool, answers: &mut Answers) {
    let mut hides = false;
    for happening in &game.happened {
        match happening {
            Happening::MapIsThere { scene } if *scene != OWN_MAP => answers.say(format_args!("map {scene} is there")),
            Happening::OnScreen(OnScreen::LoadsThenFails { error, .. }) => answers.say(format_args!("fails {error:?}")),
            Happening::OnScreen(OnScreen::PlayersChange) => answers.say("updates the interface"),
            Happening::OffersToSubscribe => answers.say("offers to subscribe"),
            Happening::MapInfoChanges { map } => {
                answers.say("takes the offer back");
                answers.say(format_args!("names {}", in_words(map)));
            }
            Happening::ReadyUp => answers.say("is ready"),
            Happening::MapInfoHides => hides = true,
            Happening::MapComes => *has_ever_come = true,
            _ => {}
        }
    }
    if hides {
        answers.say("hides the name of the map");
    }
    if game.players().into_iter().all(|player| holds_nothing(game, player)) {
        answers.say("disarms the players");
    }
    let manager = &game.manager;
    let [is_loading, in_fight, still_in_menu] = [manager.is_loading, manager.in_fight, manager.still_in_menu].map(yes);
    let time = game.time.manager_time.to_bits();
    let (map, alive) = (in_words(&manager.last_map_number), manager.players_alive.len());
    let fighters: Vec<_> = game.players().into_iter().map(|player| &game.brawl.fighters[player]).collect();
    let dead = list(fighters.iter().map(|own| yes(own.info.is_dead)));
    let first = list(fighters.iter().map(|own| yes(own.health_handler.first_death_flag)));
    answers.say(format_args!("{time:08x} {is_loading} {in_fight} {still_in_menu} {map} {alive} {dead} {first}"));
    let maps = &manager.maps;
    let is_on = *has_ever_come && (maps.has_come || manager.is_loading);
    let [state1, is_animating, is_on] = [maps.animation.state1, maps.animation.is_animating(), is_on].map(yes);
    let (along, count) = (maps.holder.position.z.to_bits(), game.brawl.levels.len() - 1);
    answers.say(format_args!("{along:08x} {state1} {is_animating} {is_on} {count}"));
    let hip = game.brawl.fighters[game.players()[0]].bodies[Limb::Hip as usize];
    let is_held = game.stage.scene.bodies[hip].is_kinematic;
    let [waits, counts, is_held] = [manager.is_wait_text_shown, manager.playing_countdown, is_held].map(yes);
    answers.say(format_args!("{waits} {counts} {is_held} {:08x}", manager.last_applied_scale.to_bits()));
}

#[test]
fn time_players_and_maps_go_from_one_map_to_the_next_as_in_the_game() {
    compare("GameManager.StartMapSequence", |dice, answers| {
        let mut game = prepare(dice);
        let mut has_ever_come = false;
        for trip in 0..3 {
            let frames = dice.of(&[320, 400]);
            answers.say(format_args!("trip {trip}"));
            game.happened.clear();
            let next = next(trip, dice);
            game.start_match(next.clone(), !dice.one_in(3));
            tell(&game, &mut has_ever_come, answers);
            let (fall, who) = (dice.roll(frames), dice.of(&game.players()));
            for index in 0..frames {
                if index == fall && game.is_network_match() {
                    game.forced_die(who);
                }
                let seconds = dice.of(&[1.0, 1.0, 2.0]) / 64.0;
                hold_something(&mut game);
                game.frame(seconds, &Controls::default());
                tell(&game, &mut has_ever_come, answers);
            }
            if next.map_data[0] == UNKNOWN as u8 {
                break;
            }
        }
        if !game.manager.players_alive.is_empty() && dice.chance() {
            game.manager.players_alive.remove(0);
        }
        game.disable_all_players();
        answers.say(list(game.players().into_iter().map(|player| yes(game.brawl.fighters[player].is_active))));
    });
}

#[test]
fn the_text_of_a_failed_connection_takes_one_random_number_a_second_later() {
    const FRAMES_A_SECOND: usize = 64;
    let game = || Game::new(Arc::new(files()), 1).expect("the invented files have a start scene");
    let (mut fails, mut waits) = (game(), game());
    fails.load_screen_then_fail(ConnectionErrorType::SteamNotInit, String::new());
    let mut numbers = |frames: usize| {
        [&mut fails, &mut waits].map(|game| {
            (0..frames).for_each(|_| game.frame(1.0 / FRAMES_A_SECOND as f32, &Controls::default()));
            game.stage.random.between(0.0, 1.0)
        })
    };
    let [failing, waiting] = numbers(FRAMES_A_SECOND / 2);
    assert_eq!(failing.to_bits(), waiting.to_bits());
    let [[failing, _], [_, waiting]] = [numbers(FRAMES_A_SECOND), numbers(0)];
    assert_eq!(failing.to_bits(), waiting.to_bits());
}

#[test]
fn a_saved_level_is_there_at_once_in_its_sizes_and_goes_on_moving_while_the_next_map_loads() {
    const FLOOR: usize = 1;
    const GUN: usize = 2;
    const EDITOR_COLLIDER: usize = 3;
    let mut files = files();
    let mut own_map = GameMap {
        scene: OWN_MAP,
        source: Some(Source::Workshop(KNOWN)),
        built_by_hand: Some(BuiltByHand {
            seeds_from_the_clock: true,
            sizes_after_it_was_made: vec![(FLOOR as u32, [1.0, 2.0, 30.0])],
            goes_at_once: vec![EDITOR_COLLIDER as u32],
            moves_to: [0.0, 0.0, -40.0],
        }),
        ..files.pack.maps[1].clone()
    };
    own_map.tree.nodes[0].position = [0.0; 3];
    own_map.tree.nodes.push(own_map.tree.nodes[FLOOR].clone());
    files.pack.maps.push(own_map);
    let mut game = Game::new(Arc::new(files), 1).expect("the invented files have a start scene");
    let scene_of_the_game = MapWrapper::of_scene(2);
    let saved = MapWrapper { map_type: MapType::CustomOnline as u8, map_data: KNOWN.to_le_bytes().to_vec() };
    let is_held = |game: &Game| {
        let gun = game.brawl.levels[&MAP].added.bodies[GUN].expect("the gun has a body");
        game.stage.scene.bodies[gun].is_kinematic
    };

    game.load_map_courotine(&scene_of_the_game);
    assert!(!game.brawl.levels.contains_key(&MAP), "the engine loads a scene at the start of the next frame");
    game.manager.maps.asked_for = None;
    game.stopped_clock = Some(636_503_616_000_000_123);
    game.load_map_courotine(&saved);
    let map = &game.brawl.levels[&MAP];
    assert_eq!((map.tree.nodes[0].position, map.tree.nodes[FLOOR].scale), ([0.0, 0.0, -40.0], [1.0, 2.0, 30.0]));
    assert_eq!(game.stage.random.state(), UnityRandom::new(636_503_616_000_000_123_i64 as i32).state());

    game.frame(1.0 / 64.0, &Controls::default());
    assert!(!game.brawl.levels[&MAP].is_active(EDITOR_COLLIDER));

    game.manager.last_map_number = saved;
    game.leave_the_map();
    assert!(!is_held(&game), "the game stops what is outside its main scene, where a saved level is not");
    game.manager.last_map_number = scene_of_the_game;
    game.leave_the_map();
    assert!(is_held(&game));
}
