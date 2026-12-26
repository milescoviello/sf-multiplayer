use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, Packet};

use crate::lobby::Lobby;
use crate::recorder::{MAGIC, list};
use crate::settings::Settings;

const GZIP: [u8; 2] = [0x1f, 0x8b];
const LONGEST_LOAD: f64 = 12.0;
const LONGEST_WAIT_FOR_PLUGIN: f64 = 5.0;
const MOST_AT_ONCE: usize = 400;
const FIRST_STEAM_ID: u64 = 76_561_197_960_265_728;
const KEYS: &str = "Keys: 1-9 pick a replay, R restart, L list.";

struct Record {
    seconds: f64,
    kind: MsgType,
    channel: u8,
    steam_id: u64,
    body: Vec<u8>,
}

struct Replay {
    input: Box<dyn Read + Send>,
    path: PathBuf,
    roster: Vec<(u8, u64)>,
    options: Option<[u8; 4]>,
}

impl Replay {
    fn open(path: &Path) -> io::Result<Self> {
        let mut file = BufReader::new(File::open(path)?);
        let packed = file.fill_buf()?.starts_with(&GZIP);
        let mut input: Box<dyn BufRead + Send> =
            if packed { Box::new(BufReader::new(GzDecoder::new(file))) } else { Box::new(file) };
        let (mut magic, mut header) = (String::new(), String::new());
        input.read_line(&mut magic)?;
        input.read_line(&mut header)?;
        if magic.trim_end() != MAGIC {
            return Err(io::Error::other("not a replay"));
        }
        let field =
            |name: &str| header.trim_end().split(';').find_map(|field| field.strip_prefix(name)?.strip_prefix('='));
        let player = |entry: &str| {
            let (slot, steam_id) = entry.split_once(':')?;
            Some((slot.parse().ok()?, steam_id.parse().ok()?))
        };
        let roster = field("roster").unwrap_or_default().split(',').filter_map(player).collect();
        let options = field("options").and_then(|hex| u32::from_str_radix(hex, 16).ok()).map(u32::to_be_bytes);
        Ok(Self { input: Box::new(input), path: path.to_owned(), roster, options })
    }

    fn next(&mut self) -> Option<Record> {
        let mut head = [0; 16];
        self.input.read_exact(&mut head).ok()?;
        let mut reader = Reader::new(&head);
        let seconds = f64::from(reader.u32()?) / 1000.0;
        let (kind, channel, steam_id) = (MsgType(reader.u8()?), reader.u8()?, reader.u64()?);
        let mut body = vec![0; reader.u16()? as usize];
        self.input.read_exact(&mut body).ok()?;
        Some(Record { seconds, kind, channel, steam_id, body })
    }
}

struct Loading {
    since: f64,
    ready: bool,
}

struct Viewer {
    replay: Replay,
    own_steam_id: u64,
    next: Option<Record>,
    playing: bool,
    has_players: bool,
    began: f64,
    zero: f64,
    loading: Option<Loading>,
    asked_at: f64,
}

impl Viewer {
    /// Someone watching their own match would see their own id on another slot, and their game would take that player
    /// for itself.
    fn shown_id(&self, steam_id: u64) -> u64 {
        if steam_id != 0 && steam_id == self.own_steam_id { FIRST_STEAM_ID + 1000 } else { steam_id }
    }
}

pub struct Playback {
    source: Option<PathBuf>,
    chosen: Option<Replay>,
    viewers: HashMap<SocketAddr, Viewer>,
}

impl Playback {
    pub fn new(settings: &Settings) -> Self {
        let source = settings.replays_of.as_ref().map(|lobby| settings.replay_directory.join(lobby));
        Self { source, chosen: None, viewers: HashMap::new() }
    }

    pub fn is_on(&self) -> bool {
        self.source.is_some()
    }

    fn files(&self) -> Vec<PathBuf> {
        self.source.as_deref().map(list).unwrap_or_default()
    }

    pub fn options(&self, viewer: SocketAddr) -> Option<[u8; 4]> {
        self.viewers.get(&viewer)?.replay.options
    }

    pub fn player_in(&self, viewer: SocketAddr, slot: u8) -> Option<u64> {
        let viewer = self.viewers.get(&viewer)?;
        viewer.replay.roster.iter().find(|(seat, _)| *seat == slot).map(|(_, steam_id)| viewer.shown_id(*steam_id))
    }

