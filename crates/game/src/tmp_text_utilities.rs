use std::ops::Range;

use sf_physics::math::Vec3;

pub const ZERO_WIDTH_SPACE: char = '\u{200b}';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaretPosition {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharacterInfo {
    pub character: char,
    pub bottom_left: [f32; 2],
    pub top_right: [f32; 2],
    pub ascender: f32,
    pub descender: f32,
}

impl CharacterInfo {
    fn is_visible(&self) -> bool {
        !self.character.is_whitespace() && self.character != ZERO_WIDTH_SPACE
    }
}

/// An input field writes a space without width behind its text, so the line always ends with one letter that no click
/// reaches.
pub struct LineOfText<'a> {
    pub letters: Vec<CharacterInfo>,
    pub transform_point: &'a dyn Fn([f32; 2]) -> Vec3,
}

impl LineOfText<'_> {
    fn corners(&self, [left, bottom]: [f32; 2], [right, top]: [f32; 2]) -> [Vec3; 4] {
        [[left, bottom], [left, top], [right, top], [right, bottom]].map(self.transform_point)
    }

    pub fn get_cursor_index_from_position(&self, position: Vec3) -> (usize, CaretPosition) {
        let nearest = self.find_nearest_character_on_line(position);
        if self.letters.len() <= 1 {
            return (nearest, CaretPosition::Left);
        }
        let letter = &self.letters[nearest];
        let [low, high] = [letter.bottom_left, letter.top_right].map(self.transform_point);
        let along = (position.x - low.x) / (high.x - low.x);
        (nearest, if along < 0.5 { CaretPosition::Left } else { CaretPosition::Right })
    }

    fn find_nearest_character_on_line(&self, position: Vec3) -> usize {
        let last = self.letters.len().saturating_sub(1);
        let (mut nearest, mut distance) = (last, f32::INFINITY);
        for (index, letter) in self.letters[..last].iter().enumerate() {
            let corners = self.corners(letter.bottom_left, letter.top_right);
            if point_intersect_rectangle(position, corners) {
                return index;
            }
            let [a, b, c, d] = corners;
            let away = [[a, b], [b, c], [c, d], [d, a]].map(|[from, to]| distance_to_line(from, to, position));
            let away = away.into_iter().fold(f32::INFINITY, |least, own| if least < own { least } else { own });
            if distance > away {
                (nearest, distance) = (index, away);
            }
        }
        nearest
    }

    pub fn find_intersecting_word(&self, position: Vec3) -> Option<Range<usize>> {
        let letters: Vec<char> = self.letters.iter().map(|own| own.character).collect();
        words(&letters).into_iter().find(|word| {
            let letters = &self.letters[word.clone()];
            let Some(first) = letters.iter().find(|own| own.is_visible()) else { return false };
            let Some(last) = letters.last() else { return false };
            let ascender = letters.iter().map(|own| own.ascender).fold(f32::NEG_INFINITY, f32::max);
            let descender = letters.iter().map(|own| own.descender).fold(f32::INFINITY, f32::min);
            let corners = self.corners([first.bottom_left[0], descender], [last.top_right[0], ascender]);
            point_intersect_rectangle(position, corners)
        })
    }
}

fn words(letters: &[char]) -> Vec<Range<usize>> {
    let is_of_a_word = |own: char| own.is_alphanumeric() || ['-', '\u{ad}', '\u{2010}', '\u{2011}'].contains(&own);
    let is_between_letters = |at: usize| {
        let around = [at.checked_sub(1), Some(at + 1)].map(|own| own.and_then(|own| letters.get(own)));
        around.into_iter().all(|own| own.is_some_and(|own| own.is_alphanumeric()))
    };
    let mut found = vec![];
    let mut begins = None;
    for (at, letter) in letters.iter().enumerate() {
        if is_of_a_word(*letter) {
            begins = begins.or(Some(at));
        } else if !(['\'', '\u{2019}'].contains(letter) && is_between_letters(at)) {
            found.extend(begins.take().map(|first| first..at));
        }
    }
    found.extend(begins.map(|first| first..letters.len()));
    found
}

fn point_intersect_rectangle(point: Vec3, [a, b, c, _]: [Vec3; 4]) -> bool {
    let (up, along) = (b - a, c - b);
    let (height, width) = (up.dot(point - a), along.dot(point - b));
    (0.0..=up.dot(up)).contains(&height) && (0.0..=along.dot(along)).contains(&width)
}

fn distance_to_line(a: Vec3, b: Vec3, point: Vec3) -> f32 {
    let (line, before) = (b - a, a - point);
    let along = line.dot(before);
    if along > 0.0 {
        return before.dot(before);
    }
    let behind = point - b;
    if line.dot(behind) > 0.0 {
        return behind.dot(behind);
    }
    let beside = before - line * (along / line.dot(line));
    beside.dot(beside)
}

#[cfg(test)]
mod tests {
    use sf_physics::math::vec3;

    use super::{CaretPosition, CharacterInfo, LineOfText, ZERO_WIDTH_SPACE, words};

    fn words_in(text: &str) -> Vec<String> {
        let letters: Vec<char> = text.chars().collect();
        words(&letters).into_iter().map(|word| letters[word].iter().collect()).collect()
    }

    #[test]
    fn a_word_keeps_its_hyphens_and_the_apostrophe_between_letters() {
        assert_eq!(words_in("don't re-use 'this' map2\u{200b}"), ["don't", "re-use", "this", "map2"]);
        assert_eq!(words_in(" .\u{200b}"), [""; 0]);
    }

    #[test]
    fn a_click_finds_the_side_of_the_nearest_letter_and_its_word() {
        let letter = |(at, character): (usize, char)| CharacterInfo {
            character,
            bottom_left: [at as f32, 0.0],
            top_right: [at as f32 + 1.0, 1.0],
            ascender: 1.0,
            descender: 0.0,
        };
        let line = |text: &str| LineOfText {
            letters: text.chars().chain([ZERO_WIDTH_SPACE]).enumerate().map(letter).collect(),
            transform_point: &|[x, y]| vec3(x, y, 0.0),
        };
        let own = line("ab cd");
        assert_eq!(own.get_cursor_index_from_position(vec3(1.25, 0.5, 0.0)), (1, CaretPosition::Left));
        assert_eq!(own.get_cursor_index_from_position(vec3(1.75, 0.5, 0.0)), (1, CaretPosition::Right));
        assert_eq!(own.get_cursor_index_from_position(vec3(9.0, 0.5, 0.0)), (4, CaretPosition::Right));
        assert_eq!(own.get_cursor_index_from_position(vec3(-9.0, 0.5, 0.0)), (0, CaretPosition::Left));
        assert_eq!(own.find_intersecting_word(vec3(4.5, 0.5, 0.0)), Some(3..5));
        assert_eq!(own.find_intersecting_word(vec3(2.5, 0.5, 0.0)), None);
        assert_eq!(line("").get_cursor_index_from_position(vec3(3.0, 0.5, 0.0)), (0, CaretPosition::Left));
    }
}
