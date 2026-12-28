use std::io;
use std::path::Path;
use std::time::Instant;

use sf_protocol::{MsgType, Packet};

#[derive(Debug)]
pub struct Replay {
    records: Vec<(f64, Vec<u8>)>,
    next: usize,
    started: Option<Instant>,
}

impl Replay {
    pub fn open(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let bytes = std::fs::read(path)?;
        if bytes.starts_with(&[0x1f, 0x8b]) {
            return Err(io::Error::other("compressed replays are not supported yet").into());
        }
        let magic_end =
            bytes.iter().position(|byte| *byte == b'\n').ok_or_else(|| io::Error::other("replay has no header"))?;
        if &bytes[..magic_end] != b"SFRP1" {
            return Err(io::Error::other("not a replay").into());
        }
        let header_end = bytes[magic_end + 1..]
            .iter()
            .position(|byte| *byte == b'\n')
            .map(|position| magic_end + 1 + position)
            .ok_or_else(|| io::Error::other("replay has no header"))?;
        let mut pos = header_end + 1;
        let mut records = Vec::new();
        while pos < bytes.len() {
            if pos + 16 > bytes.len() {
                return Err(io::Error::other("replay ends in a record head").into());
            }
            let seconds = u32::from_le_bytes(bytes[pos..pos + 4].try_into().expect("four bytes")) as f64 / 1000.0;
            let kind = MsgType(bytes[pos + 4]);
            let channel = bytes[pos + 5];
            let steam_id = u64::from_le_bytes(bytes[pos + 6..pos + 14].try_into().expect("eight bytes"));
            let length = u16::from_le_bytes(bytes[pos + 14..pos + 16].try_into().expect("two bytes")) as usize;
            pos += 16;
            if pos + length > bytes.len() {
                return Err(io::Error::other("replay ends in a record body").into());
            }
            let packet = Packet::new(kind, &bytes[pos..pos + length]).from_user(steam_id).on(channel);
            records.push((seconds, packet.encode(0)));
            pos += length;
        }
        Ok(Self { records, next: 0, started: None })
    }

    pub fn step(&mut self) -> Vec<Vec<u8>> {
        let started = *self.started.get_or_insert_with(Instant::now);
        let elapsed = started.elapsed().as_secs_f64();
        let mut due = Vec::new();
        while self.next < self.records.len() && self.records[self.next].0 <= elapsed {
            due.push(self.records[self.next].1.clone());
            self.next += 1;
        }
        due
    }

    pub fn restart(&mut self) {
        self.next = 0;
        self.started = None;
    }

    pub fn finished(&self) -> bool {
        self.next >= self.records.len()
    }
}

#[cfg(test)]
mod tests {
    use sf_protocol::{MsgType, Packet};

    use super::Replay;

    fn replay_file() -> (std::path::PathBuf, Vec<u8>) {
        let body = [1, 2, 3];
        let packet = Packet::new(MsgType::MAP_CHANGE, &body).from_user(7).on(2);
        let mut bytes = b"SFRP1\ntest header\n".to_vec();
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.push(MsgType::MAP_CHANGE.0);
        bytes.push(2);
        bytes.extend_from_slice(&7_u64.to_le_bytes());
        bytes.extend_from_slice(&3_u16.to_le_bytes());
        bytes.extend_from_slice(&body);
        let path = std::env::temp_dir().join(format!("sf-replay-{}.sfrp", std::process::id()));
        std::fs::write(&path, &bytes).expect("write replay");
        (path, packet.encode(0))
    }

    #[test]
    fn a_recorded_packet_plays_back() {
        let (path, expected) = replay_file();
        let mut replay = Replay::open(&path).expect("replay opens");
        assert!(!replay.finished());
        assert_eq!(replay.step(), vec![expected]);
        assert!(replay.finished());
        replay.restart();
        assert!(!replay.finished());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_bad_magic_fails_clearly() {
        let path = std::env::temp_dir().join(format!("sf-bad-replay-{}.sfrp", std::process::id()));
        std::fs::write(&path, b"NOPE\nheader\n").expect("write replay");
        let error = Replay::open(&path).expect_err("bad magic fails");
        assert!(error.to_string().contains("not a replay"), "{error}");
        let _ = std::fs::remove_file(path);
    }
}
