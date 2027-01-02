use sf_maps::UnityRandom;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grows {
    pub part: usize,
    pub spin: f32,
    pub speed: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScaleRandomGameObjects {
    pub counter: f32,
}

impl ScaleRandomGameObjects {
    pub fn update(
        &mut self,
        random: &mut UnityRandom,
        match_time: f32,
        parts_of_the_map: Option<usize>,
        delta_time: f32,
    ) -> Option<Grows> {
        const STARTS_AFTER: f32 = 2.0;
        const BETWEEN_TWO: f32 = 0.3;
        self.counter += delta_time;
        if match_time < STARTS_AFTER {
            self.counter = 0.0;
        }
        let parts = parts_of_the_map.filter(|_| self.counter > BETWEEN_TWO)?;
        self.counter = 0.0;
        let part = random.range(0, parts as i32) as usize;
        let spin = random.range(-10, 10) as f32;
        Some(Grows { part, spin, speed: random.between(-0.3, 0.3) })
    }
}
