use std::io;

use crate::scene::{Scene, Thing};

const SIZE: [i32; 2] = [640, 360];

#[derive(Clone, Copy, Debug)]
pub struct ScreenshotCamera {
    pub object: Thing,
    pub camera: Thing,
}

pub fn render_frame_and_capture_screenshot(
    path: &str,
    own: ScreenshotCamera,
    scene: &mut impl Scene,
) -> io::Result<()> {
    capture_screenshot(path, own, scene)
}

pub fn capture_screenshot(path: &str, own: ScreenshotCamera, scene: &mut impl Scene) -> io::Result<()> {
    scene.info(format!("Trying to capture screenshot to parh: {path}"));
    scene.set_active(own.object, true);
    let picture = scene.photograph(own.camera);
    let written = scene.write_scaled(path, picture, SIZE);
    scene.set_active(own.object, false);
    written
}

pub fn scale_texture(
    source: [i32; 2],
    [width, height]: [i32; 2],
    get_pixel_bilinear: impl Fn(f32, f32) -> [f32; 4],
) -> Vec<[f32; 4]> {
    let step = |whole: i32, target: i32| {
        let [whole, target] = [whole, target].map(|side| f64::from(side as f32));
        (1.0 / whole * (whole / target)) as f32
    };
    let [across, up] = [step(source[0], width), step(source[1], height)];
    let at = |index: i32| {
        let u = (f64::from(across) * f64::from((index as f32) % (width as f32))) as f32;
        let v = up * (index / width) as f32;
        get_pixel_bilinear(u, v)
    };
    (0..width * height).map(at).collect()
}
