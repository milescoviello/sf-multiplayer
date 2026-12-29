use crate::MsgType;
use crate::wire::{Reader, Writer};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Message<'a> {
    pub timestamp: u32,
    pub kind: MsgType,
    pub body: &'a [u8],
}

pub fn channel_for_msg_type(kind: MsgType) -> Result<u8, MsgType> {
    match kind {
        MsgType::PING
        | MsgType::PING_RESPONSE
        | MsgType::CLIENT_INIT
        | MsgType::CLIENT_JOINED
        | MsgType::CLIENT_REQUESTING_INDEX
        | MsgType::CLIENT_REQUESTING_TO_SPAWN
        | MsgType::CLIENT_SPAWNED
        | MsgType::MAP_INFO_SYNC
        | MsgType::PLAYER_FORCE_ADDED_AND_BLOCK => Ok(0),
        MsgType::MAP_CHANGE
        | MsgType::WEAPON_SPAWNED
        | MsgType::WEAPON_WAS_PICKED_UP
        | MsgType::CLIENT_REQUESTING_WEAPON_PICK_UP
        | MsgType::CLIENT_REQUEST_WEAPON_DROP
        | MsgType::WEAPON_DROPPED
        | MsgType::OBJECT_SPAWNED
        | MsgType::OBJECT_SIMPLE_DESTRUCTION
        | MsgType::OBJECT_INVOKE_DESTRUCTION_EVENT
        | MsgType::GROUND_WEAPONS_INIT
        | MsgType::MAP_INFO
        | MsgType::PLAYER_FALL_OUT
        | MsgType::OPTIONS_CHANGED
        | MsgType::KICK_PLAYER
        | MsgType::CLIENT_ACCEPTED
        | MsgType::CLIENT_REQUESTING_ACCEPTING
        | MsgType::CLIENT_READY_UP
        | MsgType::START_MATCH
        | MsgType::WORKSHOP_MAPS_LOADED => Ok(1),
        _ => Err(kind),
    }
}

pub fn write_message(data: &[u8], kind: MsgType, timestamp: u32) -> Vec<u8> {
    let mut out = Writer::with_capacity(data.len() + 5);
    out.u32(timestamp).u8(kind.0).bytes(data);
    out.finish()
}

pub fn read_message(data: &[u8]) -> Option<Message<'_>> {
    let mut reader = Reader::new(data);
    let timestamp = reader.u32()?;
    let kind = MsgType(reader.u8()?);
    let body = reader.bytes(data.len().checked_sub(5)?)?;
    Some(Message { timestamp, kind, body })
}

pub fn should_accept_message(initialized: bool, kind: MsgType) -> bool {
    initialized || matches!(kind, MsgType::CLIENT_INIT | MsgType::CLIENT_ACCEPTED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_mapping_matches_the_game() {
        for kind in [
            MsgType::PING,
            MsgType::PING_RESPONSE,
            MsgType::CLIENT_INIT,
            MsgType::CLIENT_JOINED,
            MsgType::CLIENT_REQUESTING_INDEX,
            MsgType::CLIENT_REQUESTING_TO_SPAWN,
            MsgType::CLIENT_SPAWNED,
            MsgType::MAP_INFO_SYNC,
            MsgType::PLAYER_FORCE_ADDED_AND_BLOCK,
        ] {
            assert_eq!(channel_for_msg_type(kind), Ok(0), "{kind:?}");
        }
        for kind in [
            MsgType::MAP_CHANGE,
            MsgType::WEAPON_SPAWNED,
            MsgType::WEAPON_WAS_PICKED_UP,
            MsgType::CLIENT_REQUESTING_WEAPON_PICK_UP,
            MsgType::CLIENT_REQUEST_WEAPON_DROP,
            MsgType::WEAPON_DROPPED,
            MsgType::OBJECT_SPAWNED,
            MsgType::OBJECT_SIMPLE_DESTRUCTION,
            MsgType::OBJECT_INVOKE_DESTRUCTION_EVENT,
            MsgType::GROUND_WEAPONS_INIT,
            MsgType::MAP_INFO,
            MsgType::PLAYER_FALL_OUT,
            MsgType::OPTIONS_CHANGED,
            MsgType::KICK_PLAYER,
            MsgType::CLIENT_ACCEPTED,
            MsgType::CLIENT_REQUESTING_ACCEPTING,
            MsgType::CLIENT_READY_UP,
            MsgType::START_MATCH,
            MsgType::WORKSHOP_MAPS_LOADED,
        ] {
            assert_eq!(channel_for_msg_type(kind), Ok(1), "{kind:?}");
        }
        for kind in [MsgType::PLAYER_UPDATE, MsgType::OBJECT_HELLO, MsgType::WORLD_STATE_SNAPSHOT] {
            assert_eq!(channel_for_msg_type(kind), Err(kind));
        }
    }

    #[test]
    fn message_buffer_round_trip_uses_the_game_layout() {
        let bytes = write_message(&[1, 2, 3], MsgType::MAP_CHANGE, 0x0102_0304);
        assert_eq!(bytes, [4, 3, 2, 1, 18, 1, 2, 3]);
        let message = read_message(&bytes).expect("a P2P message");
        assert_eq!(message.timestamp, 0x0102_0304);
        assert_eq!(message.kind, MsgType::MAP_CHANGE);
        assert_eq!(message.body, [1, 2, 3]);
        assert!(read_message(&bytes[..4]).is_none());
        assert!(read_message(&[]).is_none());
    }

    #[test]
    fn initialization_gate_only_allows_client_init_and_accepted() {
        assert!(!should_accept_message(false, MsgType::PING));
        assert!(should_accept_message(false, MsgType::CLIENT_INIT));
        assert!(should_accept_message(false, MsgType::CLIENT_ACCEPTED));
        assert!(should_accept_message(true, MsgType::PING));
    }
}
