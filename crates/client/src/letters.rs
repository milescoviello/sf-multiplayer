use glam::Vec2;
use sf_game::tmp_text_utilities::{CharacterInfo, ZERO_WIDTH_SPACE};
use sf_maps::draw::{Along, Font, Glyph, Label, Upward};

const ADDED_TO_THE_WIDTH: f64 = 0.0001;
const ROUNDING: f32 = 0.0001;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub at: Vec2,
    pub uv: Vec2,
}

#[derive(Clone, Copy, Debug)]
struct Letter {
    glyph: Option<Glyph>,
    from: f32,
    to: f32,
}

/// The game's scripts calculate with doubles and round only what they store.
fn stored(value: f64) -> f32 {
    value as f32
}

#[derive(Debug, Default)]
struct Line {
    letters: Vec<Letter>,
}

impl Line {
    fn length(&self) -> f32 {
        self.letters.iter().rfind(|letter| letter.glyph.is_some()).map_or(0.0, |letter| letter.to)
    }
}

struct Writing<'a> {
    font: &'a Font,
    label: &'a Label,
    scale: f32,
    width: f32,
}

fn is_a_gap(letter: char) -> bool {
    letter.is_whitespace() || letter == ZERO_WIDTH_SPACE
}

impl Writing<'_> {
    fn scale_of(&self, glyph: &Glyph) -> f64 {
        f64::from(stored(f64::from(self.scale) * f64::from(glyph.scale)))
    }

    fn behind(&self, from: f32, glyph: &Glyph) -> f32 {
        let wider = if self.label.is_bold { self.font.bold_advance } else { 1.0 };
        stored(f64::from(from) + f64::from(glyph.advance) * f64::from(wider) * self.scale_of(glyph))
    }

    fn put(&self, line: &mut Line, before: Option<char>, letter: char) -> bool {
        let Some(glyph) = self.font.glyphs.get(&letter) else { return true };
        let kerning = before.and_then(|before| self.font.kerning.get(&(before, letter)));
        let scale = self.scale_of(glyph);
        let before = f64::from(line.letters.last().map_or(0.0, |last| last.to));
        let from = stored(before + f64::from(*kerning.unwrap_or(&0.0)) * scale);
        let is_seen = !is_a_gap(letter);
        let fits = !is_seen || f64::from(from) + f64::from(glyph.advance) * scale <= f64::from(self.width);
        let glyph = Letter { glyph: is_seen.then_some(*glyph), from, to: self.behind(from, glyph) };
        line.letters.push(glyph);
        fits
    }

    fn line(&self, text: &str) -> (Line, bool) {
        let (mut line, mut before, mut fits) = (Line::default(), None, true);
        for letter in text.chars() {
            fits &= self.put(&mut line, before, letter);
            if !fits && self.label.is_cut {
                line.letters.pop();
                break;
            }
            before = Some(letter);
        }
        (line, fits)
    }

    fn lines(&self, text: &str) -> (Vec<Line>, bool) {
        let mut lines = Vec::new();
        let mut all_fit = true;
        for paragraph in text.strip_suffix('\n').unwrap_or(text).split('\n') {
            let mut rest = paragraph;
            loop {
                let (line, fits) = self.line(rest);
                let turn = (!fits && self.label.wraps).then(|| self.end_of_the_line(rest)).flatten();
                let Some(turn) = turn else {
                    all_fit &= fits;
                    lines.push(line);
                    break;
                };
                lines.push(self.line(&rest[..turn]).0);
                rest = &rest[turn..];
            }
        }
        (lines, all_fit)
    }

    fn end_of_the_line(&self, text: &str) -> Option<usize> {
        let ends = text.char_indices().filter(|(_, letter)| is_a_gap(*letter) || *letter == '-');
        let ends = ends.map(|(at, letter)| at + letter.len_utf8()).filter(|end| *end < text.len());
        ends.take_while(|end| self.line(&text[..*end]).1).last()
    }

    fn step(&self) -> f32 {
        (self.font.line_height + self.label.line_spacing) * self.scale
    }

    fn height(&self, lines: usize) -> f32 {
        (self.font.ascender - self.font.descender) * self.scale + self.step() * lines.saturating_sub(1) as f32
    }

    fn corners(&self, letter: &Letter, glyph: &Glyph, above: f32, start: Vec2) -> [Corner; 4] {
        let Font { image_size, spread, bold_padding, normal_padding, italic_slant, baseline, .. } = *self.font;
        let wider = if self.label.is_bold { bold_padding } else { normal_padding };
        let padding = if self.label.has_extra_padding { self.font.extra_padding } else { self.font.padding };
        let [padding, wider] = [padding.min(spread - wider), wider].map(f64::from);
        let [size, offset, place] = [glyph.size, glyph.offset, glyph.from_the_top_left].map(|own| own.map(f64::from));
        let scale = self.scale_of(glyph);
        let left = stored(f64::from(letter.from) + (offset[0] - padding - wider) * scale);
        let right = stored(f64::from(left) + (size[0] + padding * 2.0 + wider * 2.0) * scale);
        let top = stored((f64::from(baseline) + offset[1] + padding) * scale - f64::from(above));
        let bottom = stored(f64::from(top) - (size[1] + padding * 2.0) * scale);
        let slant = if self.label.is_italic { f64::from(italic_slant) } else { 0.0 };
        let leans = stored(slant * ((offset[1] + padding + wider) * scale));
        let leans_back = stored(slant * ((offset[1] - size[1] - padding - wider) * scale));
        let [width, height] = image_size.map(f64::from);
        let uv_left = stored((place[0] - padding - wider) / width);
        let uv_right = stored((place[0] + padding + wider + size[0]) / width);
        let uv_top = stored(1.0 - (place[1] - padding - wider) / height);
        let uv_bottom = stored(1.0 - (place[1] + padding + wider + size[1]) / height);
        let corner = |x: f32, y: f32, uv: [f32; 2]| Corner { at: Vec2::new(x, y) + start, uv: uv.into() };
        [
            corner(left + leans, top, [uv_left, uv_top]),
            corner(right + leans, top, [uv_right, uv_top]),
            corner(right + leans_back, bottom, [uv_right, uv_bottom]),
            corner(left + leans_back, bottom, [uv_left, uv_bottom]),
        ]
    }

    fn rises_to_and_falls_to(&self) -> [f32; 2] {
        [self.font.ascender, self.font.descender].map(|own| stored(f64::from(own) * f64::from(self.scale)))
    }

    fn lines_further_down(&self, lines: usize) -> Vec<f32> {
        let [ascender, descender] = self.rises_to_and_falls_to().map(f64::from);
        let Font { line_height, ascender: highest, descender: lowest, .. } = *self.font;
        let gap = f64::from(stored(f64::from(line_height) - (f64::from(highest) - f64::from(lowest))));
        let step = stored(-descender + ascender + (gap + f64::from(self.label.line_spacing)) * f64::from(self.scale));
        std::iter::successors(Some(0.0), |above| Some(above + step)).take(lines).collect()
    }

    fn start_of_the_text(&self, [low, high]: [Vec2; 2], last_line: f32) -> Vec2 {
        let [left, top, _, bottom] = self.label.margins.map(f64::from);
        let [ascender, descender] = self.rises_to_and_falls_to();
        let (highest, lowest) = (f64::from(ascender), f64::from(descender - last_line));
        let y = match self.label.upward {
            Upward::Top => high.y + stored(-highest - top),
            Upward::Middle => f32::midpoint(low.y, high.y) + stored(-(highest + top + lowest - bottom) / 2.0),
            Upward::Bottom => low.y + stored(-lowest + bottom),
        };
        Vec2::new(low.x + stored(left), y)
    }

    fn start_of_a_line(&self, line: &Line) -> f32 {
        let [width, length] = [self.width, line.length()].map(f64::from);
        match self.label.along {
            Along::Left => 0.0,
            Along::Center => stored(width / 2.0 - length / 2.0),
            Along::Right => stored(width - length),
        }
    }
}

