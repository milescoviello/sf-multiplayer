#[derive(Clone, Debug)]
pub struct UnityRandom {
    x: u32,
    y: u32,
    z: u32,
    w: u32,
}

impl UnityRandom {
    pub fn new(seed: i32) -> Self {
        const MT19937: u32 = 1_812_433_253;
        let x = seed as u32;
        let y = MT19937.wrapping_mul(x).wrapping_add(1);
        let z = MT19937.wrapping_mul(y).wrapping_add(1);
        let w = MT19937.wrapping_mul(z).wrapping_add(1);
        Self::from_state([x, y, z, w])
    }

    pub fn from_state([x, y, z, w]: [u32; 4]) -> Self {
        Self { x, y, z, w }
    }

    pub fn state(&self) -> [u32; 4] {
        [self.x, self.y, self.z, self.w]
    }

    pub fn next_state(&mut self) -> u32 {
        let t = self.x ^ (self.x << 11);
        self.x = self.y;
        self.y = self.z;
        self.z = self.w;
        self.w = self.w ^ (self.w >> 19) ^ t ^ (t >> 8);
        self.w
    }

    pub fn step_back(&mut self) {
        let Self { x, y, z, w } = *self;
        let mixed = w ^ z ^ (z >> 19);
        let t = mixed ^ (mixed >> 8) ^ (mixed >> 16) ^ (mixed >> 24);
        *self = Self { x: t ^ (t << 11) ^ (t << 22), y: x, z: y, w: z };
    }

    pub fn skip(&mut self, draws: usize) {
        (0..draws).for_each(|_| _ = self.next_state());
    }

    pub fn value(&mut self) -> f32 {
        const LOW_BITS: u32 = 0x007f_ffff;
        const ONE_OVER_ALL_OF_THEM: f32 = f32::from_bits(0x3400_0001);
        (self.next_state() & LOW_BITS) as f32 * ONE_OVER_ALL_OF_THEM
    }

    pub fn between(&mut self, min: f32, max: f32) -> f32 {
        let share = self.value();
        (1.0 - share) * max + share * min
    }

    pub fn range(&mut self, min: i32, max: i32) -> i32 {
        if max == min {
            return min;
        }
        let r = i64::from(self.next_state());
        let min = i64::from(min);
        let max = i64::from(max);
        if max < min { (min - r % (max - min)) as i32 } else { (min + r % (max - min)) as i32 }
    }
}

#[cfg(test)]
mod tests {
    use super::UnityRandom;

    #[test]
    fn the_unity_seed_and_first_state_match() {
        let mut random = UnityRandom::new(1234);
        assert_eq!([random.x, random.y, random.z, random.w], [1234, 3_159_640_283, 3_392_860_520, 3_460_949_513]);
        assert_eq!(random.next_state(), 3_463_400_838);
    }

    #[test]
    fn float_values_are_those_of_the_engine() {
        let mut random = UnityRandom::from_state([48_416_948, 2_211_842_368, 246_661_355, 2_830_570_418]);
        assert_eq!(random.value().to_bits(), 0x3d19_2f01);
        assert_eq!(random.value().to_bits(), 0x3ead_2ec5);
        let mut again = UnityRandom::from_state([48_416_948, 2_211_842_368, 246_661_355, 2_830_570_418]);
        assert!((again.between(5.0, 8.0) - 7.8878).abs() < 1e-3, "a small value is near the upper end");
    }

    #[test]
    fn a_step_back_leads_where_the_last_draw_began() {
        let mut random = UnityRandom::new(12345);
        let states: Vec<_> = (0..9).map(|_| (random.state(), random.next_state()).0).collect();
        for state in states.into_iter().rev() {
            random.step_back();
            assert_eq!(random.state(), state);
        }
    }
}
