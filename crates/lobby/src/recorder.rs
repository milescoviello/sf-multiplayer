use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use sf_protocol::wire::Writer;
use sf_protocol::{MsgType, Packet};

use crate::lobby::Lobby;
use crate::settings::Settings;

pub const MAGIC: &str = "SFRP1";
pub const EXTENSION: &str = "sfrp";
const UNFINISHED: &str = "part";
const LONGEST: f64 = 30.0 * 60.0;
const MOST_FILES: usize = 30;

struct Recording {
    file: BufWriter<File>,
    path: PathBuf,
    started: f64,
}

pub struct Recorder {
    enabled: bool,
    directory: PathBuf,
    most_bytes: u64,
    current: Option<Recording>,
}

fn belongs_in_a_replay(kind: MsgType) -> bool {
    !matches!(kind, MsgType::PLAYER_TALKED | MsgType::OPTIONS_CHANGED)
}

impl Recorder {
    pub fn new(settings: &Settings) -> Self {
        let directory = settings.replay_directory.join(&settings.code);
        let enabled = settings.record && settings.replays_of.is_none();
        if enabled {
            keep_unfinished(&directory);
        }
        Self { enabled, directory, most_bytes: settings.replay_megabytes << 20, current: None }
    }

    fn start(&mut self, now: f64, unix: u32, header: &str) -> io::Result<()> {
        fs::create_dir_all(&self.directory)?;
        let stamp = crate::date::stamp(unix);
        let names = std::iter::once(stamp.clone()).chain((2..).map(|copy| format!("{stamp}-{copy}")));
        let paths = names.map(|name| self.directory.join(format!("{name}.{EXTENSION}")));
        let free = |path: &PathBuf| !path.exists() && !unfinished(path).exists();
        let path = paths.into_iter().find(free).ok_or_else(|| io::Error::other("no free replay name"))?;
        let mut file = BufWriter::with_capacity(1 << 16, File::create(unfinished(&path))?);
        writeln!(file, "{MAGIC}\n{header}")?;
        self.current = Some(Recording { file, path, started: now });
        self.prune()
    }

    pub fn record(&mut self, now: f64, packet: &Packet) {
        let Some(recording) = &mut self.current else { return };
        let Ok(length) = u16::try_from(packet.body.len()) else { return };
        if !belongs_in_a_replay(packet.kind) {
            return;
        }
        let mut out = Writer::with_capacity(16 + packet.body.len());
        out.u32(((now - recording.started) * 1000.0) as u32).u8(packet.kind.0).u8(packet.channel);
        out.u64(packet.steam_id).u16(length).bytes(packet.body);
        if let Err(error) = recording.file.write_all(&out.finish()) {
            eprintln!("replay {}: {error}, recording stopped", recording.path.display());
            self.current = None;
        }
    }

    pub fn stop(&mut self) {
        let Some(mut recording) = self.current.take() else { return };
        let done = recording.file.flush().and_then(|()| fs::rename(unfinished(&recording.path), &recording.path));
        if let Err(error) = done {
            eprintln!("replay {}: {error}", recording.path.display());
        }
    }

    fn is_long(&self, now: f64) -> bool {
        self.current.as_ref().is_some_and(|recording| now - recording.started > LONGEST)
    }

    fn prune(&self) -> io::Result<()> {
        let mut total = 0;
        for (index, path) in list(&self.directory).into_iter().enumerate() {
            total += fs::metadata(&path)?.len();
            if index >= MOST_FILES || total > self.most_bytes {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

fn unfinished(path: &Path) -> PathBuf {
    path.with_extension(format!("{EXTENSION}.{UNFINISHED}"))
}

/// A recording cut off by a restart is as complete as it will get, and plays.
fn keep_unfinished(directory: &Path) {
    let Ok(entries) = fs::read_dir(directory) else { return };
    let paths = entries.flatten().map(|entry| entry.path());
    for path in paths.filter(|path| path.extension().is_some_and(|extension| extension == UNFINISHED)) {
        if let Err(error) = fs::rename(&path, path.with_extension("")) {
            eprintln!("replay {}: {error}", path.display());
        }
    }
}

pub fn list(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(directory) else { return vec![] };
    let mut files: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == EXTENSION))
        .collect();
    files.sort_unstable_by(|a, b| b.cmp(a));
    files
}

impl Lobby {
    pub(crate) fn start_recording(&mut self) {
        if !self.recorder.enabled || self.recorder.current.is_some() {
            return;
        }
        let roster: Vec<_> =
            self.clients.in_slots().map(|(slot, client)| format!("{slot}:{}", client.steam_id)).collect();
        let options = u32::from_be_bytes(self.settings.game_options());
        let (code, scene) = (&self.settings.code, self.round.scene);
        let header = format!("lobby={code};scene={scene};options={options:08X};roster={}", roster.join(","));
        if let Err(error) = self.recorder.start(self.now, self.unix, &header) {
            eprintln!("replay in {}: {error}", self.recorder.directory.display());
        }
    }

    pub(crate) fn split_recording(&mut self) {
        let match_over = std::mem::take(&mut self.score.match_over);
        if self.recorder.current.is_some() && (match_over || self.recorder.is_long(self.now)) {
            self.recorder.stop();
            self.start_recording();
        }
    }
}
