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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceivedMessage<'a> {
    pub remote: u64,
    pub message: Message<'a>,
    pub obsolete: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub remote: u64,
    pub kind: MsgType,
    pub body: Vec<u8>,
    pub channel: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dispatch {
    Handler { kind: MsgType, body: Vec<u8>, remote: u64 },
    Response(Response),
    Ignore,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutgoingPacket {
    pub remote: u64,
    pub channel: u8,
    pub bytes: Vec<u8>,
}

pub fn read_message_buffer(
    data: &[u8],
    remote: u64,
    initialized: bool,
    last_timestamp: u32,
) -> Option<ReceivedMessage<'_>> {
    let message = read_message(data)?;
    if !should_accept_message(initialized, message.kind) {
        return None;
    }
    Some(ReceivedMessage { remote, message, obsolete: message.timestamp < last_timestamp })
}

pub trait PacketSource {
    fn read_packet(&mut self, channel: u8) -> Option<(Vec<u8>, u64)>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PollGate {
    pub initialized: bool,
    pub pause_traffic: bool,
    pub has_handler: bool,
    pub check_handler: bool,
}

pub fn check_for_packages_on_channel(
    source: &mut impl PacketSource,
    channel: u8,
    mut gate: PollGate,
    last_timestamp: u32,
) -> Result<Vec<Dispatch>, MsgType> {
    if gate.pause_traffic || (gate.check_handler && !gate.has_handler) {
        return Ok(Vec::new());
    }
    let mut dispatches = Vec::new();
    while let Some((data, remote)) = source.read_packet(channel) {
        let Some(received) = read_message_buffer(&data, remote, gate.initialized, last_timestamp) else {
            continue;
        };
        let dispatch = check_message_type(received.message.body, received.message.kind, remote)?;
        if matches!(&dispatch, Dispatch::Handler { kind, .. } if *kind == MsgType::CLIENT_INIT) {
            gate.initialized = true;
        }
        dispatches.push(dispatch);
    }
    Ok(dispatches)
}

pub fn check_for_packages_on_channel_in_main_menu(
    source: &mut impl PacketSource,
    channel: u8,
    initialized: bool,
    pause_traffic: bool,
    last_timestamp: u32,
) -> Result<Vec<Dispatch>, MsgType> {
    let gate = PollGate { initialized, pause_traffic, has_handler: true, check_handler: false };
    check_for_packages_on_channel(source, channel, gate, last_timestamp)
}

pub fn check_message_type(data: &[u8], kind: MsgType, remote: u64) -> Result<Dispatch, MsgType> {
    match kind {
        MsgType::PING if data.is_empty() => return Ok(Dispatch::Ignore),
        MsgType::PING => {
            return Ok(Dispatch::Response(Response {
                remote,
                kind: MsgType::PING_RESPONSE,
                body: data.to_vec(),
                channel: 0,
            }));
        }
        MsgType::CLIENT_REQUESTING_ACCEPTING => {
            return Ok(Dispatch::Response(Response {
                remote,
                kind: MsgType::CLIENT_ACCEPTED,
                body: Vec::new(),
                channel: 0,
            }));
        }
        MsgType::PING_RESPONSE
        | MsgType::CLIENT_JOINED
        | MsgType::CLIENT_INIT
        | MsgType::CLIENT_ACCEPTED
        | MsgType::CLIENT_REQUESTING_INDEX
        | MsgType::CLIENT_REQUESTING_TO_SPAWN
        | MsgType::CLIENT_SPAWNED
        | MsgType::MAP_CHANGE
        | MsgType::WEAPON_SPAWNED
        | MsgType::WEAPON_WAS_PICKED_UP
        | MsgType::CLIENT_REQUESTING_WEAPON_PICK_UP
        | MsgType::CLIENT_REQUEST_WEAPON_DROP
        | MsgType::WEAPON_DROPPED
        | MsgType::OBJECT_SPAWNED
        | MsgType::GROUND_WEAPONS_INIT
        | MsgType::MAP_INFO
        | MsgType::MAP_INFO_SYNC
        | MsgType::WORKSHOP_MAPS_LOADED
        | MsgType::OPTIONS_CHANGED
        | MsgType::KICK_PLAYER
        | MsgType::CLIENT_READY_UP
        | MsgType::START_MATCH => {}
        _ => return Err(kind),
    }
    Ok(Dispatch::Handler { kind, body: data.to_vec(), remote })
}

pub fn send_p2p_packet_to_user(remote: u64, data: &[u8], kind: MsgType, timestamp: u32, channel: u8) -> OutgoingPacket {
    OutgoingPacket { remote, channel, bytes: write_message(data, kind, timestamp) }
}

pub fn send_socket_p2p_packet_to_user(remote: u64, data: &[u8], kind: MsgType, channel: u8) -> OutgoingPacket {
    send_p2p_packet_to_user(remote, data, kind, u32::MAX, channel)
}

pub fn send_p2p_packet_to_server(
    lobby_owner: u64,
    data: &[u8],
    kind: MsgType,
    timestamp: u32,
    channel: Option<u8>,
) -> Result<OutgoingPacket, MsgType> {
    let channel = match channel {
        Some(channel) => channel,
        None => channel_for_msg_type(kind)?,
    };
    Ok(send_p2p_packet_to_user(lobby_owner, data, kind, timestamp, channel))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestSource {
        packets: std::collections::VecDeque<(Vec<u8>, u64)>,
        channels: Vec<u8>,
    }

    impl PacketSource for TestSource {
        fn read_packet(&mut self, channel: u8) -> Option<(Vec<u8>, u64)> {
            self.channels.push(channel);
            self.packets.pop_front()
        }
    }

    fn test_source(packet: Vec<u8>) -> TestSource {
        TestSource { packets: std::collections::VecDeque::from([(packet, 42)]), channels: Vec::new() }
    }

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

    #[test]
    fn message_buffer_applies_initialization_and_timestamp_rules() {
        let bytes = write_message(&[7, 8], MsgType::MAP_CHANGE, 10);
        let received = read_message_buffer(&bytes, 42, true, 11).expect("an initialized message");
        assert_eq!(received.remote, 42);
        assert!(received.obsolete);
        assert_eq!(received.message.body, [7, 8]);
        assert!(read_message_buffer(&bytes, 42, false, 0).is_none());
        assert!(read_message_buffer(&bytes[..4], 42, true, 0).is_none());
        for kind in [MsgType::CLIENT_INIT, MsgType::CLIENT_ACCEPTED] {
            let bytes = write_message(&[], kind, 10);
            assert!(read_message_buffer(&bytes, 42, false, 0).is_some());
        }
    }

    #[test]
    fn dispatch_matches_every_game_switch_branch() {
        assert_eq!(
            check_message_type(&[1, 2], MsgType::PING, 42),
            Ok(Dispatch::Response(Response { remote: 42, kind: MsgType::PING_RESPONSE, body: vec![1, 2], channel: 0 }))
        );
        assert_eq!(check_message_type(&[], MsgType::PING, 42), Ok(Dispatch::Ignore));
        assert_eq!(
            check_message_type(&[], MsgType::CLIENT_REQUESTING_ACCEPTING, 42),
            Ok(Dispatch::Response(Response {
                remote: 42,
                kind: MsgType::CLIENT_ACCEPTED,
                body: Vec::new(),
                channel: 0,
            }))
        );
        for kind in [
            MsgType::PING_RESPONSE,
            MsgType::CLIENT_JOINED,
            MsgType::CLIENT_INIT,
            MsgType::CLIENT_ACCEPTED,
            MsgType::CLIENT_REQUESTING_INDEX,
            MsgType::CLIENT_REQUESTING_TO_SPAWN,
            MsgType::CLIENT_SPAWNED,
            MsgType::MAP_CHANGE,
            MsgType::WEAPON_SPAWNED,
            MsgType::WEAPON_WAS_PICKED_UP,
            MsgType::CLIENT_REQUESTING_WEAPON_PICK_UP,
            MsgType::CLIENT_REQUEST_WEAPON_DROP,
            MsgType::WEAPON_DROPPED,
            MsgType::OBJECT_SPAWNED,
            MsgType::GROUND_WEAPONS_INIT,
            MsgType::MAP_INFO,
            MsgType::MAP_INFO_SYNC,
            MsgType::WORKSHOP_MAPS_LOADED,
            MsgType::OPTIONS_CHANGED,
            MsgType::KICK_PLAYER,
            MsgType::CLIENT_READY_UP,
            MsgType::START_MATCH,
        ] {
            assert_eq!(check_message_type(&[3], kind, 42), Ok(Dispatch::Handler { kind, body: vec![3], remote: 42 }));
        }
        for kind in [
            MsgType::PLAYER_UPDATE,
            MsgType::OBJECT_SIMPLE_DESTRUCTION,
            MsgType::OBJECT_INVOKE_DESTRUCTION_EVENT,
            MsgType::PLAYER_FALL_OUT,
            MsgType::PLAYER_FORCE_ADDED_AND_BLOCK,
        ] {
            assert_eq!(check_message_type(&[], kind, 42), Err(kind));
        }
    }

    #[test]
    fn polling_honors_pause_handler_and_main_menu_gates() {
        let map = write_message(&[1], MsgType::MAP_CHANGE, 10);
        let init = write_message(&[], MsgType::CLIENT_INIT, 10);
        let mut gate = PollGate { initialized: true, pause_traffic: false, has_handler: true, check_handler: true };
        let mut source = test_source(map.clone());
        let dispatched = check_for_packages_on_channel(&mut source, 1, gate, 0).expect("a dispatched packet");
        assert_eq!(dispatched, vec![Dispatch::Handler { kind: MsgType::MAP_CHANGE, body: vec![1], remote: 42 }]);
        assert_eq!(source.channels, [1, 1]);
        gate.pause_traffic = true;
        let mut source = test_source(map.clone());
        assert_eq!(check_for_packages_on_channel(&mut source, 1, gate, 0), Ok(Vec::new()));
        assert_eq!(source.channels, Vec::new());
        gate.pause_traffic = false;
        gate.has_handler = false;
        let mut source = test_source(map);
        assert_eq!(check_for_packages_on_channel(&mut source, 1, gate, 0), Ok(Vec::new()));
        assert_eq!(source.channels, Vec::new());
        let mut source = test_source(init);
        let dispatched =
            check_for_packages_on_channel_in_main_menu(&mut source, 0, false, false, 0).expect("a main-menu packet");
        assert_eq!(dispatched, vec![Dispatch::Handler { kind: MsgType::CLIENT_INIT, body: Vec::new(), remote: 42 }]);
        assert_eq!(source.channels, [0, 0]);
    }

    #[test]
    fn only_client_init_unblocks_later_packets_in_the_same_poll() {
        let init = write_message(&[], MsgType::CLIENT_INIT, 10);
        let accepted = write_message(&[], MsgType::CLIENT_ACCEPTED, 10);
        let map = write_message(&[1], MsgType::MAP_CHANGE, 10);
        let gate = PollGate { initialized: false, pause_traffic: false, has_handler: true, check_handler: true };
        let mut source = TestSource {
            packets: std::collections::VecDeque::from([(init, 42), (map.clone(), 42)]),
            channels: Vec::new(),
        };
        let dispatched = check_for_packages_on_channel(&mut source, 0, gate, 0).expect("the init and map packets");
        assert_eq!(
            dispatched,
            vec![
                Dispatch::Handler { kind: MsgType::CLIENT_INIT, body: Vec::new(), remote: 42 },
                Dispatch::Handler { kind: MsgType::MAP_CHANGE, body: vec![1], remote: 42 },
            ]
        );
        let mut source =
            TestSource { packets: std::collections::VecDeque::from([(accepted, 42), (map, 42)]), channels: Vec::new() };
        let dispatched = check_for_packages_on_channel(&mut source, 0, gate, 0).expect("the accepted packet");
        assert_eq!(
            dispatched,
            vec![Dispatch::Handler { kind: MsgType::CLIENT_ACCEPTED, body: Vec::new(), remote: 42 }]
        );
    }

    #[test]
    fn send_functions_preserve_channel_and_socket_timestamp() {
        let sent = send_p2p_packet_to_user(42, &[1, 2, 3], MsgType::MAP_CHANGE, 0x0102_0304, 1);
        assert_eq!(sent.remote, 42);
        assert_eq!(sent.channel, 1);
        assert_eq!(sent.bytes, [4, 3, 2, 1, 18, 1, 2, 3]);
        let socket = send_socket_p2p_packet_to_user(42, &[1, 2, 3], MsgType::MAP_CHANGE, 1);
        assert_eq!(&socket.bytes[..5], [255, 255, 255, 255, 18]);
        let automatic = send_p2p_packet_to_server(42, &[], MsgType::MAP_CHANGE, 7, None).expect("a channel");
        assert_eq!(automatic.channel, 1);
        let overridden = send_p2p_packet_to_server(42, &[], MsgType::MAP_CHANGE, 7, Some(0)).expect("a channel");
        assert_eq!(overridden.channel, 0);
        assert_eq!(send_p2p_packet_to_server(42, &[], MsgType::PLAYER_UPDATE, 7, None), Err(MsgType::PLAYER_UPDATE));
    }
}
