use crate::bench::{Bench, Heard, chat, files, find, player, settings};
use sf_lobby::{Comp, Settings};
use sf_maps::{GameMap, Source};
use sf_protocol::{MsgType, Packet, channel};

fn comp(comp: Comp) -> Settings {
    Settings { code: "COMP".into(), players: 2, comp: Some(comp), ..settings() }
}

fn map_change(heard: &[Heard]) -> (u8, u32) {
    let body = &find(heard, MsgType::MAP_CHANGE).expect("a map change").body;
    (body[0], u32::from_le_bytes(body[2..6].try_into().unwrap()))
}

fn map_change_round(heard: &[Heard]) -> u32 {
    let body = &find(heard, MsgType::MAP_CHANGE).expect("a map change").body;
    u32::from_le_bytes(body[6..10].try_into().unwrap())
}

fn in_a_fight(settings: Settings) -> Bench {
    let mut bench = Bench::new(settings);
    bench.join(player(0));
    bench.join(player(1));
    bench.dies(player(1));
    bench.fight(&[player(0), player(1)]);
    bench
}

#[test]
fn the_last_one_standing_starts_the_match_and_wins_the_round() {
    let mut bench = Bench::new(settings());
    bench.join(player(0));
    assert_eq!(find(&bench.dies(player(0)), MsgType::MAP_CHANGE), None, "one player can't start a match");
    bench.join(player(1));
    let heard = bench.dies(player(1));
    assert_eq!(map_change(&heard).0, 255);
    let late_packet = bench.dies(player(1));
    assert_eq!(late_packet.len(), 1, "only relayed: the next round hasn't started");
    bench.fight(&[player(0), player(1)]);
    bench.dies(player(0));
    let (winner, _) = map_change(&bench.wait(0.6));
    assert_eq!(winner, 1);
    let log = bench.lobby.take_log();
    assert!(log[0].starts_with("Yellow joined as a player") && log.last().unwrap().starts_with("Blue won, next map "));
}

#[test]
fn a_slow_loader_delays_the_start_only_so_long() {
    let mut bench = in_a_fight(settings());
    bench.dies(player(0));
    let mut heard = bench.wait(3.0);
    heard.extend(bench.ready(player(0)));
    heard.extend(bench.wait(3.0));
    assert_eq!(find(&heard, MsgType::START_MATCH), None);
    assert!(find(&bench.wait(2.0), MsgType::START_MATCH).is_some());
    let late = bench.ready(player(1));
    assert_eq!(
        late.iter().map(|heard| (heard.to, heard.kind)).collect::<Vec<_>>(),
        [(player(1).game, MsgType::START_MATCH)]
    );
}

#[test]
fn a_newcomer_loads_the_running_map_and_waits_when_two_are_fighting() {
    let mut bench = in_a_fight(settings());
    let heard = bench.join(player(2));
    let init = &find(&heard, MsgType::CLIENT_INIT).unwrap().body;
    assert!([6, 7, 104].contains(&init[8]));
    assert_eq!(find(&heard, MsgType::CLIENT_SPAWNED).unwrap().body[25], 1, "spawns dead");
    bench.dies(player(0));
    assert_eq!(map_change(&bench.wait(0.6)).0, 1);
}

#[test]
fn a_map_of_the_workshop_is_named_as_the_game_names_it() {
    const ITEM: u64 = 5_000_000_042;
    let mut files = files();
    files.pack.maps.push(GameMap {
        scene: 1_000_000,
        name: format!("Workshop {ITEM}"),
        source: Some(Source::Workshop(ITEM)),
        ..GameMap::default()
    });
    let mut bench = Bench::with(Settings { maps: vec![format!("workshop {ITEM}")], ..settings() }, files);
    let item = ITEM.to_le_bytes();
    let heard = bench.join(player(0));
    assert_eq!(find(&heard, MsgType::WORKSHOP_MAPS_LOADED).unwrap().body, [&[1, 0], &item[..]].concat());
    bench.join(player(1));
    let change = find(&bench.dies(player(0)), MsgType::MAP_CHANGE).expect("a map change").body.clone();
    assert_eq!(change[..10], [&[255, 2], &item[..]].concat());
    let (scene, round) = change[2..].split_at(4);
    let round = u32::from_le_bytes(round[4..].try_into().unwrap());
    for number in [0, 1] {
        let heard = bench.ready_round(player(number), u32::from_le_bytes(scene.try_into().unwrap()), round);
        assert_eq!(find(&heard, MsgType::MAP_CHANGE), None, "they have it");
    }
    assert!(find(&bench.wait(7.0), MsgType::START_MATCH).is_some());
    let init = find(&bench.join(player(2)), MsgType::CLIENT_INIT).unwrap().body.clone();
    assert_eq!(init[3..16], [&[2, 8, 0, 0, 0], &item[..]].concat());
}

