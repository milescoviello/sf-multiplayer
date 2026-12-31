use crate::audio_source::AudioSource;

pub fn update(au: &mut AudioSource, local_z: f32) {
    au.pan_stereo = local_z / -20.0;
}
