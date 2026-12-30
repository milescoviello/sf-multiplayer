use crate::bench::{Bench, chat, find, player, settings};
use sf_lobby::Settings;
use sf_protocol::wire::Writer;
use sf_protocol::{MsgType, Packet, channel};

fn hello(steam_id: u64, token: &[u8]) -> Vec<u8> {
    [&steam_id.to_le_bytes()[..], token].concat()
}

#[test]
fn joining_seats_introduces_and_welcomes_a_player() {
    let mut bench = Bench::new(settings());
    let (first, second) = (player(0), player(1));
    let heard = bench.join(first);
    let init = &find(&heard, MsgType::CLIENT_INIT).expect("a seat").body;
    let alone = [&[1, 0, 4, 0, 4, 0, 0, 0, 0, 0, 0, 0][..], &1000_u64.to_le_bytes(), &[0; 24], &[0, 0, 0, 0, 0, 0]];
    assert_eq!(*init, alone.concat());
    assert_eq!(chat(&heard), ["Welcome to lobby MAIN. Type /help for commands."]);

    let heard = bench.join(second);
    let init = &find(&heard, MsgType::CLIENT_INIT).expect("a seat").body;
    assert_eq!((init[1], &init[12..20], &init[20..76]), (1, &1000_u64.to_le_bytes()[..], &[0; 56][..]));
    let kinds: Vec<_> = heard.iter().filter(|heard| heard.to == first.game).map(|heard| heard.kind).collect();
    assert_eq!(kinds, [MsgType::CLIENT_JOINED, MsgType::CLIENT_SPAWNED], "the join comes before the spawn");
    assert_eq!(bench.lobby.player_count(), 2);
}

#[test]
fn a_full_lobby_and_strangers_get_nothing() {
    let mut bench = Bench::new(Settings { players: 1, spectators: 1, ..settings() });
    bench.join(player(0));
    assert_eq!(bench.says(player(3), "/start"), []);
    let heard = bench.join(player(1));
    assert!(chat(&heard).is_empty(), "a spectator is told by banner");
    assert_eq!(find(&heard, MsgType::CLIENT_SPAWNED), None);
    assert!(find(&heard, MsgType::ANNOUNCE).unwrap().text().starts_with("You're spectating"));
    assert_eq!(find(&bench.join(player(2)), MsgType::CLIENT_INIT), None);
    assert_eq!(bench.lobby.player_count(), 1);
}

#[test]
fn a_request_beyond_the_four_game_slots_gets_the_game_refusal() {
    let mut bench = Bench::new(settings());
    for number in 0..4 {
        bench.join(player(number));
    }
    let heard = bench.join(player(4));
    let refusal = find(&heard, MsgType::CLIENT_INIT).expect("the game refusal");
    assert_eq!(refusal.body, [0]);
}

#[test]
fn a_client_that_only_watches_leaves_the_player_seats_free() {
    let watch = |bench: &mut Bench, number: u8| {
        let watcher = player(number);
        bench.send(watcher.game, Packet::new(MsgType::CLIENT_REQUESTING_ACCEPTING, &[]));
        let request = [&watcher.steam_id.to_le_bytes()[..], &[1, 1]].concat();
        bench.send(watcher.game, Packet::new(MsgType::CLIENT_REQUESTING_INDEX, &request))
    };
    let mut bench = Bench::new(Settings { players: 2, spectators: 1, ..settings() });
    let heard = watch(&mut bench, 0);
    assert_eq!(find(&heard, MsgType::CLIENT_INIT).expect("a seat").body[1], 2);
    assert_eq!(bench.lobby.player_count(), 0);

    let refused = watch(&mut bench, 1);
    assert_eq!(find(&refused, MsgType::CLIENT_INIT), None);
    assert!(find(&refused, MsgType::ANNOUNCE).expect("a reason").text().contains("no free seat"));

    let heard = bench.join(player(1));
    assert_eq!(find(&heard, MsgType::CLIENT_INIT).expect("a seat").body[1], 0, "the refused one can still play");
}

