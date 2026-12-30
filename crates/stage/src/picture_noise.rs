use sf_maps::UnityRandom;

use crate::Stage;

/// Each camera lays noise over its picture and draws where from the generator of the match, also when nobody looks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PictureNoise {
    pub main_camera: [f32; 2],
    pub camera_pause: [f32; 2],
    pub screenshot_camera: [f32; 2],
}

impl PictureNoise {
    pub fn drawn(random: &mut UnityRandom) -> Self {
        let mut offset = || [random.value(), random.value()];
        Self { main_camera: offset(), camera_pause: offset(), screenshot_camera: offset() }
    }
}

impl Stage {
    pub fn draw_the_noise_of_the_picture(&mut self) -> PictureNoise {
        PictureNoise::drawn(&mut self.random)
    }
}
