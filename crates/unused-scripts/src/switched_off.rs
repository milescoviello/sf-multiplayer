use sf_maps::UnityRandom;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{distance, turn_vector};
use sf_physics::unity::Object;

const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);

pub struct LaserSpecialBehaviour;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shines {
    pub length: f32,
    pub target_position: Vec3,
}

impl LaserSpecialBehaviour {
    pub fn late_update(own: &Object, hit: Option<Vec3>) -> Shines {
        const FARTHEST: f32 = 50.0;
        let place = own.place();
        let length = hit.map_or(FARTHEST, |hit| distance(place.position, hit));
        Shines { length, target_position: place.position + turn_vector(place.rotation, FORWARD) * length }
    }
}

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

#[derive(Clone, Copy, Debug)]
pub struct DisableIfPlayed {
    pub has_played: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Intro {
    pub is_on: bool,
    pub starts_the_music: bool,
}

impl DisableIfPlayed {
    pub fn start(self) -> Intro {
        Intro { is_on: !self.has_played, starts_the_music: self.has_played }
    }
}
