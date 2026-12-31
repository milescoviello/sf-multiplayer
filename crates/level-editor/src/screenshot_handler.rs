use std::io;

use crate::scene::{Picture, Scene, Thing};

const WIDTH: i32 = 640;
const HEIGHT: i32 = 360;

pub fn render_frame_and_capture_screenshot(path: &str, camera: Thing, scene: &mut impl Scene) -> io::Result<()> {
    capture_screenshot(path, camera, scene)
}

pub fn capture_screenshot(path: &str, camera: Thing, scene: &mut impl Scene) -> io::Result<()> {
    scene.info(format!("Trying to capture screenshot to parh: {path}"));
    let object = scene.root(camera);
    scene.set_active(object, true);
    let picture = scene.photograph(camera);
    let pixels = scale_texture(picture, WIDTH, HEIGHT, scene);
    let written = std::fs::write(path, scene.encode_to_png([WIDTH, HEIGHT], &pixels));
    scene.set_active(object, false);
    written
}

fn scale_texture(source: Picture, width: i32, height: i32, scene: &impl Scene) -> Vec<[f32; 4]> {
    let step = |whole: i32, target: i32| {
        let [whole, target] = [whole, target].map(|side| f64::from(side as f32));
        (1.0 / whole * (whole / target)) as f32
    };
    let [across, up] = [step(source.size[0], width), step(source.size[1], height)];
    let at = |index: i32| {
        let u = (f64::from(across) * f64::from((index as f32) % (width as f32))) as f32;
        let v = up * (index / width) as f32;
        scene.get_pixel_bilinear(source, u, v)
    };
    (0..width * height).map(at).collect()
}
