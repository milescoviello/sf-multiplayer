use std::error::Error;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

const BYTES_PER_PIXEL: usize = 4;

/// The engine counts the rows of a texture from below, and the picture keeps them from above.
pub fn get_pixel_bilinear(pixels: &[u8], [width, height]: [i32; 2], [u, v]: [f32; 2]) -> [f32; 4] {
    let (x, y) = (u * width as f32, v * height as f32);
    let (left, low) = (x.floor(), y.floor());
    let pixel = |across: i32, up: i32| {
        let column = (left as i32 + across).rem_euclid(width);
        let row = height - 1 - (low as i32 + up).rem_euclid(height);
        let first = (row * width + column) as usize * BYTES_PER_PIXEL;
        [0, 1, 2].map(|part| f32::from(pixels[first + part]) / 255.0)
    };
    let (from_left, from_below) = (x - left, y - low);
    let corners = [pixel(0, 0), pixel(1, 0), pixel(0, 1), pixel(1, 1)];
    let mixed = |part: usize| {
        let along = |row: usize| corners[row * 2][part] * (1.0 - from_left) + corners[row * 2 + 1][part] * from_left;
        along(0) * (1.0 - from_below) + along(1) * from_below
    };
    [mixed(0), mixed(1), mixed(2), 1.0]
}

pub fn save(path: &Path, [width, height]: [i32; 2], from_below: &[[f32; 4]]) -> Result<(), Box<dyn Error>> {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let rows = from_below.chunks_exact(width as usize).rev();
    let bytes = rows
        .flatten()
        .flat_map(|[red, green, blue, _]| [red, green, blue].map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8));
    encoder.write_header()?.write_image_data(&bytes.collect::<Vec<_>>())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::get_pixel_bilinear;

    #[test]
    fn a_pixel_between_others_mixes_them_and_the_edge_goes_on_at_the_other_side() {
        let gray = |value: u8| [value, value, value, 255];
        let upper = [gray(0), gray(51)];
        let lower = [gray(102), gray(255)];
        let pixels: Vec<u8> = upper.iter().chain(&lower).flatten().copied().collect();
        let at = |u: f32, v: f32| get_pixel_bilinear(&pixels, [2, 2], [u, v])[0];
        assert_eq!([at(0.0, 0.0), at(0.5, 0.0), at(0.0, 0.5)], [0.4, 1.0, 0.0]);
        assert!((at(0.25, 0.0) - 0.7).abs() < 1e-6 && (at(0.75, 0.0) - 0.7).abs() < 1e-6);
    }
}
