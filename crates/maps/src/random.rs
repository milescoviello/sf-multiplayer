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

    pub fn next_state(&mut self) -> u32 {
        let t = self.x ^ (self.x << 11);
        self.x = self.y;
        self.y = self.z;
        self.z = self.w;
        self.w = self.w ^ (self.w >> 19) ^ t ^ (t >> 8);
        self.w
    }

    pub fn value(&mut self) -> f32 {
        let shifted = self.next_state() << 9;
        shifted as f32 / u32::MAX as f32
    }

    pub(crate) fn range(&mut self, min: i32, max: i32) -> i32 {
        if max - min == 0 {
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
    fn float_values_match_the_recorded_unity_state() {
        let mut random = UnityRandom::from_state([48_416_948, 2_211_842_368, 246_661_355, 2_830_570_418]);
        assert_eq!(random.value().to_bits(), 0x3d19_2f00);
        assert_eq!(random.value().to_bits(), 0x3ead_2ec4);
    }
}
