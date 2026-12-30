#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SteamId(pub u64);

impl SteamId {
    pub const UNASSIGNED: Self = Self(0);

    const INDIVIDUAL: u64 = 1;
    const GAME_SERVER: u64 = 3;
    const CLAN: u64 = 7;
    const CHAT: u64 = 8;
    const ACCOUNT_TYPES: std::ops::Range<u64> = 1..11;
    const UNIVERSES: std::ops::Range<u64> = 1..5;

    fn account_id(self) -> u64 {
        self.0 & 0xffff_ffff
    }

    fn account_instance(self) -> u64 {
        self.0 >> 32 & 0xf_ffff
    }

    fn account_type(self) -> u64 {
        self.0 >> 52 & 0xf
    }

    fn universe(self) -> u64 {
        self.0 >> 56
    }

    pub fn is_valid(self) -> bool {
        const LAST_USER_INSTANCE: u64 = 4;
        if !Self::ACCOUNT_TYPES.contains(&self.account_type()) || !Self::UNIVERSES.contains(&self.universe()) {
            return false;
        }
        match self.account_type() {
            Self::INDIVIDUAL => self.account_id() != 0 && self.account_instance() <= LAST_USER_INSTANCE,
            Self::CLAN => self.account_id() != 0 && self.account_instance() == 0,
            Self::GAME_SERVER => self.account_id() != 0,
            _ => true,
        }
    }

    pub fn is_lobby(self) -> bool {
        const LOBBY_FLAG: u64 = 0x4_0000;
        self.account_type() == Self::CHAT && self.account_instance() & LOBBY_FLAG != 0
    }
}

#[cfg(test)]
mod tests {
    use super::SteamId;

    const fn id(universe: u64, account_type: u64, instance: u64, account: u64) -> SteamId {
        SteamId(universe << 56 | account_type << 52 | instance << 32 | account)
    }

    #[test]
    fn a_user_a_server_and_a_lobby_are_told_apart() {
        assert!(id(1, 1, 1, 0xffff_ff61).is_valid() && !id(1, 1, 1, 0xffff_ff61).is_lobby());
        assert!(id(1, 8, 0x4_0000, 9).is_valid() && id(1, 8, 0x4_0000, 9).is_lobby());
        assert!(!id(1, 8, 0x8_0000, 9).is_lobby());
        for wrong in [id(1, 1, 5, 9), id(1, 1, 1, 0), id(5, 1, 1, 9), id(1, 11, 1, 9), id(1, 7, 1, 9), SteamId(0)] {
            assert!(!wrong.is_valid(), "{wrong:?}");
        }
    }
}