#[test]
fn a_trade_goes_to_the_later_death_once_ping_is_taken_out() {
    let mut bench = Bench::new(settings());
    bench.join(player(0));
    bench.join(player(1));
    bench.answers_pings_after(player(0), 0.3);
    bench.dies(player(1));
    bench.fight(&[player(0), player(1)]);
    bench.dies(player(1));
    bench.now += 0.1;
    bench.dies(player(0));
    assert_eq!(map_change(&bench.wait(0.6)).0, 1, "150 ms of delay hid that player 0 died first");
}

#[test]
fn comp_counts_points_sets_and_the_match() {
    let mut bench = in_a_fight(comp(Comp { first_to: 1, sets: 2, equalize_ping: false, ..Comp::default() }));
    bench.dies(player(1));
    let heard = bench.wait(0.6);
    assert_eq!(chat(&heard)[0], "Yellow wins set 1! Set 1/2 (first to 1): Yellow 1 - Blue 0");
    bench.fight(&[player(0), player(1)]);
    bench.dies(player(1));
    let heard = bench.wait(0.6);
    let summary = "Yellow wins the match! Yellow: 2 set(s), 2 round(s). New match starting.";
    assert!(chat(&heard).contains(&summary), "{:?}", chat(&heard));
    assert!(chat(&bench.says(player(1), "/score"))[0].starts_with("Set 1/2 (first to 1): Yellow 0 - Blue 0"));
}

#[test]
fn comp_replays_the_round_when_someone_leaves_and_takes_points_back() {
    let mut bench = in_a_fight(comp(Comp::default()));
    bench.dies(player(1));
    let (_, scene) = map_change(&bench.wait(0.6));
    assert!(chat(&bench.says(player(1), "/discount"))[0].starts_with("Last round discounted (Yellow -1, by Blue)."));
    bench.fight(&[player(0), player(1)]);
    bench.send(player(1).game, Packet::new(MsgType::CLIENT_LEFT, &[]));
    assert_eq!(map_change(&bench.wait(0.6)), (255, scene), "no point, same map");
    bench.ready(player(0));
    assert_eq!(find(&bench.wait(20.0), MsgType::START_MATCH), None, "it waits for the opponent");
    bench.join(player(1));
    bench.ready(player(1));
    let heard = bench.wait(0.2);
    assert_eq!(map_change(&heard), (255, scene), "restarted so both get a spawn");
}

#[test]
fn comp_swaps_sides_every_round_and_locks_match_commands() {
    let mut bench = Bench::new(comp(Comp::default()));
    bench.join(player(0));
    assert!(chat(&bench.says(player(0), "/start"))[0].starts_with("COMP is 1 v 1"));
    bench.join(player(1));
    let mut sides = vec![find(&bench.dies(player(1)), MsgType::ROUND_SPAWNS).unwrap().body.clone()];
    for _ in 0..2 {
        bench.fight(&[player(0), player(1)]);
        bench.dies(player(0));
        sides.push(find(&bench.wait(0.6), MsgType::ROUND_SPAWNS).unwrap().body.clone());
    }
    assert_ne!(sides[0], sides[1]);
    assert_eq!(sides[0], sides[2]);
    assert_eq!(
        chat(&bench.says(player(0), "/map Woods1"))[0],
        "/map is off in COMP (fair play). /score and /discount work."
    );
}

