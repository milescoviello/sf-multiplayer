use crate::wire::{Reader, Writer};

/// No game packet can start with this: byte 4 is where a game packet has its message type, and `R` (82) isn't one.
pub const MAGIC: [u8; 8] = *b"SFRTR\0\0\x01";
pub const MAX_CODE_LEN: usize = 16;
pub const MAX_DIAG_TEXT: usize = 400;
const MIN_REQUEST_LEN: usize = 14;

const OP_SELECT: u8 = 0x01;
const OP_LEAVE: u8 = 0x02;
const OP_LIST: u8 = 0x03;
const OP_CREATE: u8 = 0x04;
const OP_RESTART: u8 = 0x05;
const OP_BIND: u8 = 0x06;
const OP_DIAG: u8 = 0x07;
const OP_ACK: u8 = 0x81;
const OP_LIST_REPLY: u8 = 0x83;
const OP_CONTROL_ACK: u8 = 0x84;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Select,
    Leave,
    List,
    Create,
    Restart,
    Bind,
    Diag,
}

impl Op {
    fn from_byte(byte: u8) -> Option<Self> {
        Some(match byte {
            OP_SELECT => Self::Select,
            OP_LEAVE => Self::Leave,
            OP_LIST => Self::List,
            OP_CREATE => Self::Create,
            OP_RESTART => Self::Restart,
            OP_BIND => Self::Bind,
            OP_DIAG => Self::Diag,
            _ => return None,
        })
    }