fn in_the_margins(label: &Label, [low, high]: [Vec2; 2]) -> [Vec2; 2] {
    let [left, top, right, bottom] = label.margins;
    [low + Vec2::new(left, bottom), high - Vec2::new(right, top)]
}

impl<'a> Writing<'a> {
    fn new(font: &'a Font, label: &'a Label, size: f32, [low, high]: [Vec2; 2]) -> Self {
        let [size, unit, point_size] = [size, label.units_per_point, font.point_size].map(f64::from);
        let scale = stored(size / point_size * f64::from(font.scale) * unit);
        let width = stored(f64::from((high.x - low.x).max(0.0)) + ADDED_TO_THE_WIDTH);
        Self { font, label, scale, width }
    }
}

pub fn place_of_a_letter(font: &Font, label: &Label, rect: [Vec2; 2], letter: usize) -> [Vec2; 2] {
    let [low, high] = in_the_margins(label, rect);
    let writing = Writing::new(font, label, label.size, [low, high]);
    let (middle, half) = (low.midpoint(high).y, writing.height(1) / 2.0);
    let (line, _) = writing.line(&label.text);
    let behind_the_last = line.letters.last().map_or(0.0, |own| own.to);
    let along = low.x + line.letters.get(letter).map_or(behind_the_last, |own| own.from);
    [Vec2::new(along, middle - half), Vec2::new(along, middle + half)]
}

