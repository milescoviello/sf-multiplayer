use sf_physics::script::{clamp, lerp};

use crate::audio_source::AudioSource;

pub fn update([source, hit_source]: [&mut AudioSource; 2], distance_to_hit: f32, hits_something: bool, seconds: f32) {
    const FARTHEST: f32 = 20.0;
    const HEARD_UP_TO: f32 = 25.0;
    const PER_SECOND: f32 = 10.0;
    let lower = clamp(distance_to_hit, 0.0, FARTHEST) * 0.01;
    source.pitch = 1.2 - lower;
    let wanted = if distance_to_hit < HEARD_UP_TO && hits_something { 0.1 } else { 0.0 };
    hit_source.set_volume(lerp(hit_source.volume(), wanted, seconds * PER_SECOND));
    hit_source.pitch = 0.3 - lower;
}
