pub const DEFAULT: u8 = 0;
pub const EVENTS: u8 = 1;
pub const OBJECT_UPDATE: u8 = 10;
pub const OBJECT_EVENT: u8 = 11;

pub fn player_update(slot: u8) -> u8 {
    slot * 2 + 2
}

pub fn player_event(slot: u8) -> u8 {
    slot * 2 + 3
}

pub fn slot_of(channel: u8) -> Option<u8> {
    channel.checked_sub(2).map(|offset| offset / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_map_back_to_their_slot() {
        for slot in 0..4 {
            assert_eq!(slot_of(player_update(slot)), Some(slot));
            assert_eq!(slot_of(player_event(slot)), Some(slot));
        }
        assert_eq!(slot_of(DEFAULT), None);
        assert_eq!(slot_of(EVENTS), None);
    }
}
