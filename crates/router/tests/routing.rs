use std::net::SocketAddr;
use std::time::{Duration, Instant};

use sf_protocol::control::{self, LobbyEntry, Op, Request};
use sf_router::{Action, Limits, Lobbies, Router};

struct Table(Vec<LobbyEntry>);

impl Lobbies for Table {
    fn list(&self) -> Vec<LobbyEntry> {
        self.0.clone()
    }
}

fn lobbies(codes: &[&str]) -> Table {
    Table(codes.iter().map(|code| LobbyEntry { code: (*code).into(), players: 0, capacity: 4 }).collect())
}

fn client(port: u16) -> SocketAddr {
    SocketAddr::from(([203, 0, 113, 9], port))
}

struct Bench {
    router: Router,
    lobbies: Table,
    now: Instant,
}

impl Bench {
    fn new(codes: &[&str], default_code: Option<&str>) -> Self {
        let limits = Limits { flows_per_ip: 4, ..Limits::default() };
        Self { router: Router::new(limits, default_code), lobbies: lobbies(codes), now: Instant::now() }
    }

    fn send(&mut self, from: SocketAddr, datagram: &[u8]) -> Action {
        self.router.handle(self.now, from, datagram, &self.lobbies)
    }

    fn request(&mut self, from: SocketAddr, op: Op, code: &str) -> Action {
        self.send(from, &Request::new(op, code, 7).encode())
    }

    fn lobby_of(&mut self, from: SocketAddr) -> Option<String> {
        match self.send(from, &[0; 14]) {
            Action::Forward { code } => Some(code.to_string()),
            Action::Drop => None,
            other => panic!("game traffic gave {other:?}"),
        }
    }

    fn wait(&mut self, seconds: u64) {
        self.now += Duration::from_secs(seconds);
    }
}

#[test]
fn select_picks_the_lobby_and_can_switch_it() {
    let mut bench = Bench::new(&["AAAA", "BBBB"], None);
    assert_eq!(bench.lobby_of(client(1)), None);
    assert_eq!(bench.request(client(1), Op::Select, "aaaa"), Action::Reply(control::select_ack(7, true)));
    assert_eq!(bench.lobby_of(client(1)).as_deref(), Some("AAAA"));
    bench.request(client(1), Op::Select, "BBBB");
    assert_eq!(bench.lobby_of(client(1)).as_deref(), Some("BBBB"));
    assert_eq!(bench.request(client(1), Op::Select, "ZZZZ"), Action::Reply(control::select_ack(7, false)));
    assert_eq!(bench.lobby_of(client(1)).as_deref(), Some("BBBB"));
    assert_eq!(bench.router.stats().by_code.get("BBBB"), Some(&1));
}

#[test]
fn players_behind_one_address_keep_their_own_lobbies() {
    let mut bench = Bench::new(&["AAAA", "BBBB"], None);
    let (plugin, game, other) = (client(1), client(2), client(3));
    bench.request(plugin, Op::Select, "AAAA");
    assert_eq!(bench.request(game, Op::Bind, "AAAA"), Action::Drop);
    assert_eq!(bench.lobby_of(game).as_deref(), Some("AAAA"));
    bench.request(other, Op::Select, "BBBB");
    assert_eq!(bench.lobby_of(plugin).as_deref(), Some("AAAA"));
    assert_eq!(bench.lobby_of(game).as_deref(), Some("AAAA"));
    bench.request(game, Op::Bind, "BBBB");
    assert_eq!(bench.lobby_of(game).as_deref(), Some("BBBB"));
    assert_eq!(bench.lobby_of(plugin).as_deref(), Some("AAAA"));
}

#[test]
fn a_socket_that_never_selects_follows_its_address_then_the_default() {
    let mut bench = Bench::new(&["COMP", "MAIN"], Some("MAIN"));
    assert_eq!(bench.lobby_of(client(1)).as_deref(), Some("MAIN"));
    bench.request(client(2), Op::Select, "COMP");
    assert_eq!(bench.lobby_of(client(1)).as_deref(), Some("COMP"));
    bench.request(client(2), Op::Leave, "");
    assert_eq!(bench.lobby_of(client(1)).as_deref(), Some("MAIN"));
}

#[test]
fn a_removed_lobby_ends_its_flows() {
    let mut bench = Bench::new(&["AAAA"], None);
    bench.request(client(1), Op::Select, "AAAA");
    assert!(bench.lobby_of(client(1)).is_some());
    bench.lobbies = lobbies(&[]);
    bench.wait(6);
    assert_eq!(bench.lobby_of(client(1)), None);
    assert_eq!(bench.router.stats().flows, 0);
}

#[test]
fn idle_flows_end_before_idle_choices() {
    let mut bench = Bench::new(&["AAAA"], None);
    bench.request(client(1), Op::Select, "AAAA");
    bench.lobby_of(client(1));
    bench.wait(40);
    bench.router.note_reply(bench.now, client(1));
    bench.wait(40);
    bench.request(client(9), Op::List, "");
    assert_eq!(bench.router.stats().flows, 1);
    bench.wait(46);
    bench.request(client(9), Op::List, "");
    assert_eq!(bench.router.stats().flows, 0);
    assert_eq!(bench.lobby_of(client(1)).as_deref(), Some("AAAA"));
    bench.wait(301);
    bench.request(client(9), Op::List, "");
    bench.wait(6);
    assert_eq!(bench.lobby_of(client(1)), None);
}

#[test]
fn one_address_cannot_fill_the_table() {
    let mut bench = Bench::new(&["MAIN"], Some("MAIN"));
    let admitted = (1..=9).filter(|port| bench.lobby_of(client(*port)).is_some()).count();
    assert_eq!(admitted, 4);
    assert!(bench.lobby_of(SocketAddr::from(([198, 51, 100, 1], 1))).is_some());
}

#[test]
fn the_list_is_sorted_and_reports_players() {
    let mut bench = Bench::new(&["MAIN", "COMP"], None);
    bench.lobbies.0[0].players = 3;
    let mut sorted = bench.lobbies.0.clone();
    sorted.reverse();
    assert_eq!(bench.request(client(1), Op::List, ""), Action::Reply(control::list_reply(7, &sorted)));
}

#[test]
fn restart_needs_an_empty_lobby() {
    let mut bench = Bench::new(&["AAAA"], None);
    assert_eq!(bench.request(client(1), Op::Restart, "AAAA"), Action::Restart { code: "AAAA".into(), nonce: 7 });
    bench.lobbies.0[0].players = 1;
    assert_eq!(bench.request(client(1), Op::Restart, "AAAA"), Action::Reply(control::control_ack(7, false)));
    assert_eq!(bench.request(client(1), Op::Restart, "ZZZZ"), Action::Reply(control::control_ack(7, false)));
    assert_eq!(bench.request(client(1), Op::Create, ""), Action::Create { nonce: 7 });
}

#[test]
fn diagnostic_lines_are_limited_per_address() {
    let mut bench = Bench::new(&[], None);
    let mut line = Request::new(Op::Diag, "MAIN", 7).encode();
    line.extend(b"join stalled");
    let report = Action::Report { code: "MAIN".into(), text: "join stalled".into() };
    for _ in 0..20 {
        assert_eq!(bench.send(client(1), &line), report);
    }
    assert_eq!(bench.send(client(1), &line), Action::Drop);
    assert_eq!(bench.send(SocketAddr::from(([198, 51, 100, 1], 1)), &line), report);
}