pub fn characters_of_a_line(font: &Font, label: &Label, rect: [Vec2; 2]) -> Vec<CharacterInfo> {
    let writing = Writing::new(font, label, label.size, in_the_margins(label, rect));
    let (line, _) = writing.line(&label.text);
    let start = writing.start_of_the_text(rect, 0.0) + Vec2::new(writing.start_of_a_line(&line), 0.0);
    let [ascender, descender] = writing.rises_to_and_falls_to().map(|own| own + start.y);
    let known = label.text.chars().filter_map(|own| Some((own, font.glyphs.get(&own)?)));
    let characters = known.zip(&line.letters).map(|((character, glyph), letter)| {
        let [_, top_right, _, bottom_left] =
            writing.corners(letter, glyph, 0.0, start).map(|corner| corner.at.to_array());
        CharacterInfo { character, bottom_left, top_right, ascender, descender }
    });
    let behind = start + Vec2::new(line.letters.last().map_or(0.0, |own| own.to), 0.0);
    let [bottom_left, top_right] = [behind.to_array(); 2];
    let last = CharacterInfo { character: ZERO_WIDTH_SPACE, bottom_left, top_right, ascender, descender };
    characters.chain([last]).collect()
}

pub struct Text {
    pub scale: f32,
    pub letters: Vec<[Corner; 4]>,
}

pub fn lay(font: &Font, label: &Label, rect: [Vec2; 2]) -> Text {
    let [low, high] = in_the_margins(label, rect);
    let writing = |size: f32| Writing::new(font, label, size, [low, high]);
    let fits = |size: f32| {
        let writing = writing(size);
        let (lines, fits) = writing.lines(&label.text);
        fits && writing.height(lines.len()) <= high.y - low.y + ROUNDING
    };
    let size = label.fits_between.map_or(label.size, |[least, most]| largest(least, most, fits));
    let writing = writing(size);
    let (lines, _) = writing.lines(&label.text);
    let down = writing.lines_further_down(lines.len());
    let start = writing.start_of_the_text(rect, *down.last().unwrap_or(&0.0));
    let mut letters = Vec::new();
    for (line, above) in lines.iter().zip(down) {
        let start = Vec2::new(start.x + writing.start_of_a_line(line), start.y);
        let seen = line.letters.iter().filter_map(|letter| Some((letter, letter.glyph?)));
        letters.extend(seen.map(|(letter, glyph)| writing.corners(letter, &glyph, above, start)));
    }
    Text { scale: writing.scale, letters }
}

fn largest(least: f32, most: f32, fits: impl Fn(f32) -> bool) -> f32 {
    const STEPS_PER_POINT: f32 = 20.0;
    let (mut good, mut bad) = ((least * STEPS_PER_POINT) as u32, (most * STEPS_PER_POINT) as u32 + 1);
    while bad - good > 1 {
        let middle = u32::midpoint(good, bad);
        if fits(middle as f32 / STEPS_PER_POINT) {
            good = middle;
        } else {
            bad = middle;
        }
    }
    good as f32 / STEPS_PER_POINT
}

#[cfg(test)]
pub mod tests {
    use glam::Vec2;
    use sf_maps::draw::{Along, Font, Glyph, Label, Upward};

    use super::{Corner, lay, place_of_a_letter};

    pub fn font() -> Font {
        let glyph = |advance: f32| Glyph {
            from_the_top_left: [2.0, 2.0],
            size: [8.0, 10.0],
            offset: [1.0, 10.0],
            advance,
            scale: 1.0,
        };
        Font {
            image_size: [20.0, 20.0],
            point_size: 10.0,
            scale: 1.0,
            line_height: 14.0,
            ascender: 11.0,
            descender: -1.0,
            glyphs: [('A', glyph(10.0)), ('B', glyph(10.0)), (' ', glyph(5.0))].into(),
            kerning: [(('A', 'B'), -2.0)].into(),
            ..Font::default()
        }
    }

