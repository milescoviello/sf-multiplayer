use std::fmt::Write;

use sf_protocol::p2p::{OutgoingPacket, SendMethod};
use sf_protocol::{MsgType, SteamId};

mod joining;
mod lobbies;
mod manager;
mod packets;
mod peers;
mod players;
mod things;

const FIRST_USER: u64 = 0x0110_0001_ffff_ff00;

pub fn user(name: &str) -> SteamId {
    if name == "-" { SteamId::UNASSIGNED } else { SteamId(FIRST_USER + u64::from(name.as_bytes()[0])) }
}

pub fn name(user: SteamId) -> String {
    match user.0.checked_sub(FIRST_USER).and_then(|letter| u8::try_from(letter).ok()) {
        Some(letter) => char::from(letter).into(),
        None if user == SteamId::UNASSIGNED => "-".into(),
        None => user.0.to_string(),
    }
}

pub fn bytes(text: &str) -> Vec<u8> {
    let digits = &text[1..];
    (0..digits.len()).step_by(2).map(|at| u8::from_str_radix(&digits[at..at + 2], 16).expect("a byte")).collect()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold("x".into(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("room for a byte");
        text
    })
}

pub fn number<T: std::str::FromStr>(text: &str) -> T {
    text.parse().ok().unwrap_or_else(|| panic!("{text} is no number"))
}

pub fn yes(own: bool) -> &'static str {
    if own { "True" } else { "False" }
}

pub fn title(kind: MsgType) -> String {
    kind.name().split('_').flat_map(|word| [word[..1].to_owned(), word[1..].to_lowercase()]).collect()
}

pub fn kind(title: &str) -> MsgType {
    (0..=u8::MAX).map(MsgType).find(|own| self::title(*own) == title).unwrap_or_else(|| panic!("no message {title}"))
}

pub fn method(text: &str) -> SendMethod {
    let all = [SendMethod::Unreliable, SendMethod::UnreliableNoDelay, SendMethod::Reliable];
    all.into_iter().find(|own| format!("{own:?}") == text).expect("a way to send")
}

pub fn packet(OutgoingPacket { remote, channel, method, bytes }: OutgoingPacket) -> String {
    let time = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let (to, kind, body) = (name(SteamId(remote)), title(MsgType(bytes[4])), hex(&bytes[5..]));
    format!("to {to} {kind} {body} at {time} {method:?} on {channel}")
}

fn compare(recorded: &str, play: impl Fn(&str) -> String) {
    let mut wrong = String::new();
    for row in recorded.lines() {
        let [name, steps, answers] = row.split('\t').collect::<Vec<_>>()[..] else { panic!("three cells: {row}") };
        let own = play(steps);
        if own != answers {
            writeln!(wrong, "{name}: {steps}\n  game {answers}\n  ours {own}").expect("room for a line");
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn the_manager_does_and_sends_what_the_game_does() {
    compare(include_str!("manager.tsv"), |steps| manager::Match::new().play(steps));
}

#[test]
fn clients_pings_and_packets_are_those_of_the_game() {
    compare(include_str!("packets.tsv"), |steps| packets::Packets::new().play(steps));
}

#[test]
fn lobbies_are_found_and_packets_read_as_in_the_game() {
    compare(include_str!("lobbies.tsv"), |steps| manager::Match::new().play(steps));
}

#[test]
fn players_send_and_hear_as_in_the_game() {
    compare(include_str!("players.tsv"), |steps| manager::Match::new().play(steps));
}

#[test]
fn what_the_host_moves_goes_as_in_the_game() {
    compare(include_str!("things.tsv"), |steps| manager::Match::new().play(steps));
}

#[test]
fn broken_messages_stop_what_they_stop_in_the_game() {
    compare(include_str!("broken.tsv"), |steps| manager::Match::new().play(steps));
}

#[test]
fn joining_hosting_and_leaving_go_as_in_the_game() {
    compare(include_str!("joining.tsv"), |steps| manager::Match::new().play(steps));
}

#[test]
fn sockets_go_as_in_the_game() {
    compare(include_str!("sockets.tsv"), |steps| manager::Match::on_sockets().play(steps));
}

#[test]
fn servers_clients_and_datagrams_meet_as_in_the_game() {
    compare(include_str!("peers.tsv"), |steps| manager::Match::new().play(steps));
}

#[test]
fn players_weapons_and_objects_arrive_as_in_the_game() {
    compare(include_str!("spawning.tsv"), |steps| manager::Match::new().play(steps));
}
