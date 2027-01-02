use std::collections::HashMap;

use glam::{Vec2, Vec3};
use sf_maps::Result;
use sf_maps::draw::{Art, Image, PixelFormat, PreviewCanvas};

use crate::board::Board;
use crate::jpeg;
use crate::picture::Picture;

const CHANNELS: usize = 4;

#[derive(Debug, PartialEq, Eq)]
pub enum Preview {
    OfTheGame(u32),
    Loaded(Picture),
    Default,
}

pub struct MapPicture {
    board: Board,
    follower: usize,
    multiplier: f32,
    image: usize,
    is_shown: bool,
    new: Option<Preview>,
}

impl MapPicture {
    pub fn new(canvas: PreviewCanvas) -> Self {
        let PreviewCanvas { screen, follower, multiplier, image } = canvas;
        let board = Board::with(screen, &[], HashMap::new());
        Self { board, follower, multiplier, image, is_shown: false, new: None }
    }

    pub fn show(&mut self, new: Preview) {
        self.new = Some(new);
        self.is_shown = true;
    }

    pub fn take_new(&mut self) -> Option<Preview> {
        self.new.take()
    }

    pub fn corners(&mut self, followed: Vec3, size: [u32; 2]) -> Option<[Vec2; 4]> {
        if !self.is_shown {
            return None;
        }
        self.board.cover([size[0] as f32, size[1] as f32]);
        self.board.hold_at(self.follower, followed * self.multiplier);
        Some(self.board.corners(self.image).map(Vec3::truncate))
    }
}

type Pixel = [u8; CHANNELS];

fn halved(pixels: &[Pixel], [width, height]: [usize; 2]) -> (Vec<Pixel>, [usize; 2]) {
    let places = |side: usize| -> Vec<(usize, usize, u32)> {
        let count = (side / 2).max(1);
        let step = (side << 16) / count;
        let fixed = (0..count).map(|at| (step / 2).saturating_sub(0x8000) + step * at);
        fixed.map(|at| (at >> 16, ((at >> 16) + 1).min(side - 1), (at >> 8 & 0xff) as u32)).collect()
    };
    let between = |low: u32, high: u32, share: u32| (low * (256 - share) + high * share) >> 8;
    let (columns, rows) = (places(width), places(height));
    let mut half = Vec::with_capacity(columns.len() * rows.len());
    for (low, high, up) in &rows {
        let [low, high] = [low, high].map(|y| &pixels[y * width..][..width]);
        half.extend(columns.iter().map(|&(left, right, along)| -> Pixel {
            std::array::from_fn(|channel| {
                let of = |row: &[Pixel]| between(row[left][channel].into(), row[right][channel].into(), along);
                between(of(low), of(high), *up) as u8
            })
        }));
    }
    (half, [columns.len(), rows.len()])
}

fn with_its_levels(name: String, mut pixels: Vec<Pixel>, mut size: [usize; 2]) -> Image {
    let [width, height] = size.map(|side| side as u32);
    let mut levels = Vec::new();
    loop {
        levels.push(pixels.as_flattened().to_vec());
        if size == [1, 1] {
            break;
        }
        (pixels, size) = halved(&pixels, size);
    }
    Image { name, width, height, format: PixelFormat::Rgba8, levels, smooth: true, repeats: true }
}

fn upside_down(pixels: &[Pixel], width: usize) -> Vec<Pixel> {
    pixels.chunks(width).rev().collect::<Vec<_>>().concat()
}

fn after_the_jpeg(image: &Image) -> Image {
    let size = [image.width as usize, image.height as usize];
    let pixels = upside_down(image.levels[0].as_chunks().0, size[0]);
    let pixels: Vec<_> = pixels.into_iter().map(|[red, green, blue, _]| [red, green, blue]).collect();
    let written = jpeg::written_and_read(&pixels, size[0]).into_iter();
    let written: Vec<Pixel> = written.map(|[red, green, blue]| [red, green, blue, u8::MAX]).collect();
    with_its_levels(image.name.clone(), upside_down(&written, size[0]), size)
}

fn of_a_file(Picture { size, pixels }: &Picture) -> Image {
    let size = size.map(|side| side as usize);
    with_its_levels("ScreenShot".to_owned(), upside_down(pixels.as_chunks().0, size[0]), size)
}

pub fn of(art: &Art, preview: &Preview) -> Result<Option<Image>> {
    let of_the_game = match preview {
        Preview::Loaded(picture) => return Ok(Some(of_a_file(picture))),
        Preview::OfTheGame(map) => art.map_image(*map)?,
        Preview::Default => None,
    };
    of_the_game.map_or_else(|| art.default_map_image(), |image| Ok(Some(after_the_jpeg(&image))))
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec3};
    use sf_maps::draw::{Frame, PreviewCanvas, Screen};

    use super::{CHANNELS, MapPicture, halved};
    use crate::invented_screen::element;

    #[test]
    fn the_picture_stands_where_the_game_shows_it() {
        const ALL_AROUND: [[f32; 2]; 2] = [[0.0; 2], [1.0; 2]];
        const UPPER_RIGHT: [[f32; 2]; 2] = [[1.0; 2]; 2];
        let frame = |anchors, position, size| Some(Frame { anchors, position, size, pivot: [0.5; 2] });
        let mut elements = vec![element(None, "canvas"), element(Some(0), "preview"), element(Some(1), "picture")];
        elements[0].frame = frame([[0.0; 2]; 2], [0.0; 2], [0.0; 2]);
        elements[1].frame = frame(ALL_AROUND, [-1057.9934, -540.0], [-2195.7, -1172.6]);
        elements[2].frame = frame(UPPER_RIGHT, [1579.5, 874.999_94], [586.0, 308.0]);
        elements[2].scale = [0.734; 3];
        let canvas = PreviewCanvas {
            screen: Screen { elements, ..Screen::default() },
            follower: 1,
            multiplier: 54.000_053,
            image: 2,
        };
        let mut own = MapPicture::new(canvas);
        assert_eq!(own.corners(Vec3::ZERO, [1920, 1080]), None);
        own.is_shown = true;
        let [low, _, high, _] = own.corners(Vec3::ZERO, [1920, 1080]).expect("it is shown");
        assert!(low.abs_diff_eq(Vec2::new(1226.588, 715.663_94), 1e-3), "{low}");
        assert!(high.abs_diff_eq(Vec2::new(1656.712, 941.735_96), 1e-3), "{high}");
        let [away, ..] = own.corners(Vec3::Y * 22.2, [1920, 1080]).expect("it is shown");
        assert!(away.y > 1080.0, "{away}");
    }

    #[test]
    fn a_picture_is_halved_with_the_cut_steps_of_the_engine() {
        let gray = |own: u8| [own; CHANNELS];
        let (half, size) = halved(&[1, 2, 7, 8, 4, 5, 9, 9].map(gray), [4, 2]);
        assert_eq!((half, size), (vec![gray(2), gray(8)], [2, 1]));
        let (half, size) = halved(&[0, 100, 200, 40, 50].map(gray), [5, 1]);
        assert_eq!((half, size), (vec![gray(75), gray(42)], [2, 1]));
    }
}
