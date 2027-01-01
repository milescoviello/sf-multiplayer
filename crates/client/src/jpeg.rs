//! The game writes its pictures of the maps as JPEG and reads them back before it shows one. Only the loss of that stays,
//! with the integer steps of the library that the engine uses.

const QUALITY_75_OF_LUMINANCE: [i32; 64] = halved([
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51,
    87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101,
    72, 92, 95, 98, 112, 100, 103, 99,
]);
const QUALITY_75_OF_CHROMINANCE: [i32; 64] = halved([
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99,
]);
const BLOCK: usize = 8;
const MIDDLE: i32 = 128;
const BITS: u32 = 13;
const BITS_BETWEEN_THE_PASSES: u32 = 2;

const fn halved(mut table: [i32; 64]) -> [i32; 64] {
    let mut at = 0;
    while at < table.len() {
        table[at] = (table[at] * 50 + 50) / 100;
        at += 1;
    }
    table
}

struct Plane {
    width: usize,
    height: usize,
    samples: Vec<u8>,
}

impl Plane {
    fn at(&self, x: usize, y: usize) -> u8 {
        self.samples[y.min(self.height - 1) * self.width + x.min(self.width - 1)]
    }

    fn row(&self, y: usize) -> &[u8] {
        &self.samples[y * self.width..][..self.width]
    }

    fn halved(&self) -> Self {
        let (width, height) = (self.width.div_ceil(2), self.height.div_ceil(2));
        let sample = |at: usize| {
            let (x, y) = (at % width, at / width);
            let around = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(right, down)| self.at(2 * x + right, 2 * y + down));
            let rounding = 1 + x as u32 % 2;
            ((around.into_iter().map(u32::from).sum::<u32>() + rounding) >> 2) as u8
        };
        Self { width, height, samples: (0..width * height).map(sample).collect() }
    }

    fn block(&self, left: usize, top: usize) -> [i32; 64] {
        let mut block = [0; 64];
        for (y, line) in block.as_chunks_mut::<BLOCK>().0.iter_mut().enumerate() {
            let row = self.row((top + y).min(self.height - 1));
            let inside = &row[left..(left + BLOCK).min(self.width)];
            line.fill(i32::from(row[self.width - 1]) - MIDDLE);
            line.iter_mut().zip(inside).for_each(|(part, sample)| *part = i32::from(*sample) - MIDDLE);
        }
        block
    }

    fn quantized(&self, table: &[i32; 64]) -> Self {
        let mut samples = vec![0; self.samples.len()];
        for top in (0..self.height).step_by(BLOCK) {
            for left in (0..self.width).step_by(BLOCK) {
                let mut block = self.block(left, top);
                forward(&mut block);
                for (part, step) in block.iter_mut().zip(table) {
                    *part = divided(*part, step << 3) * step;
                }
                inverse(&mut block);
                let rows = samples.chunks_mut(self.width).skip(top);
                for (row, line) in rows.zip(block.as_chunks::<BLOCK>().0) {
                    let inside = row[left..].iter_mut().zip(line);
                    inside.for_each(|(sample, part)| *sample = (part + MIDDLE).clamp(0, 255) as u8);
                }
            }
        }
        Self { samples, ..*self }
    }

    fn doubled(&self) -> Self {
        let width = self.width * 2;
        let mut samples = Vec::with_capacity(width * self.height * 2);
        for y in 0..self.height {
            for nearer in [y.saturating_sub(1), (y + 1).min(self.height - 1)] {
                let sums: Vec<u32> = self
                    .row(y)
                    .iter()
                    .zip(self.row(nearer))
                    .map(|(own, other)| u32::from(*own) * 3 + u32::from(*other))
                    .collect();
                for (x, own) in sums.iter().enumerate() {
                    let left = x.checked_sub(1).map_or(*own, |x| sums[x]);
                    let right = *sums.get(x + 1).unwrap_or(own);
                    samples.extend([((own * 3 + left + 8) >> 4) as u8, ((own * 3 + right + 7) >> 4) as u8]);
                }
            }
        }
        Self { width, height: self.height * 2, samples }
    }
}

fn divided(part: i32, step: i32) -> i32 {
    part.signum() * ((part.abs() + step / 2) / step)
}

fn rounded(value: i32, bits: u32) -> i32 {
    (value + (1 << (bits - 1))) >> bits
}

