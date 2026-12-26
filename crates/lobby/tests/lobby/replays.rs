use crate::bench::{Bench, chat, find, player, settings};
use sf_lobby::Settings;
use sf_protocol::MsgType;

#[test]
fn a_recorded_match_plays_back_to_one_of_its_own_players() {
    let directory = std::env::temp_dir().join(format!("sf-replays-{}", std::process::id()));
    let recording = Settings { record: true, replay_directory: directory.clone(), ..settings() };
    let mut bench = Bench::new(recording);
    bench.join(player(0));
    bench.join(player(1));
    bench.dies(player(1));
    bench.fight(&[player(0), player(1)]);
    bench.dies(player(1));
    bench.wait(0.6);
    bench.lobby.close();

    let theatre = Settings { code: "REPLAY".into(), replays_of: Some("MAIN".into()), ..settings() };
    let mut theatre = Bench::new(Settings { replay_directory: directory.clone(), ..theatre });
    let viewer = crate::bench::Player { slot: 3, ..player(0) };
    let heard = theatre.join(viewer);
    let init = &find(&heard, MsgType::CLIENT_INIT).unwrap().body;
    let shown = u64::from_le_bytes(init[12..20].try_into().unwrap());
    assert_eq!((init[1], shown), (3, 76_561_197_960_266_728), "the viewer isn't shown as a player");
    let spawned = heard.iter().filter(|heard| heard.kind == MsgType::CLIENT_SPAWNED).count();
    assert_eq!(spawned, 2);

    let heard = theatre.wait(3.0);
    assert!(find(&heard, MsgType::MAP_CHANGE).is_some());
    assert_eq!(find(&heard, MsgType::START_MATCH), None, "it waits while the map loads");
    theatre.ready(viewer);
    let heard = theatre.wait(11.0);
    assert!(find(&heard, MsgType::START_MATCH).is_some());
    assert_eq!(find(&heard, MsgType::MAP_CHANGE).unwrap().body[0], 0);
    assert!(chat(&heard).is_empty(), "a viewer has no body to talk over");
    std::fs::remove_dir_all(directory).unwrap();
}
