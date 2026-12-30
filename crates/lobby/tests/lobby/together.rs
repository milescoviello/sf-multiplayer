use crate::bench::{Bench, Heard, Player, find, player, settings};
use sf_lobby::Settings;
use sf_protocol::wire::Writer;
use sf_protocol::{MsgType, Packet, channel};

fn arrive(bench: &mut Bench, computer: Player, players: u8) -> Vec<Heard> {
    bench.send(computer.game, Packet::new(MsgType::CLIENT_REQUESTING_ACCEPTING, &[]));
    let request = [&computer.steam_id.to_le_bytes()[..], &[players]].concat();
    bench.send(computer.game, Packet::new(MsgType::CLIENT_REQUESTING_INDEX, &request))
}

fn spawn(bench: &mut Bench, computer: Player, slot: u8) -> Vec<Heard> {
    let spawn = [&[slot][..], &[0; 24]].concat();
    bench.send(computer.game, Packet::new(MsgType::CLIENT_REQUESTING_TO_SPAWN, &spawn))
}

fn two_and_one(settings: Settings) -> Bench {
    let mut bench = Bench::new(settings);
    arrive(&mut bench, player(0), 2);
    (0..2).for_each(|slot| drop(spawn(&mut bench, player(0), slot)));
    bench.join(Player { slot: 2, ..player(2) });
    bench
}

fn round_decided(bench: &mut Bench) -> Option<u8> {
    find(&bench.wait(0.6), MsgType::MAP_CHANGE).map(|change| change.body[0])
}

#[test]
fn two_at_one_computer_get_two_seats_in_one_welcome() {
    let mut bench = Bench::new(settings());
    let heard = arrive(&mut bench, player(0), 2);
    let welcomes: Vec<_> = heard.iter().filter(|heard| heard.kind == MsgType::CLIENT_INIT).collect();
    let own = 1000_u64.to_le_bytes();
    let both = [&[1, 1, 4, 0, 4, 0, 0, 0, 0, 0, 0, 0][..], &own, &own, &[0; 16], &[0; 6]].concat();
    assert_eq!(welcomes.iter().map(|welcome| &welcome.body).collect::<Vec<_>>(), [&both]);
    assert_eq!(bench.lobby.player_count(), 2);

    let welcome = arrive(&mut bench, player(2), 1);
    let init = &find(&welcome, MsgType::CLIENT_INIT).expect("a seat").body;
    let stats = [0; 56];
    let there = [&own[..], &stats, &own, &stats, &1002_u64.to_le_bytes()].concat();
    assert_eq!((init[1], &init[12..12 + there.len()]), (2, &there[..]));
}

#[test]
fn each_of_them_spawns_and_moves_on_the_channel_of_its_slot() {
    let mut bench = Bench::new(settings());
    bench.join(player(0));
    let heard = arrive(&mut bench, player(1), 2);
    let joined = |to: Player| -> Vec<u8> {
        let joined = heard.iter().filter(|heard| (heard.to, heard.kind) == (to.game, MsgType::CLIENT_JOINED));
        joined.map(|heard| heard.body[0]).collect()
    };
    assert_eq!((joined(player(0)), joined(player(1))), (vec![1, 2], vec![2]), "their own computer hears of the second");
    for slot in [1, 2] {
        let heard = spawn(&mut bench, player(1), slot);
        let told: Vec<_> = heard.iter().filter(|heard| heard.to == player(0).game).collect();
        let told: Vec<_> = told.into_iter().map(|heard| (heard.kind, heard.body[0], heard.steam_id)).collect();
        assert_eq!(told, [(MsgType::CLIENT_SPAWNED, slot, 1001)]);
        let update = Packet::new(MsgType::PLAYER_UPDATE, &[0; 12]).on(channel::player_update(slot));
        let relayed = bench.send(player(1).game, update);
        assert_eq!(relayed.iter().map(|heard| heard.to).collect::<Vec<_>>(), [player(0).game]);
    }
    let of_another = Packet::new(MsgType::PLAYER_UPDATE, &[0; 12]).on(channel::player_update(0));
    assert_eq!(bench.send(player(1).game, of_another), []);
}

#[test]
fn two_who_come_to_one_in_a_round_wait_for_the_next() {
    let mut bench = Bench::new(settings());
    bench.join(player(0));
    bench.join(player(1));
    bench.dies(player(1));
    bench.fight(&[player(0), player(1)]);
    bench.send(player(1).game, Packet::new(MsgType::CLIENT_LEFT, &[]));
    bench.wait(0.6);
    bench.fight(&[player(0)]);
    arrive(&mut bench, player(1), 2);
    for slot in [1, 2] {
        let heard = spawn(&mut bench, player(1), slot);
        assert_eq!(find(&heard, MsgType::CLIENT_SPAWNED).expect("a body").body[25], 1, "{slot} spawns dead");
    }
}