const fn fixed(value: f64) -> i32 {
    (value * (1 << BITS) as f64 + 0.5) as i32
}

const F_0_298: i32 = fixed(0.298_631_336);
const F_0_390: i32 = fixed(0.390_180_644);
const F_0_541: i32 = fixed(0.541_196_100);
const F_0_765: i32 = fixed(0.765_366_865);
const F_0_899: i32 = fixed(0.899_976_223);
const F_1_175: i32 = fixed(1.175_875_602);
const F_1_501: i32 = fixed(1.501_321_110);
const F_1_847: i32 = fixed(1.847_759_065);
const F_1_961: i32 = fixed(1.961_570_560);
const F_2_053: i32 = fixed(2.053_119_869);
const F_2_562: i32 = fixed(2.562_915_447);
const F_3_072: i32 = fixed(3.072_711_026);

fn forward(block: &mut [i32; 64]) {
    for line in 0..BLOCK {
        let read: [i32; 8] = std::array::from_fn(|at| block[line * BLOCK + at]);
        let [even, odd] = forward_line(read);
        for (at, sum) in even.into_iter().enumerate() {
            let is_whole = at % 2 == 0;
            block[line * BLOCK + 2 * at] =
                if is_whole { sum << BITS_BETWEEN_THE_PASSES } else { rounded(sum, BITS - BITS_BETWEEN_THE_PASSES) };
            block[line * BLOCK + 2 * at + 1] = rounded(odd[at], BITS - BITS_BETWEEN_THE_PASSES);
        }
    }
    for column in 0..BLOCK {
        let read: [i32; 8] = std::array::from_fn(|at| block[at * BLOCK + column]);
        let [even, odd] = forward_line(read);
        for (at, sum) in even.into_iter().enumerate() {
            let bits = if at % 2 == 0 { BITS_BETWEEN_THE_PASSES } else { BITS + BITS_BETWEEN_THE_PASSES };
            block[2 * at * BLOCK + column] = rounded(sum, bits);
            block[(2 * at + 1) * BLOCK + column] = rounded(odd[at], BITS + BITS_BETWEEN_THE_PASSES);
        }
    }
}

fn forward_line(read: [i32; 8]) -> [[i32; 4]; 2] {
    let sums: [i32; 4] = std::array::from_fn(|at| read[at] + read[7 - at]);
    let [t7, t6, t5, t4]: [i32; 4] = std::array::from_fn(|at| read[at] - read[7 - at]);
    let (t10, t13, t11, t12) = (sums[0] + sums[3], sums[0] - sums[3], sums[1] + sums[2], sums[1] - sums[2]);
    let turned = (t12 + t13) * F_0_541;
    let even = [t10 + t11, turned + t13 * F_0_765, t10 - t11, turned - t12 * F_1_847];
    let (z1, z2, z3, z4) = (t4 + t7, t5 + t6, t4 + t6, t5 + t7);
    let z5 = (z3 + z4) * F_1_175;
    let (z1, z2, z3, z4) = (-z1 * F_0_899, -z2 * F_2_562, z5 - z3 * F_1_961, z5 - z4 * F_0_390);
    let odd = [t7 * F_1_501 + z1 + z4, t6 * F_3_072 + z2 + z3, t5 * F_2_053 + z2 + z4, t4 * F_0_298 + z1 + z3];
    [even, odd]
}

fn inverse(block: &mut [i32; 64]) {
    const BITS_OF_THE_SIZE: u32 = 3;
    for column in 0..BLOCK {
        let line = inverse_line(std::array::from_fn(|at| block[at * BLOCK + column]));
        for (at, sum) in line.into_iter().enumerate() {
            block[at * BLOCK + column] = rounded(sum, BITS - BITS_BETWEEN_THE_PASSES);
        }
    }
    for line in block.as_chunks_mut::<BLOCK>().0 {
        *line = inverse_line(*line).map(|sum| rounded(sum, BITS + BITS_BETWEEN_THE_PASSES + BITS_OF_THE_SIZE));
    }
}