    fn byte(self) -> u8 {
        match self {
            Self::Select => OP_SELECT,
            Self::Leave => OP_LEAVE,
            Self::List => OP_LIST,
            Self::Create => OP_CREATE,
            Self::Restart => OP_RESTART,
            Self::Bind => OP_BIND,
            Self::Diag => OP_DIAG,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request<'a> {
    pub op: Op,
    pub code: String,
    pub nonce: u32,
    tail: &'a [u8],
}

pub fn is_control(datagram: &[u8]) -> bool {
    datagram.len() >= MIN_REQUEST_LEN && datagram.starts_with(&MAGIC)
}

impl<'a> Request<'a> {
    pub fn new(op: Op, code: &str, nonce: u32) -> Self {
        Self { op, code: code.to_owned(), nonce, tail: &[] }
    }

    pub fn parse(datagram: &'a [u8]) -> Option<Self> {
        if !is_control(datagram) {
            return None;
        }
        let mut reader = Reader::new(&datagram[MAGIC.len()..]);
        let op = Op::from_byte(reader.u8()?)?;
        let code_len = reader.u8()? as usize;
        if code_len > MAX_CODE_LEN {
            return None;
        }
        let code = String::from_utf8_lossy(reader.bytes(code_len)?).trim().to_ascii_uppercase();
        let nonce = reader.u32()?;
        Some(Self { op, code, nonce, tail: reader.rest() })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer::with_capacity(MIN_REQUEST_LEN + self.code.len() + self.tail.len());
        out.bytes(&MAGIC).u8(self.op.byte()).u8(self.code.len() as u8).bytes(self.code.as_bytes());
        out.u32(self.nonce).bytes(self.tail);
        out.finish()
    }

    pub fn diag_text(&self) -> String {
        let shown = &self.tail[..self.tail.len().min(MAX_DIAG_TEXT)];
        shown.iter().map(|&byte| if (0x20..=0x7e).contains(&byte) { byte as char } else { '?' }).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LobbyEntry {
    pub code: String,
    pub players: u8,
    pub capacity: u8,
}

fn reply(op: u8, status: u8, nonce: u32) -> Vec<u8> {
    let mut out = Writer::with_capacity(MIN_REQUEST_LEN);
    out.bytes(&MAGIC).u8(op).u8(status).u32(nonce);
    out.finish()
}

pub fn accepted_select_ack(datagram: &[u8]) -> Option<bool> {
    if !is_control(datagram) {
        return None;
    }
    let mut reader = Reader::new(&datagram[MAGIC.len()..]);
    if reader.u8()? != OP_ACK {
        return None;
    }
    Some(reader.u8()? == 0)
}

pub fn select_ack(nonce: u32, found: bool) -> Vec<u8> {
    reply(OP_ACK, u8::from(!found), nonce)
}

pub fn control_ack(nonce: u32, accepted: bool) -> Vec<u8> {
    reply(OP_CONTROL_ACK, u8::from(!accepted), nonce)
}

pub fn list_reply(nonce: u32, lobbies: &[LobbyEntry]) -> Vec<u8> {
    let shown = &lobbies[..lobbies.len().min(u8::MAX as usize)];
    let mut out = Writer::with_capacity(MIN_REQUEST_LEN + shown.len() * (MAX_CODE_LEN + 3));
    out.bytes(&MAGIC).u8(OP_LIST_REPLY).u32(nonce).u8(shown.len() as u8);
    for lobby in shown {
        let code = &lobby.code.as_bytes()[..lobby.code.len().min(MAX_CODE_LEN)];
        out.u8(code.len() as u8).bytes(code).u8(lobby.players).u8(lobby.capacity);
    }
    out.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MsgType, Packet};

    #[test]
    fn a_request_round_trips() {
        let request = Request::new(Op::Select, "AB12", 0xDEAD_BEEF);
        let bytes = request.encode();
        assert_eq!(bytes, b"SFRTR\0\0\x01\x01\x04AB12\xEF\xBE\xAD\xDE");
        assert_eq!(Request::parse(&bytes), Some(request));
    }

    #[test]
    fn game_packets_are_never_control() {
        for kind in 0..=57 {
            let bytes = Packet::new(MsgType(kind), &[0; 18]).encode(1_769_000_000);
            assert!(!is_control(&bytes), "message type {kind}");
        }
        assert!(!is_control(&[0; 32]));
    }

    #[test]
    fn truncated_requests_are_refused() {
        assert_eq!(Request::parse(&MAGIC), None);
        let mut truncated = MAGIC.to_vec();
        truncated.extend([OP_SELECT, 8, b'A', b'B', b'C', b'D']);
        assert_eq!(Request::parse(&truncated), None);
        let mut long_code = MAGIC.to_vec();
        long_code.extend([OP_SELECT, 17]);
        long_code.extend([b'A'; 21]);
        assert_eq!(Request::parse(&long_code), None);
    }

    #[test]
    fn acks_carry_status_then_nonce() {
        assert_eq!(select_ack(0x0102_0304, false), b"SFRTR\0\0\x01\x81\x01\x04\x03\x02\x01");
        assert_eq!(control_ack(7, true), b"SFRTR\0\0\x01\x84\x00\x07\0\0\0");
    }

    #[test]
    fn the_list_names_every_lobby() {
        let lobbies = [
            LobbyEntry { code: "COMP".into(), players: 1, capacity: 2 },
            LobbyEntry { code: "MAIN".into(), players: 0, capacity: 4 },
        ];
        assert_eq!(list_reply(42, &lobbies), b"SFRTR\0\0\x01\x83\x2A\0\0\0\x02\x04COMP\x01\x02\x04MAIN\0\x04");
    }

    #[test]
    fn diag_text_is_printable_and_bounded() {
        let mut bytes = Request::new(Op::Diag, "MAIN", 7).encode();
        bytes.extend(b"join stalled\n\x01ok");
        assert_eq!(Request::parse(&bytes).unwrap().diag_text(), "join stalled??ok");
        bytes.extend([b'x'; MAX_DIAG_TEXT]);
        assert_eq!(Request::parse(&bytes).unwrap().diag_text().len(), MAX_DIAG_TEXT);
        assert_eq!(Request::new(Op::Diag, "", 1).diag_text(), "");
    }
}
