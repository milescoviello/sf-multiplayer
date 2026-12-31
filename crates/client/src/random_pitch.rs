use crate::audio_source::AudioSource;

pub fn awake(au: &mut AudioSource, drawn: f32) {
    au.pitch *= drawn;
}