fn inverse_line(read: [i32; 8]) -> [i32; 8] {
    let turned = (read[2] + read[6]) * F_0_541;
    let (t2, t3) = (turned - read[6] * F_1_847, turned + read[2] * F_0_765);
    let (t0, t1) = ((read[0] + read[4]) << BITS, (read[0] - read[4]) << BITS);
    let even = [t0 + t3, t1 + t2, t1 - t2, t0 - t3];
    let [t0, t1, t2, t3] = [read[7], read[5], read[3], read[1]];
    let (z1, z2, z3, z4) = (t0 + t3, t1 + t2, t0 + t2, t1 + t3);
    let z5 = (z3 + z4) * F_1_175;
    let (z1, z2, z3, z4) = (-z1 * F_0_899, -z2 * F_2_562, z5 - z3 * F_1_961, z5 - z4 * F_0_390);
    let odd = [t3 * F_1_501 + z1 + z4, t2 * F_3_072 + z2 + z3, t1 * F_2_053 + z2 + z4, t0 * F_0_298 + z1 + z3];
    std::array::from_fn(|at| if at < 4 { even[at] + odd[at] } else { even[7 - at] - odd[7 - at] })
}

const COLOR_BITS: u32 = 16;
const HALF: i32 = 1 << (COLOR_BITS - 1);

const fn color(share: f64) -> i32 {
    (share * (1 << COLOR_BITS) as f64 + 0.5) as i32
}

fn planes(pixels: &[[u8; 3]], width: usize, height: usize) -> [Plane; 3] {
    const MIDDLE_ROUNDED: i32 = (MIDDLE << COLOR_BITS) + HALF - 1;
    let plane = |[red, green, blue]: [i32; 3], start: i32| {
        let sample = |[r, g, b]: &[u8; 3]| {
            ((i32::from(*r) * red + i32::from(*g) * green + i32::from(*b) * blue + start) >> COLOR_BITS) as u8
        };
        Plane { width, height, samples: pixels.iter().map(sample).collect() }
    };
    [
        plane([color(0.299), color(0.587), color(0.114)], HALF),
        plane([-color(0.168_74), -color(0.331_26), color(0.5)], MIDDLE_ROUNDED),
        plane([color(0.5), -color(0.418_69), -color(0.081_31)], MIDDLE_ROUNDED),
    ]
}

fn pixel(y: u8, blue: u8, red: u8) -> [u8; 3] {
    let (y, blue, red) = (i32::from(y), i32::from(blue) - MIDDLE, i32::from(red) - MIDDLE);
    let green = (-color(0.344_14) * blue + HALF - color(0.714_14) * red) >> COLOR_BITS;
    let own = [(color(1.402) * red + HALF) >> COLOR_BITS, green, (color(1.772) * blue + HALF) >> COLOR_BITS];
    own.map(|part| (y + part).clamp(0, 255) as u8)
}

pub fn written_and_read(pixels: &[[u8; 3]], width: usize) -> Vec<[u8; 3]> {
    let [light, blue, red] = planes(pixels, width, pixels.len() / width);
    let light = light.quantized(&QUALITY_75_OF_LUMINANCE);
    let [blue, red] = [blue, red].map(|plane| plane.halved().quantized(&QUALITY_75_OF_CHROMINANCE).doubled());
    let rows = light.samples.chunks(width).zip(blue.samples.chunks(blue.width).zip(red.samples.chunks(red.width)));
    let row = |(light, (blue, red)): (&[u8], (&[u8], &[u8]))| -> Vec<[u8; 3]> {
        light.iter().zip(blue.iter().zip(red)).map(|(light, (blue, red))| pixel(*light, *blue, *red)).collect()
    };
    rows.flat_map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::written_and_read;

    #[test]
    fn a_picture_loses_what_the_library_of_the_engine_loses() {
        const WIDTH: usize = 48;
        const HEIGHT: usize = 40;
        let mut state = 1_u32;
        let mut byte = || {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (state >> 16) as u8
        };
        let pixels: Vec<[u8; 3]> = (0..WIDTH * HEIGHT)
            .map(|at| {
                let (x, y) = (at % WIDTH, at / WIDTH);
                [(x * 5) as u8, (y * 6) as u8, if x < WIDTH / 2 { byte() } else { (x * y / 8) as u8 }]
            })
            .collect();
        let hash = |bytes: Vec<u8>| {
            bytes.iter().fold(0x811c_9dc5_u32, |hash, own| (hash ^ u32::from(*own)).wrapping_mul(0x0100_0193))
        };
        assert_eq!(hash(pixels.concat()), 0x0beb_754b);
        assert_eq!(hash(written_and_read(&pixels, WIDTH).concat()), 0x656c_7334);
    }
}
