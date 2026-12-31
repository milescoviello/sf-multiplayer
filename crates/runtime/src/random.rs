const BIG: i32 = i32::MAX;
const SEED: i32 = 161_803_398;

/// `System.Random` without a seed takes the milliseconds since the computer started.
#[derive(Clone, Debug)]
pub struct Random {
    seeds: [i32; 56],
    next: usize,
    behind: usize,
}

impl Random {
    pub fn new(seed: i32) -> Self {
        let mut seeds = [0_i32; 56];
        let mut value = SEED - seed.saturating_abs();
        seeds[55] = value;
        let mut other = 1_i32;
        for index in (1..55).map(|index| 21 * index % 55) {
            seeds[index] = other;
            other = positive(value.wrapping_sub(other));
            value = seeds[index];
        }
        for _ in 0..4 {
            for index in 1..56 {
                seeds[index] = positive(seeds[index].wrapping_sub(seeds[1 + (index + 30) % 55]));
            }
        }
        Self { seeds, next: 0, behind: 31 }
    }

    pub fn next_double(&mut self) -> f64 {
        self.next = if self.next >= 55 { 1 } else { self.next + 1 };
        self.behind = if self.behind >= 55 { 1 } else { self.behind + 1 };
        let value = positive(self.seeds[self.next].wrapping_sub(self.seeds[self.behind]));
        self.seeds[self.next] = value;
        f64::from(value) * 4.656_612_875_245_797e-10
    }
}

fn positive(value: i32) -> i32 {
    if value < 0 { value.wrapping_add(BIG) } else { value }
}