    pub fn label(text: &str) -> Label {
        Label {
            text: text.into(),
            font: 0,
            size: 20.0,
            units_per_point: 1.0,
            line_spacing: 0.0,
            fits_between: None,
            color: [1.0; 4],
            has_extra_padding: false,
            is_bold: false,
            is_italic: false,
            along: Along::Left,
            upward: Upward::Top,
            wraps: true,
            is_cut: false,
            margins: [0.0; 4],
        }
    }

    const ROOM: [Vec2; 2] = [Vec2::new(-50.0, -50.0), Vec2::new(50.0, 50.0)];

    fn top_left(corners: &[[Corner; 4]]) -> Vec<Vec2> {
        corners.iter().map(|letter| letter[0].at).collect()
    }

    #[test]
    fn letters_stand_side_by_side_closer_where_the_font_says_so() {
        let laid = lay(&font(), &label("AB A"), ROOM).letters;
        assert_eq!(top_left(&laid), [Vec2::new(-48.0, 48.0), Vec2::new(-32.0, 48.0), Vec2::new(-2.0, 48.0)]);
        assert_eq!((laid[0][2].at, laid[0][2].uv), (Vec2::new(-32.0, 28.0), Vec2::new(0.5, 0.4)));
    }

    #[test]
    fn text_goes_on_in_the_next_line_and_sits_in_the_middle() {
        let mut label = label("AAAA AA");
        (label.along, label.upward) = (Along::Center, Upward::Middle);
        let starts = top_left(&lay(&font(), &label, ROOM).letters);
        assert_eq!(starts[0], Vec2::new(-37.999_95, 24.0), "the library makes a line wider by 0.0001");
        assert_eq!(starts[4], Vec2::new(-17.999_95, -4.0));
        (label.along, label.upward) = (Along::Right, Upward::Bottom);
        assert_eq!(top_left(&lay(&font(), &label, ROOM).letters)[5], Vec2::new(32.0001, -28.0));
    }

    #[test]
    fn an_input_field_without_text_shows_nothing() {
        let mut font = font();
        font.glyphs.insert('\u{200b}', font.glyphs[&'A']);
        assert_eq!(top_left(&lay(&font, &label("\u{200b}"), ROOM).letters), []);
    }

    #[test]
    fn a_line_also_ends_behind_a_hyphen() {
        let mut font = font();
        font.glyphs.insert('-', font.glyphs[&'A']);
        let starts = top_left(&lay(&font, &label("AA-AAA"), ROOM).letters);
        let in_the_first_line = starts.iter().filter(|at| at.y.to_bits() == starts[0].y.to_bits()).count();
        assert_eq!(in_the_first_line, 3, "{starts:?}");
    }

    #[test]
    fn a_line_break_at_the_end_starts_no_line() {
        let starts = |text: &str| {
            let label = Label { upward: Upward::Middle, ..label(text) };
            top_left(&lay(&font(), &label, ROOM).letters)
        };
        assert_eq!(starts("AB\n"), starts("AB"));
        assert_ne!(starts("AB\n\n"), starts("AB"));
    }

    #[test]
    fn text_shrinks_to_fit_or_is_cut() {
        let mut label = label("AAAAAAAAAA");
        label.wraps = false;
        assert_eq!(lay(&font(), &label, ROOM).letters.len(), 10);
        label.is_cut = true;
        assert_eq!(lay(&font(), &label, ROOM).letters.len(), 5);
        label.fits_between = Some([4.0, 40.0]);
        let laid = lay(&font(), &label, ROOM).letters;
        assert_eq!((laid.len(), laid[9][1].at.x), (10, 49.0));
    }

    #[test]
    fn a_caret_stands_before_its_letter_or_behind_the_last() {
        for (letter, along) in [(0, -50.0), (3, -4.0), (4, 16.0), (9, 16.0)] {
            let [low, high] = place_of_a_letter(&font(), &label("AB A"), ROOM, letter);
            assert_eq!([low, high], [Vec2::new(along, -12.0), Vec2::new(along, 12.0)], "letter {letter}");
        }
    }
}
