use std::error::Error;
use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::Path;

use crate::render::Gpu;

const BYTES_PER_PIXEL: u32 = 4;
const DIFFERENCE_GAIN: u8 = 8;

#[derive(Debug, PartialEq, Eq)]
pub struct Picture {
    pub size: [u32; 2],
    pub pixels: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Comparison {
    pub exact: usize,
    pub within_one: usize,
    pub all: usize,
    pub first_difference: Option<(u32, u32)>,
    pub first_outside_tolerance: Option<(u32, u32)>,
    pub largest_channel_difference: u8,
    pub difference: Picture,
}

pub fn pixels(gpu: &Gpu, texture: &wgpu::Texture) -> Result<Vec<u8>, Box<dyn Error>> {
    let [width, height] = [texture.width(), texture.height()];
    let row = width * BYTES_PER_PIXEL;
    let padded_row = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("picture"),
        size: u64::from(padded_row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded_row), rows_per_image: None };
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout },
        texture.size(),
    );
    gpu.queue.submit([encoder.finish()]);
    let (sender, receiver) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
        let _ = sender.send(result);
    });
    gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
    receiver.recv()??;
    let mapped = buffer.slice(..).get_mapped_range()?;
    Ok(mapped.chunks_exact(padded_row as usize).flat_map(|line| &line[..row as usize]).copied().collect())
}

pub fn save(path: &Path, [width, height]: [u32; 2], pixels: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(pixels)?;
    Ok(())
}

fn rgba(bytes: Vec<u8>, color: png::ColorType) -> Result<Vec<u8>, Box<dyn Error>> {
    match color {
        png::ColorType::Rgb => {
            Ok(bytes.as_chunks::<3>().0.iter().flat_map(|pixel| [pixel[0], pixel[1], pixel[2], u8::MAX]).collect())
        }
        png::ColorType::Rgba => Ok(bytes),
        png::ColorType::Grayscale => Ok(bytes.into_iter().flat_map(|value| [value, value, value, u8::MAX]).collect()),
        png::ColorType::GrayscaleAlpha => {
            Ok(bytes.as_chunks::<2>().0.iter().flat_map(|pixel| [pixel[0], pixel[0], pixel[0], pixel[1]]).collect())
        }
        png::ColorType::Indexed => Err("indexed PNG was not expanded".into()),
    }
}

pub fn load(path: &Path) -> Result<Picture, Box<dyn Error>> {
    let mut decoder = png::Decoder::new(BufReader::new(File::open(path)?));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info()?;
    let mut bytes = vec![0; reader.output_buffer_size().ok_or("PNG is too large")?];
    let info = reader.next_frame(&mut bytes)?;
    bytes.truncate(info.buffer_size());
    if info.bit_depth != png::BitDepth::Eight {
        return Err("PNG was not converted to 8 bits".into());
    }
    Ok(Picture { size: [info.width, info.height], pixels: rgba(bytes, info.color_type)? })
}

