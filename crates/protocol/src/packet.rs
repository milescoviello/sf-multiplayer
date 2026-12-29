use crate::MsgType;
use crate::wire::{Reader, Writer};

pub const HEADER_LEN: usize = 5;
pub const TRAILER_LEN: usize = 9;
pub const OVERHEAD: usize = HEADER_LEN + TRAILER_LEN;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet<'a> {
    pub kind: MsgType,
    pub body: &'a [u8],
    pub steam_id: u64,
    pub channel: u8,
}

impl<'a> Packet<'a> {
    pub fn new(kind: MsgType, body: &'a [u8]) -> Self {
        Self { kind, body, steam_id: 0, channel: 0 }
    }

    #[must_use]
    pub fn from_user(self, steam_id: u64) -> Self {
        Self { steam_id, ..self }
    }

    #[must_use]
    pub fn on(self, channel: u8) -> Self {
        Self { channel, ..self }
    }

    pub fn parse(datagram: &'a [u8]) -> Option<Self> {
        let body_len = datagram.len().checked_sub(OVERHEAD)?;
        let mut reader = Reader::new(datagram);
        reader.u32()?;
        let kind = MsgType(reader.u8()?);
        let body = reader.bytes(body_len)?;
        Some(Self { kind, body, steam_id: reader.u64()?, channel: reader.u8()? })
    }

    pub fn encode(&self, unix_seconds: u32) -> Vec<u8> {
        let mut out = Writer::with_capacity(OVERHEAD + self.body.len());
        out.u32(unix_seconds).u8(self.kind.0).bytes(self.body).u64(self.steam_id).u8(self.channel);
        out.finish()
    }
}

pub fn timestamp_of(datagram: &[u8]) -> Option<u32> {
    let mut reader = Reader::new(datagram);
    reader.u32()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_matches_the_game() {
        let packet = Packet::new(MsgType::MAP_CHANGE, &[255, 0, 6, 0, 0, 0]).from_user(0x0110_0001_0000_0001).on(1);
        let bytes = packet.encode(0x0102_0304);
        let expected = [4, 3, 2, 1, 18, 255, 0, 6, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0x10, 1, 1];
        assert_eq!(bytes, expected);
        assert_eq!(Packet::parse(&bytes), Some(packet));
        assert_eq!(timestamp_of(&bytes), Some(0x0102_0304));
    }

    #[test]
    fn an_empty_body_is_the_shortest_packet() {
        let bytes = Packet::new(MsgType::START_MATCH, &[]).encode(0);
        assert_eq!(bytes.len(), OVERHEAD);
        assert_eq!(Packet::parse(&bytes).map(|packet| packet.body.len()), Some(0));
        assert_eq!(Packet::parse(&bytes[1..]), None);
    }
}