#[test]
fn one_message_readies_both_and_each_of_them_dies_alone() {
    let mut bench = two_and_one(settings());
    let falls = |bench: &mut Bench, computer: Player, slot: u8| {
        let packet = Packet::new(MsgType::PLAYER_FALL_OUT, &[1]);
        bench.send(computer.game, packet.on(channel::player_event(slot)))
    };
    falls(&mut bench, player(0), 0);
    let heard = falls(&mut bench, player(2), 2);
    let change = find(&heard, MsgType::MAP_CHANGE).expect("one of three is left");
    let mut ready = Writer::default();
    ready.u8(2).u8(0).u8(1).bytes(&change.body[2..6]).bytes(&change.body[6..10]);
    bench.wait(7.0);
    let ready = bench.send(player(0).game, Packet::new(MsgType::CLIENT_READY_UP, &ready.finish()));
    assert_eq!(find(&ready, MsgType::MAP_CHANGE), None, "the scene behind two slots is read");
    bench.send(player(2).game, Packet::new(MsgType::CLIENT_READY_UP, &[1, 2]));
    assert!(find(&bench.wait(0.1), MsgType::START_MATCH).is_some());

    falls(&mut bench, player(0), 1);
    assert_eq!(round_decided(&mut bench), None);
    falls(&mut bench, player(2), 2);
    assert_eq!(round_decided(&mut bench), Some(0));
}

#[test]
fn both_hit_and_throw_for_themselves() {
    let mut bench = two_and_one(settings());
    let hit = |attacker: u8, victim: u8| {
        let body = [&[attacker][..], &20_f32.to_le_bytes()].concat();
        (body, channel::player_event(victim))
    };
    for (attacker, victim, is_taken) in [(0, 2, true), (1, 2, true), (0, 1, true), (2, 2, false)] {
        let (body, on) = hit(attacker, victim);
        let heard = bench.send(player(0).game, Packet::new(MsgType::PLAYER_TOOK_DAMAGE, &body).on(on));
        assert_eq!(find(&heard, MsgType::PLAYER_TOOK_DAMAGE).is_some(), is_taken, "{attacker} hits {victim}");
    }
    let throw = |bench: &mut Bench, slot: u8| {
        let packet = Packet::new(MsgType::REQUESTING_WEAPON_THROW, &[0; 12]).on(channel::player_event(slot));
        let heard = bench.send(player(0).game, packet);
        find(&heard, MsgType::WEAPON_THROWN).map(|thrown| thrown.channel)
    };
    let thrown = [0, 1, 1].map(|slot| throw(&mut bench, slot));
    assert_eq!(thrown, [Some(channel::player_event(0)), Some(channel::player_event(1)), None]);
}

#[test]
fn they_leave_together_and_too_many_are_refused() {
    let mut bench = two_and_one(settings());
    let refused = arrive(&mut bench, player(3), 2);
    assert_eq!(find(&refused, MsgType::CLIENT_INIT).expect("the game refusal").body, [0]);
    assert_eq!(bench.lobby.player_count(), 3);
    let left = bench.send(player(0).game, Packet::new(MsgType::CLIENT_LEFT, &[]));
    let left: Vec<_> = left.iter().filter(|heard| heard.kind == MsgType::PLAYER_LEFT).collect();
    let mut slots: Vec<u8> = left.iter().map(|heard| heard.body[0]).collect();
    slots.dedup();
    assert_eq!((slots, bench.lobby.player_count()), (vec![1, 0], 1));

    let mut duel = Bench::new(Settings { players: 2, spectators: 2, ..settings() });
    duel.join(player(0));
    let refused = arrive(&mut duel, player(1), 2);
    assert_eq!(find(&refused, MsgType::CLIENT_INIT).expect("the game refusal").body, [0], "nobody watches in pairs");
}

#[test]
fn a_seat_is_announced_once_however_often_it_is_asked_for() {
    let mut bench = Bench::new(settings());
    bench.join(player(0));
    let announced = |heard: &[Heard]| {
        let joined = heard.iter().filter(|heard| (heard.to, heard.kind) == (player(0).game, MsgType::CLIENT_JOINED));
        joined.map(|heard| heard.body[0]).collect::<Vec<_>>()
    };
    assert_eq!(announced(&arrive(&mut bench, player(1), 1)), [1]);
    spawn(&mut bench, player(1), 1);
    let again = arrive(&mut bench, player(1), 1);
    assert_eq!((announced(&again), find(&again, MsgType::CLIENT_INIT).is_some()), (vec![], true));
    assert_eq!(announced(&arrive(&mut bench, player(1), 2)), [2]);
    let elsewhere = Player { game: player(3).game, plugin: player(3).plugin, ..player(1) };
    assert_eq!(announced(&arrive(&mut bench, elsewhere, 2)), [1, 2]);
}

#[test]
fn who_comes_back_with_fewer_players_gives_the_other_seats_up() {
    let mut bench = two_and_one(settings());
    let heard = arrive(&mut bench, player(0), 1);
    assert_eq!(find(&heard, MsgType::CLIENT_INIT).expect("the same seat").body[1], 0);
    assert_eq!(find(&heard, MsgType::PLAYER_LEFT).expect("a goodbye").body[0], 1);
    assert_eq!(bench.lobby.player_count(), 2);
}
