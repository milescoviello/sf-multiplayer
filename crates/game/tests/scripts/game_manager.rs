use std::sync::Arc;

use sf_characters::START;
use sf_game::invented::{EDGE, files};
use sf_game::{Controls, Device, Game, MapWrapper, WeaponsSpawn};
use sf_maps::WeaponTiers;

use crate::dice::Dice;
use crate::level_selection::{in_words, start};
use crate::{compare, list, yes};

const DEVICES: [Device; 4] = [Device::Keyboard, Device::Gamepad(0), Device::Gamepad(1), Device::Gamepad(2)];

fn game() -> Game {
    Game::new(Arc::new(files()), 1).expect("the invented files have a start scene")
}

fn gun(dice: &mut Dice) -> String {
    let kind = dice.of(&["Gun", "Gun", "gun", "Gun ", ""]);
    let number = dice.roll(12);
    format!("{kind}{number}{}", dice.of(&["", "", "(Clone)", " "]))
}

#[test]
fn a_gun_is_found_as_the_game_finds_it() {
    compare("GameManager.FindWeaponByIndex", |dice, answers| {
        start(dice);
        let mut guns = |name: &str| {
            let guns = dice.some(0, 6, |dice, _| gun(dice));
            answers.say(format_args!("{name} {}", list(&guns)));
            guns
        };
        let tiers = WeaponTiers {
            weapons: guns("weapons"),
            weapons_t2: guns("weaponsT2"),
            weapons_t3: guns("weaponsT3"),
            special_tier: guns("weaponSpeciaTier"),
        };
        for _ in 0..8 {
            let found = tiers.find_weapon_by_index(dice.roll(12) as i32);
            answers.ask("FindWeaponByIndex", found.map(str::to_owned));
            answers.ask("FindWeaponIdByName", Some(tiers.find_weapon_id_by_name(&gun(dice)).to_string()));
            let found = tiers.get_weapon_with_index_and_over_flow(dice.roll(16) as u8);
            answers.ask("GetWeaponWithIndexAndOverFlow", found.map(str::to_owned));
        }
    });
}

#[test]
fn players_go_and_their_devices_stay_as_in_the_game() {
    compare("GameManager.KillAllPlayers", |dice, answers| {
        start(dice);
        let devices = &DEVICES[..=dice.roll(4) as usize];
        let mut game = game();
        game.frame(1.0 / 60.0, &Controls { pressed: devices.to_vec(), inputs: vec![] });
        let players: Vec<usize> = game.controller_handler.players.iter().map(|player| player.fighter).collect();
        for player in &players {
            game.brawl.fighters[*player].controller.has_control = !dice.one_in(4);
        }
        let number_of = |device: &Option<Device>| DEVICES.iter().position(|own| Some(*own) == *device);
        let number_of = |device: &Option<Device>| number_of(device).map_or(-1, |place| place as i32);
        for _ in 0..12 {
            let is_there = |player: &&usize| game.controller_handler.player(**player).is_some();
            let some: Vec<usize> = players.iter().filter(is_there).filter(|_| dice.chance()).copied().collect();
            match dice.roll(6) {
                0 => game.save_devices_for_next_game(&some),
                1 => answers.say(format_args!("killed {}", game.kill_all_players())),
                2 => game.count_as_alive_who_plays_here(&some),
                3 | 4 if game.manager.saved_devices_for_network.len() > 1 => {
                    let device = game.manager.get_next_saved_device_for_network();
                    answers.say(format_args!("device {}", number_of(&device)));
                }
                3 | 4 => {}
                _ => answers.ask("GetPlayersAlive", Some(game.get_players_alive().to_string())),
            }
            let place = |player: &usize| players.iter().position(|own| own == player).expect("a known player");
            let alive = list(game.manager.players_alive.iter().map(place));
            let saved = list(game.manager.saved_devices_for_network.iter().map(number_of));
            answers.say(format_args!("{alive} {saved}"));
        }
    });
}

#[test]
fn the_clocks_of_a_match_go_as_in_the_game() {
    compare("GameManager.Update", |dice, answers| {
        start(dice);
        let mut game = game();
        game.manager.seconds_before_suddendeath = dice.of(&[0.0, 25.0]);
        game.options.weapons_spawn = WeaponsSpawn::NEVER;
        game.options.bots = dice.roll(11) as i32;
        for _ in 0..60 {
            game.manager.in_fight = !dice.one_in(15);
            game.manager.still_in_menu = dice.one_in(40);
            game.frame(dice.of(&[1.0 / 60.0, 0.1, 0.33, 1.7]), &Controls::default());
            answers.ask("Update", Some("nothing".into()));
            let [match_time, counter] = [game.manager.match_time, game.manager.random_weapon_counter].map(f32::to_bits);
            answers.say(format_args!("{match_time:08x} {} {counter:08x}", game.hoard_handler.specific_number));
        }
    });
}

#[test]
fn only_the_first_scene_is_the_lobby() {
    compare("GameManager.IsInLobby", |dice, answers| {
        start(dice);
        let mut game = game();
        let map_type = dice.roll(3) as u8;
        let map_data = dice.roll(3).to_le_bytes().to_vec();
        game.manager.last_map_number = MapWrapper { map_type, map_data };
        answers.say(in_words(&game.manager.last_map_number));
        answers.ask("IsInLobby", Some(yes(game.is_in_lobby()).into()));
    });
}

#[test]
fn a_large_map_moves_the_camera_and_the_edge_as_in_the_game() {
    fn some(dice: &mut Dice, parts: f32) -> f32 {
        (1 + dice.roll(40)) as f32 / parts
    }
    compare("GameManager.OnMapSizeChanged", |dice, answers| {
        start(dice);
        let mut game = game();
        let _sides_of_the_canvas_and_two_backgrounds: [f32; 9] = std::array::from_fn(|_| some(dice, 1.0));
        for _ in 0..6 {
            let sizes = [10.0, some(dice, 3.0), some(dice, 0.7)];
            game.on_map_size_changed(dice.of(&sizes));
            answers.ask("OnMapSizeChanged", Some("nothing".into()));
            let [scale, size] = [game.manager.last_applied_scale, game.camera.map_size()].map(f32::to_bits);
            let edge = game.brawl.levels[&START].tree.nodes[EDGE as usize].scale;
            let edge = list(edge.map(|side| format!("{:08x}", side.to_bits())));
            answers.say(format_args!("{scale:08x} {size:08x} {edge}"));
        }
    });
}
