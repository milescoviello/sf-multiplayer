use sf_game::{
    ConnectedClientData, MultiplayerManager, NonStaticOptions, OptionsHolder, Preferences, Resolution,
    target_frame_rate,
};
use sf_protocol::SteamId;

use crate::dice::Dice;
use crate::level_selection::start;
use crate::{Answers, compare, hex, yes};

const NAMES: [&str; 18] = [
    "Master",
    "SFX",
    "Shake",
    "Music",
    "Bots",
    "Auto Pickup",
    "Chat",
    "Ping",
    "Maps",
    "weaponSpawns",
    "AA",
    "Vsync",
    "Show Wins",
    "Resolution",
    "Fullscreen",
    "Framerate",
    "HP",
    "Regen",
];
const FIRST_USER: u64 = 0x0110_0001_ffff_ff00;
const LOBBY: SteamId = SteamId(0x0184_0000_0000_0077);

fn user(name: u8) -> SteamId {
    SteamId(FIRST_USER + u64::from(name))
}

fn host_or_guest(hosts: bool) -> MultiplayerManager {
    let mut manager = MultiplayerManager::default();
    (manager.steam.own, manager.steam.lobby_owner) = (user(b'a'), user(if hosts { b'a' } else { b'b' }));
    manager.steam.server_real_time = 7;
    manager.matchmaking_handler.lobby = LOBBY;
    manager.connected_clients = vec![Some(ConnectedClientData::new(user(b'b')))];
    manager
}

fn tell(answers: &mut Answers, own: &OptionsHolder, preferences: &Preferences) {
    let OptionsHolder { master_volume, sfx_volume, music_volume, shake, bots, pickup, chat, ping, maps, .. } = own;
    answers.say(format_args!("{master_volume} {sfx_volume} {music_volume} {shake} {bots}"));
    answers.say(format_args!("{pickup} {chat} {ping} {maps} {}", own.weapons_spawn.0));
    let OptionsHolder { aa, vsync, show_wins, resolution_index, fullscreen, framerate, .. } = own;
    answers.say(format_args!("{aa} {vsync} {show_wins} {resolution_index} {fullscreen} {framerate}"));
    let has_chosen = preferences.get("HasChangedLevelPref").copied().unwrap_or(0);
    answers.say(format_args!("{} {} {has_chosen}", own.hp, own.regen));
}

fn shown(NonStaticOptions { vsync_count, target_frame_rate, resolution, fullscreen, .. }: &NonStaticOptions) -> String {
    let rate = target_frame_rate.map_or("nothing".into(), |rate| format!("rate {rate}"));
    let full = if *fullscreen { " full" } else { "" };
    format!("vsync {vsync_count} {rate} {}x{}{full}", resolution.width, resolution.height)
}

fn resolution(dice: &mut Dice) -> Resolution {
    let width = dice.of(&[800, 1280, 1920, 2560]);
    let height = dice.of(&[600, 720, 1080, 1200]);
    Resolution { width, height, refresh_rate: dice.of(&[60, 144]) }
}

#[test]
fn the_options_mean_what_they_mean_in_the_game() {
    compare("OptionsHolder", |dice, answers| {
        start(dice);
        let (online, hosts) = (dice.chance(), dice.chance());
        let mut manager = host_or_guest(hosts);
        let (mut own, mut preferences) = (OptionsHolder::default(), Preferences::new());
        (own.master_volume, own.sfx_volume, own.music_volume, own.shake) = (0, 0, 0, 0);
        (own.bots, own.hp) = (0, 0);
        for _ in 0..4 {
            for name in NAMES {
                if dice.one_in(3) {
                    preferences.insert(name.into(), dice.roll(14) as i32 - 1);
                }
            }
            let resolutions = dice.some(1, 12, |dice, _| resolution(dice));
            let mut network = online.then_some(&mut manager);
            let applied =
                own.check_options(&mut preferences, &resolutions, &mut network).expect("there is a resolution");
            for packet in std::mem::take(&mut manager.packet_handler.outbox) {
                let to = char::from((packet.remote - FIRST_USER) as u8);
                let body = hex(&packet.bytes[5..]);
                answers
                    .say(format_args!("to {to} OptionsChanged {body} at 7 {:?} on {}", packet.method, packet.channel));
            }
            answers.say(format_args!("{} {}", shown(&applied), yes(applied.antialiasing)));
            tell(answers, &own, &preferences);
            if dice.one_in(3) {
                let data = dice.some(4, 4, |dice, _| dice.roll(9) as u8);
                own.network_options_changed(&data).expect("four bytes");
            } else if dice.chance() {
                own.default_settings();
            } else {
                own.network_map_changed(dice.roll(5) as u8);
            }
            tell(answers, &own, &preferences);
            answers.say(hex(&own.get_options_data(&preferences)));
        }
    });
}

#[test]
fn the_frame_rate_is_set_from_the_start() {
    compare("SetTargetFrameRate", |dice, told| {
        dice.roll(1_000_000);
        let is_chosen = !dice.one_in(4);
        let framerate = if is_chosen { dice.roll(9) as i32 - 1 } else { 0 };
        told.say(target_frame_rate(framerate).map_or("none".into(), |rate| format!("rate {rate}")));
    });
}
