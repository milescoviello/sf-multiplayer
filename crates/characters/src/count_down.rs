use sf_maps::UnityRandom;

const DIGITS: usize = 4;
const TIME_PER_MESSAGE: f32 = 0.3;
const FRAMES_BEFORE_THE_FIRST: u8 = 3;

#[derive(Clone, Copy, Debug)]
enum Waits {
    Frames(u8),
    Until(f64),
}

#[derive(Clone, Copy, Debug)]
struct Count {
    next: usize,
    waits: Waits,
}

/// The digits move by a `CodeAnimation` each, which draws a number when its object is on for the first time.
#[derive(Clone, Debug, Default)]
pub struct CountDown {
    counts: Vec<Count>,
    awake: usize,
}

impl CountDown {
    pub fn countdown(&mut self) {
        self.counts.push(Count { next: 0, waits: Waits::Frames(FRAMES_BEFORE_THE_FIRST) });
    }

    pub fn is_counting(&self) -> bool {
        !self.counts.is_empty()
    }

    pub fn count(&mut self, realtime_since_startup: f64, random: &mut UnityRandom) -> Vec<usize> {
        let mut shown = vec![];
        self.counts.retain_mut(|count| {
            match count.waits {
                Waits::Frames(left @ 2..) => count.waits = Waits::Frames(left - 1),
                Waits::Until(time) if realtime_since_startup < time => {}
                Waits::Frames(_) | Waits::Until(_) => {
                    shown.push(count.next);
                    count.next += 1;
                    count.waits = Waits::Until(realtime_since_startup + f64::from(TIME_PER_MESSAGE));
                }
            }
            count.next < DIGITS
        });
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