    pub fn viewer_ready(&mut self, viewer: SocketAddr) {
        if let Some(loading) = self.viewers.get_mut(&viewer).and_then(|viewer| viewer.loading.as_mut()) {
            loading.ready = true;
        }
    }

    pub fn viewer_moved(&mut self, from: SocketAddr, to: SocketAddr) {
        if let Some(viewer) = self.viewers.remove(&from) {
            self.viewers.insert(to, viewer);
        }
    }
}

fn label(path: &Path) -> String {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    crate::date::label(&name).unwrap_or_else(|| name.into_owned())
}

impl Lobby {
    pub(crate) fn seat_viewer(&mut self, from: SocketAddr, steam_id: u64) -> Option<u8> {
        let chosen = self.playback.chosen.take();
        let newest = || self.playback.files().iter().find_map(|path| Replay::open(path).ok());
        let replay = chosen.or_else(newest);
        let recorded: Vec<u8> = replay.iter().flat_map(|replay| &replay.roster).map(|(slot, _)| *slot).collect();
        let free = |slot: &u8| {
            let mut others = self.clients.iter().filter(|client| client.address != from);
            !recorded.contains(slot) && others.all(|client| client.slot != Some(*slot))
        };
        let slot = (0..4).rev().find(free)?;
        self.playback.viewers.remove(&from);
        if let Some(replay) = replay {
            let viewer = Viewer {
                replay,
                own_steam_id: steam_id,
                next: None,
                playing: false,
                has_players: false,
                began: 0.0,
                zero: 0.0,
                loading: None,
                asked_at: f64::NEG_INFINITY,
            };
            self.playback.viewers.insert(from, viewer);
        }
        Some(slot)
    }

    pub(crate) fn begin_playback(&mut self, to: SocketAddr) {
        let now = self.now;
        let Some(viewer) = self.playback.viewers.get_mut(&to) else {
            return self.tell(to, "No replays recorded yet.");
        };
        if viewer.playing {
            return;
        }
        let players: Vec<_> = if std::mem::replace(&mut viewer.has_players, true) {
            vec![]
        } else {
            viewer.replay.roster.iter().map(|(slot, steam_id)| (*slot, viewer.shown_id(*steam_id))).collect()
        };
        viewer.next = viewer.replay.next();
        (viewer.playing, viewer.began, viewer.zero, viewer.loading) = (true, now, now, None);
        let name = label(&viewer.replay.path);
        for (slot, steam_id) in players {
            let mut body = Writer::default();
            body.u8(slot).bytes(&[0; 29]);
            self.send(to, Packet::new(MsgType::CLIENT_SPAWNED, &body.finish()).from_user(steam_id));
        }
        self.tell(to, &format!("Replay {name} UTC. {KEYS}"));
    }

    pub(crate) fn tick_playback(&mut self) {
        let clients = &self.clients;
        self.playback.viewers.retain(|address, _| clients.at(*address).is_some());
        let viewers: Vec<_> = self.playback.viewers.keys().copied().collect();
        for viewer in viewers {
            self.play(viewer);
        }
    }

    /// The recording opens with messages for the plugin's own socket, so it waits until that address is known. While
    /// the viewer's game loads a map, recorded time stands still, and the round after it keeps its timing.
    fn play(&mut self, address: SocketAddr) {
        let now = self.now;
        let plugin = self.clients.at(address).and_then(|client| client.plugin);
        let Some(viewer) = self.playback.viewers.get_mut(&address).filter(|viewer| viewer.playing) else { return };
        if viewer.next.as_ref().is_some_and(|next| next.seconds < 1.0)
            && plugin.is_none()
            && now - viewer.began < LONGEST_WAIT_FOR_PLUGIN
        {
            viewer.zero = now;
            return;
        }
        if let Some(loading) = viewer.loading.take_if(|loading| loading.ready || now - loading.since >= LONGEST_LOAD) {
            viewer.zero += now - loading.since;
        }
        let mut due = Vec::new();
        while viewer.loading.is_none() && due.len() < MOST_AT_ONCE {
            let elapsed = now - viewer.zero;
            let Some(mut record) = viewer.next.take_if(|next| next.seconds <= elapsed) else { break };
            viewer.next = viewer.replay.next();
            record.steam_id = viewer.shown_id(record.steam_id);
            if record.kind == MsgType::CLIENT_JOINED && record.body.len() >= 9 {
                let joined = u64::from_le_bytes(record.body[1..9].try_into().expect("8 bytes"));
                record.body[1..9].copy_from_slice(&viewer.shown_id(joined).to_le_bytes());
            }
            if record.kind == MsgType::MAP_CHANGE {
                viewer.loading = Some(Loading { since: now, ready: false });
            }
            due.push(record);
        }
        let finished = viewer.next.is_none();
        viewer.playing = !finished;
        for record in due {
            let to = if record.kind.is_plugin_socket() { plugin } else { Some(address) };
            if let Some(to) = to {
                let packet = Packet::new(record.kind, &record.body).from_user(record.steam_id);
                self.send(to, packet.on(record.channel));
            }
        }
        if finished {
            self.tell(address, &format!("Replay finished. {KEYS}"));
        }
    }