pub fn compare(reference: &Picture, actual: &Picture) -> Result<Comparison, Box<dyn Error>> {
    if reference.size != actual.size {
        return Err(format!("picture sizes differ: {:?} and {:?}", reference.size, actual.size).into());
    }
    let width = usize::try_from(reference.size[0])?;
    let height = usize::try_from(reference.size[1])?;
    let all = width.checked_mul(height).ok_or("picture is too large")?;
    let bytes = all.checked_mul(4).ok_or("picture is too large")?;
    if reference.pixels.len() != bytes || actual.pixels.len() != bytes {
        return Err("picture pixel buffer has the wrong size".into());
    }
    let mut comparison = Comparison {
        exact: 0,
        within_one: 0,
        all,
        first_difference: None,
        first_outside_tolerance: None,
        largest_channel_difference: 0,
        difference: Picture { size: reference.size, pixels: vec![0; bytes] },
    };
    for (index, (expected, actual)) in
        reference.pixels.as_chunks::<4>().0.iter().zip(actual.pixels.as_chunks::<4>().0.iter()).enumerate()
    {
        let output = &mut comparison.difference.pixels[index * 4..index * 4 + 4];
        if expected == actual {
            comparison.exact += 1;
            comparison.within_one += 1;
            output.copy_from_slice(&[0, 0, 0, 255]);
            continue;
        }
        if width != 0 {
            let at = (u32::try_from(index % width)?, u32::try_from(index / width)?);
            comparison.first_difference.get_or_insert(at);
        }
        let within_one = expected.iter().zip(actual).all(|(expected, actual)| expected.abs_diff(*actual) <= 1);
        if within_one {
            comparison.within_one += 1;
        } else if width != 0 {
            comparison
                .first_outside_tolerance
                .get_or_insert((u32::try_from(index % width)?, u32::try_from(index / width)?));
        }
        let mut channels = [0; 3];
        for channel in 0..3 {
            let difference = expected[channel].abs_diff(actual[channel]);
            channels[channel] = difference.saturating_mul(DIFFERENCE_GAIN);
            comparison.largest_channel_difference = comparison.largest_channel_difference.max(difference);
        }
        let alpha_difference = expected[3].abs_diff(actual[3]);
        comparison.largest_channel_difference = comparison.largest_channel_difference.max(alpha_difference);
        if channels == [0, 0, 0] && alpha_difference != 0 {
            channels = [255, 0, 255];
        }
        output.copy_from_slice(&[channels[0], channels[1], channels[2], 255]);
    }
    Ok(comparison)
}

#[cfg(test)]
mod tests {
    use super::{Picture, compare};

    fn picture(size: [u32; 2], pixels: &[u8]) -> Picture {
        Picture { size, pixels: pixels.to_vec() }
    }

    #[test]
    fn identical_pictures_are_alike() {
        let picture = picture([2, 1], &[1, 2, 3, 255, 4, 5, 6, 255]);
        let result = compare(&picture, &picture).expect("comparison");
        assert_eq!((result.exact, result.within_one, result.all), (2, 2, 2));
        assert_eq!(result.first_difference, None);
        assert_eq!(result.largest_channel_difference, 0);
        assert_eq!(result.difference.pixels, [0, 0, 0, 255, 0, 0, 0, 255]);
    }

    #[test]
    fn pixels_within_one_count_as_alike() {
        let reference = picture([1, 1], &[10, 20, 30, 255]);
        let actual = picture([1, 1], &[11, 19, 31, 254]);
        let result = compare(&reference, &actual).expect("comparison");
        assert_eq!((result.exact, result.within_one, result.all), (0, 1, 1));
        assert_eq!(result.first_outside_tolerance, None);
        assert_eq!(result.largest_channel_difference, 1);
        assert_eq!(result.difference.pixels, [8, 8, 8, 255]);
    }

    #[test]
    fn a_difference_reports_its_pixel_and_largest_channel_delta() {
        let reference = picture([2, 1], &[0, 0, 0, 255, 10, 20, 30, 255]);
        let actual = picture([2, 1], &[0, 0, 0, 255, 10, 22, 30, 254]);
        let result = compare(&reference, &actual).expect("comparison");
        assert_eq!((result.exact, result.within_one, result.all), (1, 1, 2));
        assert_eq!(result.first_difference, Some((1, 0)));
        assert_eq!(result.first_outside_tolerance, Some((1, 0)));
        assert_eq!(result.largest_channel_difference, 2);
        assert_eq!(result.difference.pixels[4..], [0, 16, 0, 255]);
    }

    #[test]
    fn different_sizes_are_an_error() {
        let reference = picture([1, 1], &[0, 0, 0, 255]);
        let actual = picture([2, 1], &[0, 0, 0, 255, 0, 0, 0, 255]);
        assert!(compare(&reference, &actual).is_err());
    }
}
