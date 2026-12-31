use sf_physics::script::lerp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    OfTheFiles,
    OfThePlayer,
    White,
}

#[derive(Clone, Copy, Debug)]
pub struct BlockAnimation {
    pub is_blocking: bool,
    pub block_power: f32,
    pub is_shown: bool,
    pub tint: Tint,
    pub fill_amounts: [f32; 2],
    pub times_begun: u32,
    currently_blocking: bool,
    since_block_start: f32,
    blink_counter: f32,
}

impl Default for BlockAnimation {
    fn default() -> Self {
        Self {
            is_blocking: false,
            block_power: 1.0,
            is_shown: true,
            tint: Tint::OfTheFiles,
            fill_amounts: [0.125, 0.154],
            times_begun: 0,
            currently_blocking: false,
            since_block_start: 1.0,
            blink_counter: 0.0,
        }
    }
}

impl BlockAnimation {
    pub(crate) fn update(&mut self, seconds: f32) {
        const LOST_PER_SECOND: f64 = 0.5;
        const WON_PER_SECOND: f64 = 0.3_f32 as f64;
        const LOST_AT_THE_END: f64 = 0.3_f32 as f64;
        const LEAST_POWER: f32 = 0.3;
        const FILLED_AT_FULL_POWER: f32 = 0.11;
        const FILLS_PER_SECOND: f32 = 10.0;
        let power = |power: f32, change: f64| (f64::from(power) + change) as f32;
        self.is_shown = self.is_blocking;
        if self.is_blocking {
            if !std::mem::replace(&mut self.currently_blocking, true) {
                self.since_block_start = 0.0;
                self.times_begun += 1;
            }
            self.block_power = power(self.block_power, -f64::from(seconds) * LOST_PER_SECOND);
            self.blink();
        } else {
            self.tint = Tint::OfThePlayer;
            self.block_power = power(self.block_power, f64::from(seconds) * WON_PER_SECOND);
            if std::mem::take(&mut self.currently_blocking) {
                self.block_power = power(self.block_power, -LOST_AT_THE_END);
            }
        }
        self.since_block_start += seconds;
        self.blink_counter += seconds;
        self.block_power = self.block_power.clamp(LEAST_POWER, 1.0);
        let filled = FILLED_AT_FULL_POWER * self.block_power;
        let share = seconds * FILLS_PER_SECOND;
        self.fill_amounts = self.fill_amounts.map(|amount| lerp(amount, filled, share).clamp(0.0, 1.0));
    }

    fn blink(&mut self) {
        const BLINKS_FOR: f32 = 0.3;
        const BETWEEN_BLINKS: f32 = 0.05;
        if self.since_block_start >= BLINKS_FOR {
            self.tint = Tint::OfThePlayer;
        } else if self.blink_counter > BETWEEN_BLINKS {
            self.blink_counter = 0.0;
            self.tint = if self.tint == Tint::OfThePlayer { Tint::White } else { Tint::OfThePlayer };
        }
    }
}
