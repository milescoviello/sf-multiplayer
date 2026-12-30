#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClientStats {
    pub kills: u32,
    pub deaths: u32,
    pub points: u32,
}

impl ClientStats {
    pub fn add_kill(&mut self) {
        self.kills = self.kills.wrapping_add(1);
    }

    pub fn add_death(&mut self) {
        self.deaths = self.deaths.wrapping_add(1);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
