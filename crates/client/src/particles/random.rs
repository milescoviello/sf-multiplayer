use sf_maps::UnityRandom;

pub const LANES: usize = 4;

#[derive(Clone, Copy, Debug)]
#[repr(u32)]
pub enum Module {
    StartSpeed = 0x96aa_4de3,
    FlippedRotation = 0xff2b_b1a4,
    EmitterVelocity = 0x0033_e627,
    Velocity = 0xe0fb_d834,
    Force = 0x1246_0f3b,
    Rotation = 0x6aed_452e,
    Size = 0x8d2c_8431,
    Color = 0x591b_c05c,
    Noise = 0x3edc_ba94,
    Limit = 0x1337_1337,
    HasStrip = 0x8abf_f360,
    StripLifetime = 0x34bb_ab1b,
    StripWidth = 0xfedc_345b,
    StripColor = 0x6cf2_ac20,
}

pub fn drawn(seed: u32, module: Module) -> f32 {
    draws::<1>(seed, module)[0]
}

/// The engine draws the last axis first.
pub fn drawn_per_axis(seed: u32, module: Module) -> [f32; 3] {
    let [z, y, x] = draws(seed, module);
    [x, y, z]
}

fn draws<const COUNT: usize>(seed: u32, module: Module) -> [f32; COUNT] {
    let mut random = UnityRandom::new(seed.wrapping_add(module as u32).cast_signed());
    std::array::from_fn(|_| random.value())
}

#[derive(Clone, Debug)]
pub struct Lanes([UnityRandom; LANES]);

impl Lanes {
    pub fn new(seed: u32) -> Self {
        const BETWEEN_LANES: u32 = 0x16f;
        let seeds = [0, 1, 2, 3].map(|lane| seed.wrapping_add(lane * BETWEEN_LANES).cast_signed());
        Self(seeds.map(UnityRandom::new))
    }

    pub fn seeds(&mut self) -> [u32; LANES] {
        self.0.each_mut().map(UnityRandom::next_state)
    }

    pub fn values(&mut self) -> [f32; LANES] {
        self.0.each_mut().map(UnityRandom::value)
    }

    pub fn between(&mut self, first: f32, last: f32) -> [f32; LANES] {
        self.0.each_mut().map(|lane| lane.between(last, first))
    }
}
