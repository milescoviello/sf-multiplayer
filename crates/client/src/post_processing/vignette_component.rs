use sf_maps::draw::Vignette;

use super::post_processing_behaviour::Uber;

pub fn prepare(settings: &Vignette, uber: &mut Uber) {
    uber.has_vignette = 1;
    uber.vignette_color = settings.color;
    uber.vignette_center = settings.center;
    uber.vignette = [
        settings.intensity * 3.0,
        settings.smoothness * 5.0,
        (1.0 - settings.roundness) * 6.0 + settings.roundness,
        f32::from(u8::from(settings.is_round)),
    ];
}