#[test]
fn the_faster_player_waits_for_what_the_server_decides() {
    let mut bench = Bench::new(comp(Comp::default()));
    bench.join(player(0));
    bench.join(player(1));
    bench.answers_pings_after(player(0), 0.02);
    bench.answers_pings_after(player(1), 0.12);
    bench.dies(player(1));
    bench.wait(7.0);
    bench.ready(player(0));
    bench.ready(player(1));
    bench.now += 0.001;
    let first = bench.wait(0.001);
    assert_eq!(find(&first, MsgType::START_MATCH).unwrap().to, player(1).game);
    let update = Packet::new(MsgType::PLAYER_UPDATE, &[0; 12]).on(channel::player_update(1));
    assert_eq!(bench.send(player(1).game, update), [], "it stays behind the held start");
    let held: Vec<_> = bench.wait(0.05).into_iter().filter(|heard| heard.to == player(0).game).collect();
    assert_eq!(
        held.iter().map(|heard| heard.kind).collect::<Vec<_>>()[..2],
        [MsgType::START_MATCH, MsgType::PLAYER_UPDATE]
    );
}

#[test]
fn chat_commands_find_maps_by_name() {
    let mut bench = in_a_fight(settings());
    let heard = bench.says(player(0), "/map woods 2");
    assert_eq!(map_change(&heard), (255, 7));
    assert_eq!(
        chat(&bench.says(player(0), "/map Woods9"))[0],
        "There is no map Woods9 in this lobby. /listmaps shows them."
    );
    assert_eq!(chat(&bench.says(player(0), "/listmaps"))[0], "Maps: Woods (2), Xmas (1). Example: /map Woods1");
    assert_eq!(chat(&bench.says(player(0), "/kick 1"))[0], "/kick is admin-only. Authenticate with /admin <password>.");
}

#[test]
fn an_old_scene_ready_does_not_start_the_round() {
    let mut bench = in_a_fight(settings());
    bench.dies(player(0));
    let (_, scene) = map_change(&bench.wait(0.6));
    bench.ready_scene(player(1), scene);
    let heard = bench.ready_scene(player(0), scene - 1);
    assert_eq!(find(&heard, MsgType::START_MATCH), None);
    assert_eq!(find(&bench.wait(3.0), MsgType::START_MATCH), None);
    let heard = bench.ready_scene(player(0), scene);
    assert!(find(&heard, MsgType::START_MATCH).is_some() || find(&bench.wait(3.0), MsgType::START_MATCH).is_some());
}

#[test]
fn an_old_ready_does_not_retransmit_an_acknowledged_map() {
    let mut bench = in_a_fight(settings());
    bench.dies(player(0));
    let heard = bench.wait(0.6);
    let (_, scene) = map_change(&heard);
    let round_id = map_change_round(&heard);
    bench.ready_round(player(0), scene, round_id);
    bench.ready_round(player(1), scene, round_id);
    let old = bench.ready_round(player(0), scene - 1, round_id - 1);
    assert_eq!(find(&old, MsgType::MAP_CHANGE), None);
}

#[test]
fn a_same_map_restart_gets_a_new_round_id() {
    let mut bench = in_a_fight(settings());
    let first = bench.says(player(0), "/map woods 2");
    let first_round = map_change_round(&first);
    let second = bench.says(player(0), "/map woods 2");
    assert_ne!(map_change_round(&second), first_round);
    assert_eq!(map_change(&second).1, map_change(&first).1);
}

#[test]
fn a_lost_start_match_is_sent_again() {
    let mut bench = in_a_fight(settings());
    bench.dies(player(0));
    let (_, scene) = map_change(&bench.wait(0.6));
    bench.ready_scene(player(0), scene);
    bench.ready_scene(player(1), scene);
    let started = bench.wait_except(3.0, Some(MsgType::START_MATCH));
    assert_eq!(find(&started, MsgType::START_MATCH), None);
    let heard = bench.ready_scene(player(0), scene);
    assert!(find(&heard, MsgType::START_MATCH).is_some());
}
