use std::path::Path;
use std::time::{Duration, Instant};

use sf_client::local::{LOBBY, Local};
use sf_client::net::{Connection, Event, Role};
use sf_maps::{GameMap, MapPack, Tree};

#[test]
fn two_players_join_a_local_lobby_on_one_computer() {
    let map = GameMap { scene: 6, tree: Tree { name: "level6".into(), nodes: vec![] }, ..GameMap::default() };
    let pack = MapPack { maps: vec![map], ..MapPack::default() };
    let (local, address) = Local::with_pack(Path::new("x"), pack).expect("a local server");
    let mut first = Connection::open(address, LOBBY, 1001, Role::Plays).expect("a socket");
    let mut second = Connection::open(address, LOBBY, 1002, Role::Plays).expect("a socket");
    let mut slots = [None, None];
    let end = Instant::now() + Duration::from_secs(10);
    while slots[0].is_none() || slots[1].is_none() {
        assert!(Instant::now() < end, "no join: {slots:?}");
        for (index, connection) in [&mut first, &mut second].into_iter().enumerate() {
            for event in connection.poll().expect("a working socket") {
                if let Event::Joined { slot, .. } = event {
                    slots[index] = Some(slot);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_ne!(slots[0], slots[1], "each player gets their own seat");
    drop(local);
}
