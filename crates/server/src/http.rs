use std::io::{BufRead, BufReader, Error, ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{Value, json};

use crate::server::{Server, Wishes};

const PAGE: &str = include_str!("status.html");
const PATIENCE: Duration = Duration::from_secs(2);
const LARGEST_HEAD: u64 = 8192;
const LARGEST_BODY: usize = 4096;

struct Request {
    method: String,
    path: String,
    token: String,
    body: Vec<u8>,
}

struct Reply {
    status: &'static str,
    kind: &'static str,
    body: String,
}

impl Reply {
    fn json(status: &'static str, body: &Value) -> Self {
        Self { status, kind: "application/json", body: body.to_string() }
    }

    fn refused(status: &'static str, why: &str) -> Self {
        Self::json(status, &json!({ "error": why }))
    }
}

pub fn serve(server: &Arc<Server>, address: SocketAddr, token: Option<String>) -> Result<SocketAddr, String> {
    let told = |error: Error| format!("status page on {address}: {error}");
    let listener = TcpListener::bind(address).map_err(told)?;
    let bound = listener.local_addr().map_err(told)?;
    let server = server.clone();
    let answer_all = move || {
        for stream in listener.incoming().flatten() {
            let _ = answer(&server, token.as_deref(), stream);
        }
    };
    std::thread::Builder::new().name("status page".into()).spawn(answer_all).map_err(told)?;
    Ok(bound)
}

fn answer(server: &Arc<Server>, token: Option<&str>, mut stream: TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let from = stream.peer_addr()?.ip();
    let reply = match read(&stream) {
        Ok(request) => route(server, token, from, &request),
        Err(error) => Reply::refused("400 Bad Request", &error.to_string()),
    };
    let Reply { status, kind, body } = reply;
    let length = body.len();
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
    )
}

fn read(stream: &TcpStream) -> std::io::Result<Request> {
    let mut reader = BufReader::new(stream.take(LARGEST_HEAD + LARGEST_BODY as u64));
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut words = line.split_whitespace();
    let (Some(method), Some(path)) = (words.next(), words.next()) else {
        return Err(Error::new(ErrorKind::InvalidData, "not an HTTP request"));
    };
    let mut request =
        Request { method: method.into(), path: path.trim_end_matches('/').into(), token: String::new(), body: vec![] };
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let Some((name, value)) = line.trim_end().split_once(':') else { break };
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse().unwrap_or(0),
            "x-sf-token" => value.trim().clone_into(&mut request.token),
            _ => {}
        }
    }
    if length > LARGEST_BODY {
        return Err(Error::new(ErrorKind::InvalidData, "the request is too large"));
    }
    request.body.resize(length, 0);
    reader.read_exact(&mut request.body)?;
    Ok(request)
}

fn route(server: &Arc<Server>, token: Option<&str>, from: IpAddr, request: &Request) -> Reply {
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "") => Reply { status: "200 OK", kind: "text/html; charset=utf-8", body: PAGE.to_owned() },
        ("GET", "/lobbies") => Reply::json("200 OK", &overview(server)),
        ("GET", "/healthz") => match server.stalled_lobby() {
            None => Reply::json("200 OK", &json!({ "ok": true })),
            Some(code) => Reply::refused("503 Service Unavailable", &format!("lobby {code} stopped")),
        },
        ("POST", path @ ("/lobbies" | "/lobbies/stop" | "/lobbies/restart" | "/lobbies/command")) => {
            if !token.is_some_and(|token| same(token, &request.token)) {
                return Reply::refused("403 Forbidden", "missing or wrong X-SF-Token");
            }
            let Some(wishes) = wishes(&request.body) else {
                return Reply::refused("400 Bad Request", "the body is not a JSON object");
            };
            match change(server, path, from, &wishes) {
                Ok(done) => Reply::json("200 OK", &done),
                Err(error) => Reply::refused("409 Conflict", &error),
            }
        }
        _ => Reply::refused("404 Not Found", "no such page"),
    }
}

fn wishes(body: &[u8]) -> Option<Wishes> {
    if body.is_empty() { Some(Wishes::new()) } else { serde_json::from_slice(body).ok() }
}

fn change(server: &Arc<Server>, path: &str, from: IpAddr, wishes: &Wishes) -> Result<Value, String> {
    if path == "/lobbies" {
        return server.create(from, wishes).map(|code| json!({ "code": code }));
    }
    let text =
        |field: &str| wishes.get(field).and_then(Value::as_str).ok_or_else(|| format!("the body needs a {field}"));
    let code = text("code")?;
    let code = code.to_ascii_uppercase();
    match path {
        "/lobbies/stop" => server.close(&code)?,
        "/lobbies/restart" => server.restart(&code)?,
        _ => {
            let replies = server.command(&code, text("command")?)?;
            return Ok(json!({ "code": code, "replies": replies }));
        }
    }
    Ok(json!({ "code": code }))
}

fn same(expected: &str, given: &str) -> bool {
    let differences = expected.bytes().zip(given.bytes()).fold(0, |found, (a, b)| found | (a ^ b));
    expected.len() == given.len() && differences == 0
}

fn overview(server: &Server) -> Value {
    let traffic = server.traffic();
    let lobby = |(code, room): (&String, &Arc<crate::room::Room>)| {
        let gauges = &room.gauges;
        json!({
            "code": code,
            "players": gauges.players.load(Ordering::Relaxed),
            "capacity": room.settings.players,
            "created": room.created,
            "connections": traffic.by_code.get(code.as_str()).copied().unwrap_or(0),
            "slowest_tick_micros": gauges.slowest_tick_micros.load(Ordering::Relaxed),
            "dropped_packets": gauges.dropped_packets.load(Ordering::Relaxed),
            "crashes": gauges.crashes.load(Ordering::Relaxed),
        })
    };
    let lobbies: Vec<Value> = server.rooms().iter().map(lobby).collect();
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "uptime_seconds": server.uptime().as_secs(),
        "connections": traffic.flows,
        "lobbies": lobbies,
    })
}
