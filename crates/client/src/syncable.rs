use sf_protocol::MsgType;
use sf_protocol::p2p::{PacketSource, read_message};
use sf_protocol::wire::Reader;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SyncableGate {
    pub active_and_enabled: bool,
    pub is_default: bool,
    pub listening_for_packages: bool,
    pub dont_sync_for_seconds: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Deliver { network_index: u16 },
    Ignore,
    NoRecipient,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SyncableObjectManager {
    pub last_timestamp: u32,
}

impl SyncableObjectManager {
    pub fn new(last_timestamp: u32) -> Self {
        Self { last_timestamp }
    }

    pub fn start(&mut self) {}

    pub fn update(&mut self) {}

    pub fn late_update(&mut self, source: &mut impl PacketSource, mut received: impl FnMut(MsgType, u64, &[u8], bool)) {
        self.listen_for_packages(source, 10, &mut received);
        self.listen_for_packages(source, 11, &mut received);
    }

    pub fn listen_for_packages(
        &mut self,
        source: &mut impl PacketSource,
        channel: u8,
        received: &mut impl FnMut(MsgType, u64, &[u8], bool),
    ) {
        while let Some((data, remote)) = source.read_packet(channel) {
            let Some(message) = read_message(&data) else { continue };
            if message.timestamp < self.last_timestamp {
                continue;
            }
            received(message.kind, remote, message.body, channel == 10);
        }
    }

    pub fn received_package(data: &[u8], update_package: bool, gate: Option<SyncableGate>) -> Option<Route> {
        let mut reader = Reader::new(data);
        let network_index = reader.u16()?;
        let Some(gate) = gate else { return Some(Route::NoRecipient) };
        if gate.active_and_enabled
            && !gate.is_default
            && gate.listening_for_packages
            && !(update_package && gate.dont_sync_for_seconds > 0.0)
        {
            Some(Route::Deliver { network_index })
        } else {
            Some(Route::Ignore)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, VecDeque};

    use sf_protocol::p2p::write_message;

    use super::*;

    struct TestSource {
        packets: HashMap<u8, VecDeque<(Vec<u8>, u64)>>,
    }

    impl TestSource {
        fn from_packets(packets: impl IntoIterator<Item = (u8, Vec<u8>, u64)>) -> Self {
            let mut by_channel: HashMap<u8, VecDeque<(Vec<u8>, u64)>> = HashMap::new();
            for (channel, data, remote) in packets {
                by_channel.entry(channel).or_default().push_back((data, remote));
            }
            Self { packets: by_channel }
        }
    }

    impl PacketSource for TestSource {
        fn read_packet(&mut self, channel: u8) -> Option<(Vec<u8>, u64)> {
            self.packets.get_mut(&channel)?.pop_front()
        }
    }

    fn message(kind: MsgType, timestamp: u32, body: &[u8]) -> Vec<u8> {
        write_message(body, kind, timestamp)
    }

    #[test]
    fn received_package_applies_recipient_and_gate_rules() {
        let data = [0x34, 0x12];
        let gate = SyncableGate {
            active_and_enabled: true,
            is_default: false,
            listening_for_packages: true,
            dont_sync_for_seconds: 0.0,
        };
        assert_eq!(
            SyncableObjectManager::received_package(&data, false, Some(gate)),
            Some(Route::Deliver { network_index: 0x1234 })
        );
        let delayed = SyncableGate { dont_sync_for_seconds: 0.1, ..gate };
        assert_eq!(SyncableObjectManager::received_package(&data, true, Some(delayed)), Some(Route::Ignore));
        assert_eq!(
            SyncableObjectManager::received_package(&data, false, Some(delayed)),
            Some(Route::Deliver { network_index: 0x1234 })
        );
        assert_eq!(
            SyncableObjectManager::received_package(&data, false, Some(SyncableGate { is_default: true, ..gate })),
            Some(Route::Ignore)
        );
        assert_eq!(
            SyncableObjectManager::received_package(
                &data,
                false,
                Some(SyncableGate { listening_for_packages: false, ..gate })
            ),
            Some(Route::Ignore)
        );
        assert_eq!(
            SyncableObjectManager::received_package(
                &data,
                false,
                Some(SyncableGate { active_and_enabled: false, ..gate })
            ),
            Some(Route::Ignore)
        );
        assert_eq!(SyncableObjectManager::received_package(&data, false, None), Some(Route::NoRecipient));
        assert_eq!(SyncableObjectManager::received_package(&[1], false, Some(gate)), None);
    }

    #[test]
    fn late_update_reads_both_channels_and_drops_obsolete_packets() {
        let old = message(MsgType::MAP_CHANGE, 99, &[1]);
        let current = message(MsgType::OBJECT_UPDATE, 100, &[0x34, 0x12]);
        let event = message(MsgType::PLAYER_FORCE_ADDED, 100, &[2]);
        let mut source = TestSource::from_packets([(10, old, 42), (10, current, 42), (11, event, 42)]);
        let mut manager = SyncableObjectManager::new(100);
        let mut seen = Vec::new();
        manager.late_update(&mut source, |kind, remote, body, update| {
            seen.push((kind, remote, body.to_vec(), update));
        });
        assert_eq!(
            seen,
            vec![
                (MsgType::OBJECT_UPDATE, 42, vec![0x34, 0x12], true),
                (MsgType::PLAYER_FORCE_ADDED, 42, vec![2], false),
            ]
        );
    }
}