#[test]
fn a_session_follows_its_token_to_a_new_address() {
    let mut bench = Bench::new(settings());
    let (first, second) = (player(0), player(1));
    let token = find(&bench.join(first), MsgType::SESSION_TOKEN).expect("a token").body.clone();
    bench.join(second);
    let moved = "198.51.100.7:4000".parse().unwrap();
    assert_eq!(bench.send(moved, Packet::new(MsgType::GAME_HELLO, &hello(first.steam_id, &token))), []);
    let update = Packet::new(MsgType::PLAYER_UPDATE, &[0; 12]).on(channel::player_update(0));
    let heard = bench.send(moved, update);
    assert_eq!(heard.iter().map(|heard| (heard.to, heard.steam_id)).collect::<Vec<_>>(), [(second.game, 1000)]);
    assert_eq!(bench.send(first.game, update), [], "the old address is nobody now");

    let unknown = bench.send(first.game, Packet::new(MsgType::GAME_HELLO, &hello(1, &[1, 2, 3, 4])));
    assert_eq!(unknown.iter().map(|heard| heard.kind).collect::<Vec<_>>(), [MsgType::SESSION_UNKNOWN]);
    assert_eq!(bench.send(first.game, Packet::new(MsgType::GAME_HELLO, &hello(1, &[1, 2, 3, 4]))), []);
}

#[test]
fn asking_for_the_seat_again_is_not_another_join() {
    let mut bench = Bench::new(settings());
    bench.join(player(0));
    bench.join(player(0));
    assert_eq!(bench.lobby.take_log().iter().filter(|line| line.contains("joined")).count(), 1);
}

#[test]
fn coming_back_takes_the_same_seat() {
    let mut bench = Bench::new(settings());
    bench.join(player(0));
    bench.join(player(1));
    let back = crate::bench::Player { game: "203.0.113.1:7000".parse().unwrap(), ..player(0) };
    let heard = bench.join(back);
    assert_eq!(find(&heard, MsgType::CLIENT_INIT).unwrap().body[1], 0);
    assert_eq!(bench.lobby.player_count(), 2);
}

#[test]
fn a_silent_player_is_dropped_and_the_others_are_told() {
    let mut bench = Bench::new(settings());
    bench.join(player(0));
    bench.join(player(1));
    let mut left = Vec::new();
    for _ in 0..8 {
        bench.input(player(0));
        left.extend(bench.wait(5.0));
    }
    let left = find(&left, MsgType::PLAYER_LEFT).expect("a goodbye");
    assert_eq!((left.to, left.body[0]), (player(0).plugin, 1));
    assert_eq!(bench.lobby.player_count(), 1);
}

#[test]
fn only_the_owner_moves_a_body_or_drives_a_slot() {
    let mut bench = Bench::new(settings());
    bench.join(player(0));
    bench.join(player(1));
    let other_body = Packet::new(MsgType::PLAYER_UPDATE, &[0; 12]).on(channel::player_update(0));
    assert_eq!(bench.send(player(1).game, other_body), []);
    let thief = crate::bench::Player { plugin: player(1).plugin, ..player(0) };
    bench.input(thief);
    let left = bench.send(player(1).game, Packet::new(MsgType::CLIENT_LEFT, &[]));
    assert_eq!(find(&left, MsgType::PLAYER_LEFT).unwrap().to, player(0).plugin, "the snapshot address wasn't taken");
}

#[test]
fn an_outdated_client_is_warned_and_removed_from_comp_only() {
    for comp in [None, Some(sf_lobby::Comp::default())] {
        let is_comp = comp.is_some();
        let mut bench = Bench::new(Settings { comp, players: 2, ..settings() });
        bench.join(player(0));
        let mut body = Writer::default();
        body.u64(1000).u8(5).bytes(b"0.6.9");
        bench.send(player(0).plugin, Packet::new(MsgType::CLIENT_VERSION, &body.finish()));
        let heard = bench.wait(1.0);
        assert!(chat(&heard)[0].contains("0.6.9; this server needs 0.7.0"));
        assert_eq!(find(&bench.wait(8.0), MsgType::KICK_PLAYER).is_some(), is_comp);
    }
}
