#[derive(Clone, Copy, Debug)]
pub struct BlockAnimation {
    pub is_blocking: bool,
    pub block_power: f32,
    currently_blocking: bool,
}

impl Default for BlockAnimation {
    fn default() -> Self {
        Self { is_blocking: false, block_power: 1.0, currently_blocking: false }
    }
}

impl BlockAnimation {
    pub(crate) fn update(&mut self, seconds: f32) {
        const LOST_PER_SECOND: f32 = 0.5;
        const WON_PER_SECOND: f32 = 0.3;
        const LOST_AT_THE_END: f32 = 0.3;
        const LEAST_POWER: f32 = 0.3;
        if self.is_blocking {
            self.currently_blocking = true;
            self.block_power -= seconds * LOST_PER_SECOND;
        } else {
            self.block_power += seconds * WON_PER_SECOND;
            if std::mem::take(&mut self.currently_blocking) {
                self.block_power -= LOST_AT_THE_END;
            }
        }
        self.block_power = self.block_power.clamp(LEAST_POWER, 1.0);
    }
}
