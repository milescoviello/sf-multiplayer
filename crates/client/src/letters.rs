use glam::Vec2;
use sf_maps::draw::{Along, Font, Glyph, Label, Upward};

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

impl Writing<'_> {
    fn advance(&self, glyph: &Glyph) -> f32 {
        glyph.advance * if self.label.is_bold { self.font.bold_advance } else { 1.0 } * self.scale * glyph.scale
    }

    fn put(&self, line: &mut Line, before: Option<char>, letter: char) -> bool {
        let Some(glyph) = self.font.glyphs.get(&letter) else { return true };
        let kerning = before.and_then(|before| self.font.kerning.get(&(before, letter)));
        let from = line.letters.last().map_or(0.0, |last| last.to) + kerning.unwrap_or(&0.0) * self.scale * glyph.scale;
        let is_seen = !letter.is_whitespace();
        let fits = !is_seen || from + glyph.advance * self.scale * glyph.scale <= self.width + ROUNDING;
        let glyph = Letter { glyph: is_seen.then_some(*glyph), from, to: from + self.advance(glyph) };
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
        let ends = text.char_indices().filter(|(_, letter)| letter.is_whitespace());
        let ends = ends.map(|(at, letter)| at + letter.len_utf8()).filter(|end| *end < text.len());
        ends.take_while(|end| self.line(&text[..*end]).1).last()
    }

    fn step(&self) -> f32 {
        (self.font.line_height + self.label.line_spacing) * self.scale
    }

    fn height(&self, lines: usize) -> f32 {
        (self.font.ascender - self.font.descender) * self.scale + self.step() * lines.saturating_sub(1) as f32
    }

    fn corners(&self, letter: &Letter, glyph: &Glyph, start: Vec2) -> [Corner; 4] {
        let Font { image_size, spread, bold_padding, normal_padding, italic_slant, baseline, .. } = *self.font;
        let scale = self.scale * glyph.scale;
        let wider = if self.label.is_bold { bold_padding } else { normal_padding };
        let padding = if self.label.has_extra_padding { self.font.extra_padding } else { self.font.padding };
        let padding = padding.min(spread - wider);
        let [size, offset, place] =
            [Vec2::from(glyph.size), Vec2::from(glyph.offset), Vec2::from(glyph.from_the_top_left)];
        let left = letter.from + (offset.x - padding - wider) * scale;
        let right = left + (size.x + 2.0 * (padding + wider)) * scale;
        let top = (baseline + offset.y + padding) * scale;
        let bottom = top - (size.y + 2.0 * padding) * scale;
        let slant = |height: f32| if self.label.is_italic { italic_slant * (height - baseline * scale) } else { 0.0 };
        let (low, high) = (place - padding - wider, place + size + padding + wider);
        let uv = |x: f32, from_the_top: f32| Vec2::new(x, image_size[1] - from_the_top) / Vec2::from(image_size);
        let corner = |x: f32, y: f32, u: f32, v: f32| Corner { at: start + Vec2::new(x + slant(y), y), uv: uv(u, v) };
        [
            corner(left, top, low.x, low.y),
            corner(right, top, high.x, low.y),
            corner(right, bottom, high.x, high.y),
            corner(left, bottom, low.x, high.y),
        ]
    }
}

fn in_the_margins(label: &Label, [low, high]: [Vec2; 2]) -> [Vec2; 2] {
    let [left, top, right, bottom] = label.margins;
    [low + Vec2::new(left, bottom), high - Vec2::new(right, top)]
}

impl<'a> Writing<'a> {
    fn new(font: &'a Font, label: &'a Label, size: f32, [low, high]: [Vec2; 2]) -> Self {
        let scale = size * label.units_per_point / font.point_size * font.scale;
        Self { font, label, scale, width: (high.x - low.x).max(0.0) }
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

pub fn lay(font: &Font, label: &Label, rect: [Vec2; 2]) -> Vec<[Corner; 4]> {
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
    let (highest, height) = (font.ascender * writing.scale, writing.height(lines.len()));
    let first = match label.upward {
        Upward::Top => high.y - highest,
        Upward::Middle => (low.y + high.y + height) / 2.0 - highest,
        Upward::Bottom => low.y + height - highest,
    };
    let mut corners = Vec::new();
    for (number, line) in lines.iter().enumerate() {
        let left_over = high.x - low.x - line.length();
        let along = match label.along {
            Along::Left => 0.0,
            Along::Center => left_over / 2.0,
            Along::Right => left_over,
        };
        let start = Vec2::new(low.x + along, first - writing.step() * number as f32);
        let seen = line.letters.iter().filter_map(|letter| Some((letter, letter.glyph?)));
        corners.extend(seen.map(|(letter, glyph)| writing.corners(letter, &glyph, start)));
    }
    corners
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
mod tests {
    use glam::Vec2;
    use sf_maps::draw::{Along, Font, Glyph, Label, Upward};

    use super::{Corner, lay, place_of_a_letter};

    fn font() -> Font {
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

    fn label(text: &str) -> Label {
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
        let laid = lay(&font(), &label("AB A"), ROOM);
        assert_eq!(top_left(&laid), [Vec2::new(-48.0, 48.0), Vec2::new(-32.0, 48.0), Vec2::new(-2.0, 48.0)]);
        assert_eq!((laid[0][2].at, laid[0][2].uv), (Vec2::new(-32.0, 28.0), Vec2::new(0.5, 0.4)));
    }

    #[test]
    fn text_goes_on_in_the_next_line_and_sits_in_the_middle() {
        let mut label = label("AAAA AA");
        (label.along, label.upward) = (Along::Center, Upward::Middle);
        let starts = top_left(&lay(&font(), &label, ROOM));
        assert_eq!(starts[0], Vec2::new(-38.0, 24.0));
        assert_eq!(starts[4], Vec2::new(-18.0, -4.0));
        (label.along, label.upward) = (Along::Right, Upward::Bottom);
        assert_eq!(top_left(&lay(&font(), &label, ROOM))[5], Vec2::new(32.0, -28.0));
    }

    #[test]
    fn a_line_break_at_the_end_starts_no_line() {
        let starts = |text: &str| {
            let label = Label { upward: Upward::Middle, ..label(text) };
            top_left(&lay(&font(), &label, ROOM))
        };
        assert_eq!(starts("AB\n"), starts("AB"));
        assert_ne!(starts("AB\n\n"), starts("AB"));
    }

    #[test]
    fn text_shrinks_to_fit_or_is_cut() {
        let mut label = label("AAAAAAAAAA");
        label.wraps = false;
        assert_eq!(lay(&font(), &label, ROOM).len(), 10);
        label.is_cut = true;
        assert_eq!(lay(&font(), &label, ROOM).len(), 5);
        label.fits_between = Some([4.0, 40.0]);
        let laid = lay(&font(), &label, ROOM);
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
