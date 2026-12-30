use sf_maps::UnityRandom;

const DIGITS: usize = 4;
const SECONDS_PER_MESSAGE: f32 = 0.3;
const FRAMES_BEFORE_THE_FIRST: u8 = 3;

#[derive(Clone, Copy, Debug)]
enum Waits {
    Frames(u8),
    Seconds(f64),
}

/// The digits move by a `CodeAnimation` each, which draws a number when its object is on for the first time.
#[derive(Clone, Debug, Default)]
pub struct CountDown {
    next: usize,
    waits: Option<Waits>,
    awake: usize,
}

impl CountDown {
    pub fn countdown(&mut self) {
        (self.next, self.waits) = (0, Some(Waits::Frames(FRAMES_BEFORE_THE_FIRST)));
    }

    pub fn is_counting(&self) -> bool {
        self.waits.is_some()
    }

    pub fn count(&mut self, random: &mut UnityRandom, realtime_seconds: f32) {
        self.waits = match self.waits {
            Some(Waits::Frames(left @ 2..)) => Some(Waits::Frames(left - 1)),
            Some(Waits::Seconds(left)) if left > f64::from(realtime_seconds) => {
                Some(Waits::Seconds(left - f64::from(realtime_seconds)))
            }
            Some(_) => {
                self.next += 1;
                if self.next > self.awake {
                    self.awake = self.next;
                    random.value();
                }
                (self.next < DIGITS).then_some(Waits::Seconds(f64::from(SECONDS_PER_MESSAGE)))
            }
            None => None,
        };
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::UnityRandom;

    use super::CountDown;

    #[test]
    fn each_digit_draws_one_number_the_first_time_it_is_shown() {
        let mut random = UnityRandom::new(3);
        let mut count_down = CountDown::default();
        let mut frames_with_a_draw = |random: &mut UnityRandom| {
            count_down.countdown();
            let mut found = vec![];
            for frame in 1..70 {
                let before = random.state();
                count_down.count(random, 1.0 / 60.0);
                found.extend((before != random.state()).then_some(frame));
            }
            assert!(!count_down.is_counting());
            found
        };
        assert_eq!(frames_with_a_draw(&mut random), [3, 21, 39, 57]);
        assert_eq!(frames_with_a_draw(&mut random), [] as [i32; 0]);
    }
}
