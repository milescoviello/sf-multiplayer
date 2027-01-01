use sf_maps::UnityRandom;

/// The digits move by a `CodeAnimation` each, which draws a number when its object is on for the first time.
#[derive(Clone, Debug, Default)]
pub struct CountDown {
    count_down: sf_stage::CountDown,
    awake: usize,
}

impl CountDown {
    pub fn countdown(&mut self) {
        self.count_down.countdown();
    }

    pub fn is_counting(&self) -> bool {
        self.count_down.is_counting()
    }

    pub fn count(&mut self, realtime_since_startup: f64, random: &mut UnityRandom) -> Vec<usize> {
        let shown = self.count_down.count(realtime_since_startup);
        for digit in &shown {
            if *digit >= self.awake {
                self.awake = digit + 1;
                random.value();
            }
        }
        shown
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::UnityRandom;

    use super::CountDown;
    use crate::answers::{compare, list};

    #[test]
    fn each_digit_draws_one_number_the_first_time_it_is_shown() {
        let mut random = UnityRandom::new(3);
        let mut count_down = CountDown::default();
        let mut frames_with_a_draw = |random: &mut UnityRandom| {
            count_down.countdown();
            let mut found = vec![];
            let mut realtime = 0.0;
            for frame in 1..70_u8 {
                realtime += f64::from(1.0_f32 / 60.0);
                let before = random.state();
                count_down.count(realtime, random);
                found.extend((before != random.state()).then_some(frame));
            }
            assert!(!count_down.is_counting());
            found
        };
        assert_eq!(frames_with_a_draw(&mut random), [3, 21, 39, 57]);
        assert_eq!(frames_with_a_draw(&mut random), Vec::<u8>::new());
    }

    #[test]
    fn digits_are_shown_as_in_the_game() {
        compare("CountDown", |dice, answers| {
            let mut random = UnityRandom::new(dice.roll(1_000_000) as i32);
            let (mut own, mut realtime) = (CountDown::default(), 0.0_f32);
            for _ in 0..60 {
                realtime += dice.of(&[1.0 / 60.0, 1.0 / 64.0, 0.05]);
                let begins = dice.one_in(20);
                let mut shown = own.count(f64::from(realtime), &mut random);
                shown.sort_unstable();
                shown.dedup();
                if !shown.is_empty() {
                    answers.say(list(shown.iter().map(|digit| ["3", "2", "1", "Fight"][*digit])));
                }
                if begins {
                    own.countdown();
                }
            }
        });
    }
}
