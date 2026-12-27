use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use sf_client::net::{Connection, Event, PlayerState, Role};
use sf_maps::{GameMap, MapPack};
use sf_server::{Config, Server};

const SCENE: u32 = 6;
const PATIENCE: Duration = Duration::from_secs(5);

struct Running {
    server: Arc<Server>,
    thread: Option<JoinHandle<Result<(), String>>>,
}

impl Running {
    fn new() -> Self {
        let config = "listen = '127.0.0.1:0'\nmaps = 'x'\nlobby = [{ code = 'MAIN', players = 2, spectators = 1, record = false }]";
        let config: Config = toml::from_str(config).expect("a valid config");
        let map = GameMap { scene: SCENE, name: "Woods1".into(), world: "Woods".into(), ..GameMap::default() };
        let server = Server::start(&config, MapPack { maps: vec![map], ..MapPack::default() }).expect("a server");
        let listening = server.clone();
        Self { server, thread: Some(std::thread::spawn(move || listening.run())) }
    }

    fn join(&self, lobby: &str, steam_id: u64, role: Role) -> Connection {
        Connection::open(self.server.address().expect("a bound port"), lobby, steam_id, role).expect("a socket")
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.server.stop();
        let ended = self.thread.take().map(|thread| thread.join().expect("the server doesn't panic"));
        assert_eq!(ended, Some(Ok(())));
    }
}

fn wait_for(connection: &mut Connection, wanted: impl Fn(&Event) -> bool) -> Event {
    let end = Instant::now() + PATIENCE;
    while Instant::now() < end {
        if let Some(event) = connection.poll().expect("a working socket").into_iter().find(&wanted) {
            return event;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("nothing that was waited for came in {PATIENCE:?}");
}

#[test]
fn players_and_a_spectator_see_the_same_match() {
    let running = Running::new();
    let mut watcher = running.join("MAIN", 1003, Role::OnlyWatches);
    assert_eq!(wait_for(&mut watcher, |_| true), Event::Joined { slot: 2 });
    assert_eq!(wait_for(&mut running.join("MAIN", 1004, Role::OnlyWatches), |_| true), Event::NoSeat);
    let mut first = running.join("MAIN", 1001, Role::Plays);
    assert_eq!(wait_for(&mut first, |_| true), Event::Joined { slot: 0 });
    let mut second = running.join("MAIN", 1002, Role::Plays);
    assert_eq!(wait_for(&mut second, |_| true), Event::Joined { slot: 1 });

    let state = PlayerState { position: [2.5, -4.0], weapon: 3, ..PlayerState::default() };
    first.report(&state).expect("sent");
    for client in [&mut second, &mut watcher] {
        let moved = wait_for(client, |event| matches!(event, Event::PlayerMoved { .. }));
        assert_eq!(moved, Event::PlayerMoved { slot: 0, state });
    }

    second.say("/start").expect("sent");
    for client in [&mut first, &mut second, &mut watcher] {
        let change = wait_for(client, |event| matches!(event, Event::MapChanged { .. }));
        assert_eq!(change, Event::MapChanged { scene: SCENE });
    }
}

#[test]
fn an_unknown_lobby_refuses() {
    let running = Running::new();
    assert_eq!(wait_for(&mut running.join("NONE", 1001, Role::Plays), |_| true), Event::Refused);
}
