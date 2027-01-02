use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use serde_json::Value;
use sf_characters::puppet::puppet;
use sf_maps::{EffectNumbers, GameMap, MapPack, Weapon};
use sf_protocol::control::{Op, Request};
use sf_protocol::{MsgType, Packet};
use sf_server::{Config, Server, ping, serve_status};
use sf_world::GameFiles;

const TOKEN: &str = "an invented token";

struct Bench {
    server: Arc<Server>,
    running: Option<JoinHandle<Result<(), String>>>,
    client: UdpSocket,
    http: SocketAddr,
}

fn files() -> GameFiles {
    let map = GameMap { scene: 6, name: "Woods1".into(), world: "Woods".into(), ..GameMap::default() };
    let weapon = Weapon { name: "PISTOL".into(), category: "Pistols".into(), selected: true, ..Weapon::default() };
    let pack = MapPack { maps: vec![map], weapons: vec![weapon], ..MapPack::default() };
    GameFiles { pack, anatomy: puppet(), effect_numbers: EffectNumbers::default() }
}

fn config(text: &str) -> Result<Config, String> {
    let config: Config =
        toml::from_str(&format!("listen = '127.0.0.1:0'\nmaps = 'x'\n{text}")).map_err(|error| error.to_string())?;
    config.validate().map(|()| config)
}

impl Bench {
    fn new() -> Self {
        let lobbies = "default_lobby = 'MAIN'
            created = { most_lobbies = 2, seconds_between = 1, settings = { record = false, health = 300 } }
            lobby = [{ code = 'MAIN', record = false }, { code = 'COMP', players = 2, record = false, comp = {} }]";
        let server = Server::start(&config(lobbies).expect("a valid config"), files()).expect("the server starts");
        let http = serve_status(&server, ([127, 0, 0, 1], 0).into(), Some(TOKEN.into())).expect("the page is served");
        let client = UdpSocket::bind("127.0.0.1:0").expect("a client socket");
        client.connect(server.address().expect("a bound port")).expect("a connected socket");
        client.set_read_timeout(Some(Duration::from_secs(5))).expect("a timeout");
        let listening = server.clone();
        let running = Some(std::thread::spawn(move || listening.run()));
        Self { server, running, client, http }
    }

    fn ask(&self, question: &[u8]) -> Vec<u8> {
        let mut buffer = [0; 1500];
        self.client.send(question).expect("sent");
        let size = self.client.recv(&mut buffer).expect("an answer");
        buffer[..size].to_vec()
    }

    fn accepts(&self, op: Op, code: &str) -> bool {
        self.ask(&Request::new(op, code, 7).encode())[9] == 0
    }

    fn listed(&self) -> Vec<(String, u8)> {
        let reply = self.ask(&Request::new(Op::List, "", 7).encode());
        let mut rest = &reply[14..];
        let mut found = Vec::new();
        while let [length, tail @ ..] = rest {
            let (code, tail) = tail.split_at(*length as usize);
            found.push((String::from_utf8(code.to_vec()).expect("a text code"), tail[1]));
            rest = &tail[2..];
        }
        found
    }

    fn http(&self, method: &str, path: &str, token: &str, body: &str) -> (u16, Value) {
        let mut stream = TcpStream::connect(self.http).expect("the status page answers");
        let length = body.len();
        write!(stream, "{method} {path} HTTP/1.1\r\nX-SF-Token: {token}\r\nContent-Length: {length}\r\n\r\n{body}")
            .expect("sent");
        let mut reply = String::new();
        stream.read_to_string(&mut reply).expect("a whole answer");
        let (head, body) = reply.split_once("\r\n\r\n").expect("a head and a body");
        (head[9..12].parse().expect("a status"), serde_json::from_str(body).unwrap_or(Value::Null))
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.server.stop();
        let ended = self.running.take().map(|running| running.join().expect("the server doesn't panic"));
        assert_eq!(ended, Some(Ok(())));
    }
}

#[test]
fn players_find_create_and_restart_lobbies_through_one_port() {
    let bench = Bench::new();
    assert_eq!(bench.listed(), [("COMP".into(), 2), ("MAIN".into(), 4)]);
    assert!(!bench.accepts(Op::Select, "NONE"));
    assert!(bench.accepts(Op::Select, "COMP"));
    let pong = bench.ask(&Packet::new(MsgType::PING, &[1, 2, 3]).encode(1_794_220_131));
    let pong = Packet::parse(&pong).expect("a whole packet");
    assert_eq!((pong.kind, pong.body), (MsgType::PING_RESPONSE, &[1, 2, 3][..]));
    assert_eq!(bench.server.traffic().by_code.get("COMP"), Some(&1));

    assert!(bench.accepts(Op::Create, ""));
    assert!(!bench.accepts(Op::Create, ""), "one player creates one lobby at a time");
    assert_eq!(bench.listed().len(), 3);
    assert!(bench.accepts(Op::Restart, "COMP"));
    assert!(!bench.accepts(Op::Restart, "COMP"), "a lobby restarts once in a while");
    assert!(ping(&bench.server.address().expect("a bound port").to_string()).is_ok());
}

#[test]
fn lobbies_are_managed_over_http_with_the_token() {
    let bench = Bench::new();
    assert_eq!(bench.http("GET", "/healthz", "", "").0, 200);
    assert_eq!(bench.http("POST", "/lobbies", "a guess", "").0, 403);
    assert_eq!(bench.http("POST", "/lobbies/stop", TOKEN, r#"{"code":"MAIN"}"#).0, 409);
    assert_eq!(bench.http("POST", "/lobbies", TOKEN, r#"{"players":9}"#).0, 409);

    let (status, created) = bench.http("POST", "/lobbies", TOKEN, r#"{"players":3}"#);
    let code = created["code"].as_str().expect("a code").to_owned();
    assert_eq!((status, code.len()), (200, 4));
    let settings = bench.server.rooms().get(&code).map(|room| (room.settings.players, room.settings.health));
    assert_eq!(settings, Some((3, 300)));
    let (_, overview) = bench.http("GET", "/lobbies", "", "");
    assert_eq!(overview["lobbies"].as_array().map(Vec::len), Some(3));

    let command = |text: &str| {
        let body = format!(r#"{{"code":"COMP","command":"{text}"}}"#);
        bench.http("POST", "/lobbies/command", TOKEN, &body).1["replies"][0].as_str().expect("a reply").to_owned()
    };
    assert_eq!(command("/code"), "Lobby code: COMP");
    assert_eq!(command("/next"), "No match is running. /start begins one.", "COMP's locks are for its players");

    let stop = format!(r#"{{"code":"{code}"}}"#);
    assert_eq!(bench.http("POST", "/lobbies/stop", TOKEN, &stop).0, 200);
    assert_eq!(bench.http("POST", "/lobbies/stop", TOKEN, &stop).0, 409);
    assert_eq!(bench.listed().len(), 2);
}

#[test]
fn a_wrong_config_is_refused_with_its_reason() {
    let refusal = |text: &str| config(text).expect_err("a wrong config");
    assert!(refusal("lobby = [{ code = 'MAIN' }, { code = 'MAIN' }]").contains("listed twice"));
    assert!(refusal("default_lobby = 'COMP'\nlobby = [{ code = 'MAIN' }]").contains("not one of the lobbies"));
    assert!(refusal("lobby = [{ code = 'MAIN', helth = 100 }]").contains("helth"));
    assert!(refusal("created = { settings = { health = 7 } }").contains("health 7"));
    let example = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server.example.toml");
    assert_eq!(Config::read(example.as_ref()).expect("the example is valid").lobbies.len(), 3);
}
