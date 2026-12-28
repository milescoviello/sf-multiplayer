use std::collections::{BTreeMap, HashMap};
use std::io::ErrorKind;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use sf_protocol::control::{self, LobbyEntry};
use sf_router::{Action, Limits, Lobbies, Router, Stats};
use sf_world::GameFiles;

use crate::config::{Config, Created};
use crate::room::{Order, Room, Surroundings};

const CODE_LENGTH: usize = 4;
const RESTART_COOLDOWN: Duration = Duration::from_secs(20);
const LISTENS_FOR: Duration = Duration::from_millis(250);
const REPORTS_EVERY: Duration = Duration::from_mins(5);
const ANSWERS_WITHIN: Duration = Duration::from_secs(2);
const STALLED_AFTER: Duration = Duration::from_secs(20);
const LARGEST_DATAGRAM: usize = 65_536;

pub type Wishes = serde_json::Map<String, serde_json::Value>;

pub struct Server {
    created: Created,
    around: Arc<Surroundings>,
    rooms: Mutex<BTreeMap<String, Arc<Room>>>,
    router: Mutex<Router>,
    creators: Mutex<HashMap<IpAddr, Instant>>,
    restarts: Mutex<HashMap<String, Instant>>,
    progress: Mutex<HashMap<String, (u64, Instant)>>,
    stopping: AtomicBool,
}

struct Listed<'a>(&'a Server);

impl Lobbies for Listed<'_> {
    fn list(&self) -> Vec<LobbyEntry> {
        self.0.rooms().iter().map(|(code, room)| entry(code, room)).collect()
    }

    fn get(&self, code: &str) -> Option<LobbyEntry> {
        self.0.rooms().get(code).map(|room| entry(code, room))
    }
}

