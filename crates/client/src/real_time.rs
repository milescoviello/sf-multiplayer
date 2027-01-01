#[derive(Clone, Copy, Debug, Default)]
pub struct RealTime(f64);

impl RealTime {
    pub fn pass(&mut self, seconds: f32) {
        self.0 += f64::from(seconds);
    }

    pub fn since_startup(self) -> f32 {
        self.0 as f32
    }
}

#[cfg(test)]
mod tests {
    use super::RealTime;

    #[test]
    fn what_waits_a_second_goes_on_after_sixty_frames_however_long_the_game_has_run() {
        const FRAME: f32 = 1.0 / 60.0;
        let mut clock = RealTime::default();
        for frames_before in [511, 3_000, 100_000] {
            (0..frames_before).for_each(|_| clock.pass(FRAME));
            let until = clock.since_startup() + 1.0;
            (0..59).for_each(|_| clock.pass(FRAME));
            assert!(clock.since_startup() < until);
            clock.pass(FRAME);
            assert!(clock.since_startup() >= until, "after {frames_before} frames");
        }
    }
}
