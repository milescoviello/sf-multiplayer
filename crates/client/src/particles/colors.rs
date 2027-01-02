use sf_maps::draw::{Gradient, Tint};

pub type Color = [u8; 4];

pub const WHITE: Color = [255; 4];
const WHOLE_LIFE: f32 = 65535.0;
const SHARE_OF_A_TIME: f32 = 1.525_902_2e-5;

pub fn in_bytes(color: [f32; 4]) -> Color {
    color.map(|part| (part.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

pub fn in_shares(color: Color) -> [f32; 4] {
    color.map(|part| f32::from(part) / 255.0)
}

pub fn multiplied(one: Color, other: Color) -> Color {
    std::array::from_fn(|part| {
        let product = u32::from(one[part]) * u32::from(other[part]) + 0x80;
        ((product + (product >> 8)) >> 8) as u8
    })
}

/// A whole share is 255 and not 256, so a blend never quite reaches its second color.
fn blended(from: Color, to: Color, share: f32) -> Color {
    let share = i32::from((share * 255.0) as u8);
    std::array::from_fn(|part| {
        let [from, to] = [from[part], to[part]].map(i32::from);
        (from + (((to - from) * share + 0x80) >> 8)) as u8
    })
}

fn along<const PARTS: usize>(keys: &[(f32, [f32; PARTS])], time: f32, steps: bool) -> [f32; PARTS] {
    const SHORTEST: f32 = 1e-5;
    let [(first, _), .., (last, _)] = keys else { return [1.0; PARTS] };
    let key_time = |time: f32| (time * WHOLE_LIFE).round();
    let time = (time * WHOLE_LIFE).max(key_time(*first)).min(key_time(*last));
    let next = keys.iter().position(|(key, _)| time <= key_time(*key)).unwrap_or(keys.len() - 1);
    if steps {
        return keys[next].1;
    }
    let ((from, low), (to, high)) = (keys[next.max(1) - 1], keys[next.max(1)]);
    let [from, to] = [from, to].map(key_time);
    let share = ((time - from) / (to - from).max(SHORTEST)).min(1.0);
    std::array::from_fn(|part| (high[part] - low[part]) * share + low[part])
}

fn evaluated(gradient: &Gradient, time: f32) -> Color {
    let [red, green, blue] = along(&gradient.colors, time, gradient.steps);
    let alphas: Vec<_> = gradient.alphas.iter().map(|(time, alpha)| (*time, [*alpha])).collect();
    let [alpha] = along(&alphas, time, gradient.steps);
    in_bytes([red, green, blue, alpha])
}

pub fn at_birth(tint: &Tint, time: f32, share: f32) -> Color {
    match tint {
        Tint::Color(color) => in_bytes(*color),
        Tint::Gradient(colors) => evaluated(colors, time),
        Tint::BetweenColors(low, high) => blended(in_bytes(*low), in_bytes(*high), share),
        Tint::BetweenGradients(low, high) => blended(evaluated(low, time), evaluated(high, time), share),
        Tint::RandomColor(colors) => evaluated(colors, share),
    }
}

/// While particles live, the engine blends between the colors that a gradient has at its keys in whole bytes.
#[derive(Clone, Debug)]
pub struct Table {
    times: Vec<f32>,
    colors: Vec<Color>,
}

impl Table {
    fn of(gradient: &Gradient) -> Self {
        const MOST: usize = 16;
        let whole = |time: f32| (time * WHOLE_LIFE).round();
        let colors = gradient.colors.iter().map(|(time, _)| whole(*time) * SHARE_OF_A_TIME);
        let alphas = gradient.alphas.iter().map(|(time, _)| whole(*time) / WHOLE_LIFE);
        let mut times: Vec<f32> = colors.chain(alphas).collect();
        times.sort_by(f32::total_cmp);
        times.dedup();
        if gradient.steps {
            for time in &mut times {
                *time -= SHARE_OF_A_TIME;
            }
        }
        times.truncate(MOST - 1);
        times.push(1.0);
        Self { colors: times.iter().map(|time| evaluated(gradient, *time)).collect(), times }
    }

    fn at(&self, time: f32) -> Color {
        if self.times.iter().all(|key| *key < time) {
            return WHITE;
        }
        let next = self.times.iter().skip(1).position(|key| time < *key).map_or(self.times.len() - 1, |key| key + 1);
        let [from, to] = [self.times[next - 1], self.times[next]];
        blended(self.colors[next - 1], self.colors[next], (time - from).clamp(0.0, 1.0) * (1.0 / (to - from)))
    }
}

#[derive(Clone, Debug)]
pub enum OverLife {
    Plain(Tint),
    Along(Box<Table>),
    Between(Box<[Table; 2]>),
}

impl OverLife {
    pub fn of(tint: &Tint) -> Self {
        match tint {
            Tint::Gradient(colors) => Self::Along(Table::of(colors).into()),
            Tint::BetweenGradients(low, high) => Self::Between(Box::new([low, high].map(Table::of))),
            other => Self::Plain(other.clone()),
        }
    }

    pub fn at(&self, life: f32, share: f32) -> Color {
        match self {
            Self::Plain(tint) => at_birth(tint, life, share),
            Self::Along(table) => table.at(life),
            Self::Between(tables) => {
                let [low, high] = tables.each_ref().map(|table| table.at(life));
                blended(low, high, share)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::draw::{Gradient, Tint};

    use super::{OverLife, WHITE, at_birth, blended, multiplied};

    const TIMES: [f32; 9] = [0.0, 0.07, 0.1, 0.3, 0.45779, 0.61, 0.9, 0.9999, 1.0];

    fn gradient(colors: &[(u16, [f32; 3])], alphas: &[(u16, f32)], steps: bool) -> Gradient {
        let share = |time: u16| f32::from(time) / 65535.0;
        Gradient {
            colors: colors.iter().map(|(time, color)| (share(*time), *color)).collect(),
            alphas: alphas.iter().map(|(time, alpha)| (share(*time), *alpha)).collect(),
            steps,
        }
    }

    #[test]
    fn colors_are_those_of_the_engine() {
        let recorded: [(Gradient, [u32; 9], [u32; 9]); 3] = [
            (
                gradient(
                    &[(0, [1.0, 0.5, 0.25]), (20_000, [0.1, 0.9, 0.3]), (65_535, [0.0, 0.0, 1.0])],
                    &[(0, 1.0), (30_000, 0.35), (65_535, 0.0)],
                    false,
                ),
                [
                    0xff80_40ff,
                    0xca97_43e6,
                    0xb4a1_44db,
                    0x1de4_4c92,
                    0x14b3_7459,
                    0x0e81_9b40,
                    0x0421_e510,
                    0x0000_ff00,
                    0x0000_ff00,
                ],
                [
                    0xff80_40ff,
                    0xcb97_43e6,
                    0xb5a1_44db,
                    0x1fe4_4d94,
                    0x14b3_7459,
                    0x0e81_9b40,
                    0x0422_e411,
                    0x0001_fe01,
                    0x0000_ff00,
                ],
            ),
            (
                gradient(
                    &[(6553, [0.2, 0.4, 0.6]), (58_981, [0.9, 0.1, 0.5])],
                    &[(0, 0.0), (9000, 0.8), (65_535, 0.2)],
                    false,
                ),
                [
                    0x3366_9900,
                    0x3366_9968,
                    0x3366_9995,
                    0x6053_93af,
                    0x8344_8e93,
                    0xa535_8978,
                    0xe619_8045,
                    0xe619_8033,
                    0xe619_8033,
                ],
                [
                    0x3366_9900,
                    0x3366_9968,
                    0x3366_9995,
                    0x5f53_93b0,
                    0x8243_8e94,
                    0xa535_8979,
                    0xe619_8045,
                    0xe619_8033,
                    0xe619_8033,
                ],
            ),
            (
                gradient(
                    &[(10_000, [1.0, 0.0, 0.0]), (40_000, [0.0, 1.0, 0.0]), (65_535, [0.0, 0.0, 1.0])],
                    &[(0, 1.0), (65_535, 0.5)],
                    true,
                ),
                [
                    0xff00_00ff,
                    0xff00_0080,
                    0xff00_0080,
                    0x00ff_0080,
                    0x00ff_0080,
                    0x00ff_0080,
                    0x0000_ff80,
                    0x0000_ff80,
                    0x0000_ff80,
                ],
                [
                    0xff00_00ff,
                    0xff00_00c5,
                    0xff00_00ac,
                    0xad52_0080,
                    0x56a9_0080,
                    0x02fd_0080,
                    0x0043_bc80,
                    0x0002_fd80,
                    0x0000_ff80,
                ],
            ),
        ];
        for (number, (gradient, born, living)) in recorded.into_iter().enumerate() {
            let tint = Tint::Gradient(gradient);
            let over_life = OverLife::of(&tint);
            let words = |color: [u8; 4]| format!("{:08x}", u32::from_be_bytes(color));
            for ((time, born), living) in TIMES.into_iter().zip(born).zip(living) {
                assert_eq!(words(at_birth(&tint, time, 0.0)), format!("{born:08x}"), "{number} born at {time}");
                assert_eq!(words(over_life.at(time, 0.0)), format!("{living:08x}"), "{number} living at {time}");
            }
        }
    }

    #[test]
    fn white_keeps_a_color_and_a_blend_stops_short_of_its_end() {
        let color = [0, 1, 127, 254];
        assert_eq!(multiplied(color, WHITE), color);
        assert_eq!(multiplied([255, 128, 10, 3], [128, 128, 128, 128]), [128, 64, 5, 2]);
        assert_eq!(blended([0, 255, 10, 7], [255, 0, 20, 7], 1.0), [254, 1, 20, 7]);
        assert_eq!(blended([0, 255, 10, 7], [255, 0, 20, 7], 0.0), [0, 255, 10, 7]);
    }
}