fn entry(code: &str, room: &Room) -> LobbyEntry {
    let players = room.gauges.players.load(Ordering::Relaxed);
    LobbyEntry { code: code.to_owned(), players, capacity: room.settings.players }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Server {
    pub fn start(config: &Config, files: GameFiles) -> Result<Arc<Self>, String> {
        config.validate()?;
        let bound = UdpSocket::bind(config.listen).and_then(|socket| {
            socket.set_read_timeout(Some(LISTENS_FOR))?;
            Ok(socket)
        });
        let socket = bound.map_err(|error| format!("listen on {}: {error}", config.listen))?;
        let around = Surroundings { files: Arc::new(files), socket: Arc::new(socket), started: Instant::now() };
        let server = Arc::new(Self {
            created: config.created.clone(),
            around: Arc::new(around),
            rooms: Mutex::default(),
            router: Mutex::new(Router::new(Limits::default(), config.default_lobby.as_deref())),
            creators: Mutex::default(),
            restarts: Mutex::default(),
            progress: Mutex::default(),
            stopping: AtomicBool::new(false),
        });
        for settings in &config.lobbies {
            let room = Room::open(settings.clone(), server.around.clone(), None, || {})?;
            server.rooms().insert(settings.code.clone(), Arc::new(room));
        }
        server.introduce_lobbies();
        Ok(server)
    }

    pub fn address(&self) -> std::io::Result<SocketAddr> {
        self.around.socket.local_addr()
    }

    pub fn uptime(&self) -> Duration {
        self.around.started.elapsed()
    }

    pub fn rooms(&self) -> MutexGuard<'_, BTreeMap<String, Arc<Room>>> {
        locked(&self.rooms)
    }

    pub fn traffic(&self) -> Stats {
        locked(&self.router).stats()
    }

    pub fn stop(&self) {
        self.stopping.store(true, Ordering::Relaxed);
    }

    pub fn is_stopping(&self) -> bool {
        self.stopping.load(Ordering::Relaxed)
    }

    pub fn run(self: &Arc<Self>) -> Result<(), String> {
        let mut buffer = vec![0; LARGEST_DATAGRAM];
        let mut next_report = Instant::now() + REPORTS_EVERY;
        while !self.is_stopping() {
            match self.around.socket.recv_from(&mut buffer) {
                Ok((size, from)) => self.receive(from, &buffer[..size]),
                // ConnectionReset is how some systems report that an earlier reply reached nobody.
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::WouldBlock
                            | ErrorKind::TimedOut
                            | ErrorKind::Interrupted
                            | ErrorKind::ConnectionReset
                    ) => {}
                Err(error) => return Err(format!("receive: {error}")),
            }
            if let Some(code) = self.stalled_lobby() {
                return Err(format!("lobby {code} stopped ticking"));
            }
            if Instant::now() >= next_report {
                next_report += REPORTS_EVERY;
                self.report();
            }
        }
        let rooms = std::mem::take(&mut *self.rooms());
        let closing: Vec<_> = rooms.values().filter(|room| room.tell(Order::Close)).collect();
        for room in closing {
            room.wait_until_closed();
        }
        Ok(())
    }

    pub fn stalled_lobby(&self) -> Option<String> {
        let rooms = self.rooms();
        let mut progress = locked(&self.progress);
        progress.retain(|code, _| rooms.contains_key(code));
        let now = Instant::now();
        for (code, room) in rooms.iter() {
            let ticks = room.gauges.ticks.load(Ordering::Relaxed);
            let (seen, since) = progress.entry(code.clone()).or_insert((ticks, now));
            if *seen != ticks {
                (*seen, *since) = (ticks, now);
            } else if now.duration_since(*since) > STALLED_AFTER {
                return Some(code.clone());
            }
        }
        None
    }

    fn receive(self: &Arc<Self>, from: SocketAddr, datagram: &[u8]) {
        let action = locked(&self.router).handle(Instant::now(), from, datagram, &Listed(self));
        match action {
            Action::Drop => {}
            Action::Forward { code } => {
                let room = self.rooms().get(&*code).cloned();
                if let Some(room) = room {
                    room.deliver(from, datagram);
                }
            }
            Action::Reply(reply) => self.reply(from, &reply),
            Action::Create { nonce } => {
                let created = self.create(from.ip(), &Wishes::new());
                if let Err(error) = &created {
                    eprintln!("create refused: {error}");
                }
                self.reply(from, &control::control_ack(nonce, created.is_ok()));
            }
            Action::Restart { code, nonce } => {
                let restarted = self.restart(&code);
                self.reply(from, &control::control_ack(nonce, restarted.is_ok()));
            }
            Action::Report { code, text } => println!("client report, lobby {code}: {text}"),
        }
    }

    fn reply(&self, to: SocketAddr, reply: &[u8]) {
        let _ = self.around.socket.send_to(reply, to);
    }

    pub fn create(self: &Arc<Self>, by: IpAddr, wishes: &Wishes) -> Result<String, String> {
        self.may_create(by)?;
        let code = self.free_code();
        let settings = self.created.settings_for(&code, wishes)?;
        let limit = Duration::from_mins(self.created.close_after_empty_minutes);
        let (server, closing) = (Arc::downgrade(self), code.clone());
        let on_close = move || {
            if let Some(server) = server.upgrade() {
                server.rooms().remove(&closing);
                server.introduce_lobbies();
            }
        };
        let room = Room::open(settings, self.around.clone(), Some(limit), on_close)?;
        self.rooms().insert(code.clone(), Arc::new(room));
        locked(&self.creators).insert(by, Instant::now());
        self.introduce_lobbies();
        println!("lobby {code}: created");
        Ok(code)
    }

    fn may_create(&self, by: IpAddr) -> Result<(), String> {
        let pause = Duration::from_secs(self.created.seconds_between);
        let mut creators = locked(&self.creators);
        creators.retain(|_, at| at.elapsed() < pause);
        if creators.contains_key(&by) {
            return Err("one lobby at a time: wait a few seconds".into());
        }
        if self.rooms().values().filter(|room| room.created).count() >= self.created.most_lobbies {
            return Err(format!("all {} created lobbies are in use", self.created.most_lobbies));
        }
        Ok(())
    }

    fn free_code(&self) -> String {
        const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
        let rooms = self.rooms();
        loop {
            let code: String = (0..CODE_LENGTH).map(|_| LETTERS[fastrand::usize(..LETTERS.len())] as char).collect();
            if !rooms.contains_key(&code) {
                return code;
            }
        }
    }

    pub fn restart(&self, code: &str) -> Result<(), String> {
        let room = self.rooms().get(code).cloned().ok_or_else(|| format!("there is no lobby {code}"))?;
        let mut restarts = locked(&self.restarts);
        restarts.retain(|_, at| at.elapsed() < RESTART_COOLDOWN);
        if restarts.contains_key(code) {
            return Err(format!("lobby {code} was restarted a moment ago"));
        }
        restarts.insert(code.to_owned(), Instant::now());
        if room.tell(Order::Restart) { Ok(()) } else { Err(format!("lobby {code} is closed")) }
    }

    pub fn command(&self, code: &str, text: &str) -> Result<Vec<String>, String> {
        let room = self.rooms().get(code).cloned().ok_or_else(|| format!("there is no lobby {code}"))?;
        let (answer, answered) = channel();
        room.tell(Order::Command(text.to_owned(), answer));
        answered.recv_timeout(ANSWERS_WITHIN).map_err(|_| format!("lobby {code} doesn't answer"))
    }

    pub fn close(&self, code: &str) -> Result<(), String> {
        let room = self.rooms().get(code).cloned().ok_or_else(|| format!("there is no lobby {code}"))?;
        if !room.created {
            return Err(format!("lobby {code} is in the config file and stays open"));
        }
        if room.tell(Order::Close) {
            room.wait_until_closed();
        }
        Ok(())
    }

    fn introduce_lobbies(&self) {
        let rooms: Vec<_> = self.rooms().iter().map(|(code, room)| (code.clone(), room.clone())).collect();
        for (code, room) in &rooms {
            let others = rooms.iter().map(|(other, _)| other).filter(|other| *other != code).cloned().collect();
            room.tell(Order::OtherLobbies(others));
        }
    }

    fn report(&self) {
        for (code, room) in self.rooms().iter() {
            let players = room.gauges.players.load(Ordering::Relaxed);
            let slowest = room.gauges.slowest_tick_micros.swap(0, Ordering::Relaxed);
            let dropped = room.gauges.dropped_packets.load(Ordering::Relaxed);
            println!("lobby {code}: {players} playing, slowest tick {slowest} us, {dropped} packets dropped");
        }
    }
}
