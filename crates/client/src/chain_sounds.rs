use sf_physics::math::Vec3;
use sf_physics::script::{length, lerp};

use crate::audio_source::AudioSource;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChainSounds {
    pub multiplier: f32,
    pub lerp_speed: f32,
}

impl ChainSounds {
    pub fn start(au: &mut AudioSource) {
        au.set_volume(0.0);
    }

    pub fn update(self, au: &mut AudioSource, velocity: Vec3, seconds: f32) {
        const STEEPNESS: f64 = 1.5;
        const SHARE: f64 = 0.01_f32 as f64;
        let loud = f64::from(f64::from(length(velocity)).powf(STEEPNESS) as f32) * SHARE * f64::from(self.multiplier);
        let wanted = loud as f32;
        au.set_volume(if self.lerp_speed == 0.0 {
            wanted
        } else {
            lerp(au.volume(), wanted, seconds * self.lerp_speed)
        });
    }
}
