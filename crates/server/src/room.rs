use std::net::{SocketAddr, UdpSocket};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sf_lobby::{Lobby, Moment, Settings};
use sf_world::GameFiles;

const TICK: Duration = Duration::from_nanos(1_000_000_000 / 60);
const WAITING_PACKETS: usize = 4096;
const BREATHER_AFTER_CRASH: Duration = Duration::from_secs(1);

pub enum Order {
    Packet(SocketAddr, Box<[u8]>),
    OtherLobbies(Vec<String>),
    Command(String, Sender<Vec<String>>),
    Restart,
    Close,
}

#[derive(Default)]
pub struct Gauges {
    pub players: AtomicU8,
    pub ticks: AtomicU64,
    pub slowest_tick_micros: AtomicU32,
    pub dropped_packets: AtomicU64,
    pub crashes: AtomicU32,
}

pub struct Room {
    pub settings: Settings,
    pub created: bool,
    pub gauges: Arc<Gauges>,
    orders: SyncSender<Order>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

pub struct Surroundings {
    pub files: Arc<GameFiles>,
    pub socket: Arc<UdpSocket>,
    pub started: Instant,
}

struct Host {
    settings: Settings,
    around: Arc<Surroundings>,
    orders: Receiver<Order>,
    gauges: Arc<Gauges>,
    closes_when_empty_for: Option<Duration>,
    others: Vec<String>,
}

#[derive(PartialEq, Eq)]
enum Ending {
    Restart,
    Close,
}

impl Room {
    pub fn open(
        settings: Settings,
        around: Arc<Surroundings>,
        closes_when_empty_for: Option<Duration>,
        on_close: impl FnOnce() + Send + 'static,
    ) -> Result<Self, String> {
        let lobby = Lobby::new(settings.clone(), around.files.clone(), fastrand::u64(..))?;
        let (orders, inbox) = sync_channel(WAITING_PACKETS);
        let gauges = Arc::new(Gauges::default());
        let created = closes_when_empty_for.is_some();
        let mut host = Host {
            settings: settings.clone(),
            around,
            orders: inbox,
            gauges: gauges.clone(),
            closes_when_empty_for,
            others: vec![],
        };
        let thread = std::thread::Builder::new()
            .name(format!("lobby {}", settings.code))
            .spawn(move || {
                host.run(lobby);
                on_close();
            })
            .map_err(|error| format!("lobby {}: {error}", settings.code))?;
        Ok(Self { settings, created, gauges, orders, thread: Mutex::new(Some(thread)) })
    }

    pub fn deliver(&self, from: SocketAddr, datagram: &[u8]) {
        if let Err(TrySendError::Full(_)) = self.orders.try_send(Order::Packet(from, datagram.into())) {
            self.gauges.dropped_packets.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn tell(&self, order: Order) -> bool {
        self.orders.try_send(order).is_ok()
    }

    pub fn wait_until_closed(&self) {
        let thread = self.thread.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(thread) = thread {
            let _ = thread.join();
        }
    }
}

impl Host {
    fn run(&mut self, first: Lobby) {
        let mut lobby = first;
        loop {
            let ending = catch_unwind(AssertUnwindSafe(|| self.play(&mut lobby)));
            match ending {
                Ok(Ending::Close) => return,
                Ok(Ending::Restart) => println!("lobby {}: restarted", self.settings.code),
                Err(_) => {
                    self.gauges.crashes.fetch_add(1, Ordering::Relaxed);
                    eprintln!("lobby {}: crashed, starting it again", self.settings.code);
                    std::thread::sleep(BREATHER_AFTER_CRASH);
                }
            }
            self.gauges.players.store(0, Ordering::Relaxed);
            match Lobby::new(self.settings.clone(), self.around.files.clone(), fastrand::u64(..)) {
                Ok(fresh) => lobby = fresh,
                Err(error) => {
                    eprintln!("lobby {}: {error}", self.settings.code);
                    return;
                }
            }
        }
    }

    fn play(&mut self, lobby: &mut Lobby) -> Ending {
        lobby.set_other_lobbies(self.others.clone());
        let mut next_tick = Instant::now();
        let mut last_busy = next_tick;
        loop {
            let now = Instant::now();
            if now >= next_tick {
                lobby.tick(self.moment());
                self.send(lobby);
                self.gauge(lobby, now.elapsed());
                next_tick = if now > next_tick + TICK * 6 { now + TICK } else { next_tick + TICK };
                if !lobby.is_idle() {
                    last_busy = now;
                }
                if self.closes_when_empty_for.is_some_and(|limit| now.duration_since(last_busy) > limit) {
                    println!("lobby {}: empty for too long, closed", self.settings.code);
                    lobby.close();
                    return Ending::Close;
                }
            }
            match self.orders.recv_timeout(next_tick.saturating_duration_since(Instant::now())) {
                Ok(Order::Packet(from, datagram)) => {
                    lobby.receive(self.moment(), from, &datagram);
                    self.send(lobby);
                }
                Ok(Order::OtherLobbies(others)) => {
                    lobby.set_other_lobbies(others.clone());
                    self.others = others;
                }
                Ok(Order::Command(text, reply)) => {
                    let _ = reply.send(lobby.operate(self.moment(), &text));
                    self.send(lobby);
                }
                Ok(Order::Restart) => {
                    lobby.close();
                    return Ending::Restart;
                }
                Ok(Order::Close) | Err(RecvTimeoutError::Disconnected) => {
                    lobby.close();
                    return Ending::Close;
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    fn moment(&self) -> Moment {
        let unix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as u32;
        Moment { seconds: self.around.started.elapsed().as_secs_f64(), unix }
    }

    fn send(&self, lobby: &mut Lobby) {
        for datagram in lobby.take_outgoing() {
            // A send fails only for a client that is already gone, which the lobby notices by its silence.
            let _ = self.around.socket.send_to(&datagram.bytes, datagram.to);
        }
        for line in lobby.take_log() {
            println!("lobby {}: {line}", self.settings.code);
        }
    }

    fn gauge(&self, lobby: &Lobby, took: Duration) {
        self.gauges.players.store(lobby.player_count(), Ordering::Relaxed);
        self.gauges.ticks.fetch_add(1, Ordering::Relaxed);
        self.gauges.slowest_tick_micros.fetch_max(took.as_micros() as u32, Ordering::Relaxed);
    }
}
