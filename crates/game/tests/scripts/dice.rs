pub struct Dice(u64);

pub fn fingerprint(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

impl Dice {
    pub fn begin(script: &str) -> Self {
        Self(fingerprint(script) | 1)
    }

    pub fn roll(&mut self, sides: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32 % sides
    }

    pub fn one_in(&mut self, sides: u32) -> bool {
        self.roll(sides) == 0
    }

    pub fn chance(&mut self) -> bool {
        self.one_in(2)
    }

    pub fn of<T: Clone>(&mut self, choices: &[T]) -> T {
        choices[self.roll(choices.len() as u32) as usize].clone()
    }

    pub fn some<T>(&mut self, least: u32, most: u32, mut make: impl FnMut(&mut Self, u32) -> T) -> Vec<T> {
        let count = least + self.roll(most - least + 1);
        (0..count).map(|index| make(self, index)).collect()
    }
}