    pub(crate) fn viewer_hello(&mut self, from: SocketAddr, body: &[u8]) {
        const LIST: u8 = 1;
        const PLAY: u8 = 2;
        const RESTART: u8 = 3;
        let mut reader = Reader::new(body);
        let (Some(steam_id), Some(key), Some(argument)) = (reader.u64(), reader.u8(), reader.u8()) else { return };
        let own = |client: &&mut crate::clients::Client| {
            let known = !client.plugin_proven || client.plugin == Some(from);
            client.joined() && client.spectator && client.steam_id == steam_id && known
        };
        let Some(client) = self.clients.iter_mut().find(own) else { return };
        client.plugin = Some(from);
        client.last_seen = self.now;
        let address = client.address;
        let now = self.now;
        let Some(viewer) = self.playback.viewers.get_mut(&address) else { return };
        if key == 0 || now - viewer.asked_at < 0.5 {
            return;
        }
        viewer.asked_at = now;
        match key {
            LIST => self.playback_command(address, "/replays", ""),
            PLAY => self.playback_command(address, "/play", &argument.to_string()),
            RESTART => self.playback_command(address, "/restart", ""),
            _ => {}
        }
    }

    pub(crate) fn playback_command(&mut self, from: SocketAddr, command: &str, argument: &str) {
        let files = self.playback.files();
        if files.is_empty() {
            return self.tell(from, "No replays recorded yet.");
        }
        match command {
            "/replays" | "/list" => {
                let names: Vec<_> = files
                    .iter()
                    .take(9)
                    .enumerate()
                    .map(|(index, path)| format!("{}) {}", index + 1, label(path)))
                    .collect();
                self.tell(from, &format!("Replays (UTC): {}", names.join("  ")));
            }
            "/play" | "/watch" => {
                let number: usize = argument.parse().unwrap_or(0);
                if let Some(path) = number.checked_sub(1).and_then(|index| files.get(index)) {
                    return self.watch(from, path, number);
                }
                let text = format!("There are {} replays: pick 1-{} (L lists them).", files.len(), files.len().min(9));
                self.tell(from, &text);
            }
            "/restart" => {
                let current = self.playback.viewers.get(&from).map(|viewer| viewer.replay.path.clone());
                let path = current.unwrap_or_else(|| files[0].clone());
                match Replay::open(&path) {
                    Ok(replay) => self.switch_replay(from, replay),
                    Err(_) => self.tell(from, "Nothing to restart."),
                }
            }
            _ => self.tell(from, &format!("Replay lobby. {KEYS}")),
        }
    }

    fn watch(&mut self, from: SocketAddr, path: &Path, number: usize) {
        let Ok(replay) = Replay::open(path) else { return self.tell(from, "Couldn't open that replay.") };
        let same_players = self.playback.viewers.get(&from).is_some_and(|viewer| viewer.replay.roster == replay.roster);
        if same_players {
            return self.switch_replay(from, replay);
        }
        self.playback.chosen = Some(replay);
        let text =
            format!("Replay {number} has different players: leave and rejoin this lobby to watch it (it's selected).");
        self.tell(from, &text);
    }

    fn switch_replay(&mut self, from: SocketAddr, replay: Replay) {
        if let Some(viewer) = self.playback.viewers.get_mut(&from) {
            viewer.replay = replay;
            viewer.playing = false;
        }
        self.begin_playback(from);
    }
}
