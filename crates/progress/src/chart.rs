use std::fmt::Write;

use crate::report::{AROUND_IT, CODE, Count, GAME, Group, Kind, Report, Section, State};
use crate::treemap::{Area, cells, squarified};

const WIDTH: f64 = 1000.0;
const GAP: f64 = 10.0;
const HEAD: f64 = 3.0 * BAR_ROW;
const BAR_ROW: f64 = 92.0;
const TITLE: f64 = 30.0;
const MAP: f64 = 170.0;
const CODE_MAP: f64 = 380.0;
pub const BACKGROUND: &str = "#0d1117";
pub const DONE: &str = "#2ea043";
pub const RUNS: &str = "#d29922";
pub const UNCALLED: &str = "#1f6feb";
pub const OPEN: &str = "#6e7681";
const NEVER_CALLED: &str = "never called in the game";
const GAME_WORDS: [&str; 3] = ["the same bit for bit", "run, not bit for bit yet", "not yet"];
const OTHER_WORDS: [&str; 3] = ["the same picture, or work by their own test", "there, not proven yet", "not yet"];
const CODE_WORDS: [&str; 3] = ["ported and the same as in the game", "ported", "no counterpart named yet"];
const LETTER: f64 = 7.0;
const LABEL_LETTER: f64 = 6.0;

pub fn color(state: State) -> &'static str {
    match state {
        State::Done => DONE,
        State::Runs => RUNS,
        State::Uncalled => UNCALLED,
        State::Open => OPEN,
    }
}

pub fn draw(report: &Report) -> String {
    let (code, others): (Vec<&Section>, Vec<&Section>) =
        report.sections.iter().partition(|section| section.kind == Kind::Code);
    let top = HEAD + code.len() as f64 * (TITLE + CODE_MAP + GAP);
    let height = top + others.len().div_ceil(2) as f64 * (TITLE + MAP + GAP);
    let mut svg = opened(WIDTH, height);
    bar(&mut svg, 0.0, "Functions of the game's own code", report.count(CODE), CODE_WORDS);
    bar(&mut svg, BAR_ROW, "The game itself, against recordings of it", report.count(GAME), GAME_WORDS);
    let around = report.count(AROUND_IT);
    bar(&mut svg, 2.0 * BAR_ROW, "What it looks like, and everything around it", around, OTHER_WORDS);
    for (index, section) in code.into_iter().enumerate() {
        let y = HEAD + index as f64 * (TITLE + CODE_MAP + GAP);
        draw_section(&mut svg, section, Area { x: GAP, y, width: WIDTH - 2.0 * GAP, height: CODE_MAP });
    }
    let width = (WIDTH - 3.0 * GAP) / 2.0;
    for (index, section) in others.into_iter().enumerate() {
        let x = GAP + (index % 2) as f64 * (width + GAP);
        let y = top + (index / 2) as f64 * (TITLE + MAP + GAP);
        draw_section(&mut svg, section, Area { x, y, width, height: MAP });
    }
    svg.push_str("</svg>\n");
    svg
}

pub fn opened(width: f64, height: f64) -> String {
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" \
         height=\"{height}\" font-family=\"sans-serif\" fill=\"#fff\">\n"
    );
    rectangle(&mut svg, Area { x: 0.0, y: 0.0, width, height }, BACKGROUND);
    svg
}

fn bar(svg: &mut String, y: f64, title: &str, count: Count, meanings: [&str; 3]) {
    let Count { done, runs, uncalled, all } = count;
    let [is_done, is_running, is_open] = meanings;
    text(svg, GAP, y + 26.0, 18, &format!("{title}: {done} of {all}"));
    let bar = Area { x: GAP, y: y + 40.0, width: WIDTH - 2.0 * GAP, height: 16.0 };
    let share = |part: usize| bar.width * part as f64 / all.max(1) as f64;
    rectangle(svg, bar, OPEN);
    rectangle(svg, Area { width: share(done + runs + uncalled), ..bar }, UNCALLED);
    rectangle(svg, Area { width: share(done + runs), ..bar }, RUNS);
    rectangle(svg, Area { width: share(done), ..bar }, DONE);
    let mut x = GAP;
    let states = [
        (State::Done, done, is_done),
        (State::Runs, runs, is_running),
        (State::Open, count.open(), is_open),
        (State::Uncalled, uncalled, NEVER_CALLED),
    ];
    for (state, number, meaning) in
        states.into_iter().filter(|(state, number, _)| *state != State::Uncalled || *number > 0)
    {
        let words = format!("{number} {meaning}");
        rectangle(svg, Area { x, y: y + 67.0, width: 12.0, height: 12.0 }, color(state));
        text(svg, x + 18.0, y + 78.0, 13, &words);
        x += 50.0 + words.len() as f64 * LETTER;
    }
}

fn draw_section(svg: &mut String, section: &Section, area: Area) {
    let Count { done, runs, uncalled, all } = Count::of(&section.groups);
    let [is_done, is_running] = section.kind.short_words();
    let running = if runs == 0 { String::new() } else { format!(", {runs} {is_running}") };
    let uncalled = if uncalled == 0 { String::new() } else { format!(", {uncalled} {NEVER_CALLED}") };
    let done = format!("{}: {done} of {all} {is_done}{running}{uncalled}", section.title);
    text(svg, area.x, area.y + 20.0, 15, &done);
    let mut groups: Vec<&Group> = section.groups.iter().collect();
    groups.sort_by_key(|group| std::cmp::Reverse(group.parts.len()));
    let sizes: Vec<usize> = groups.iter().map(|group| group.parts.len()).collect();
    let map = Area { y: area.y + TITLE, ..area };
    for (group, place) in groups.into_iter().zip(squarified(map, &sizes)) {
        draw_group(svg, group, place);
    }
}

fn draw_group(svg: &mut String, group: &Group, area: Area) {
    let inner = Area { x: area.x + 1.0, y: area.y + 1.0, width: area.width - 2.0, height: area.height - 2.0 };
    for (part, cell) in group.parts.iter().zip(cells(inner, group.parts.len())) {
        let Area { x, y, width, height } = cell;
        let _ = writeln!(
            svg,
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{width:.1}\" height=\"{height:.1}\" fill=\"{}\" \
             stroke=\"{BACKGROUND}\"><title>{} {}</title></rect>",
            color(part.state),
            escaped(&group.name),
            escaped(&part.name)
        );
    }
    let fits = ((area.width - 6.0).max(0.0) / LABEL_LETTER) as usize;
    let label: String = group.name.chars().take(fits).collect();
    let _ = writeln!(
        svg,
        "<svg x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" overflow=\"hidden\">",
        area.x,
        area.y,
        area.width.max(0.0),
        area.height.max(0.0)
    );
    text(svg, 5.0, 16.0, 12, label.trim_end());
    svg.push_str("</svg>\n");
}

pub fn rectangle(svg: &mut String, Area { x, y, width, height }: Area, color: &str) {
    let _ =
        writeln!(svg, "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{width:.1}\" height=\"{height:.1}\" fill=\"{color}\"/>");
}

pub fn text(svg: &mut String, x: f64, y: f64, size: u32, words: &str) {
    let _ = writeln!(
        svg,
        "<text x=\"{x:.1}\" y=\"{y:.1}\" font-size=\"{size}\" stroke=\"{BACKGROUND}\" stroke-width=\"3\" \
         paint-order=\"stroke\">{}</text>",
        escaped(words)
    );
}

pub fn escaped(words: &str) -> String {
    words.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{Group, Part};

    #[test]
    fn small_group_labels_are_clipped_to_their_cells() {
        let group = Group {
            name: "Enemies".into(),
            parts: vec![Part { name: "AI".into(), state: State::Open, proof: String::new() }],
        };
        let area = Area { x: 10.0, y: 20.0, width: 34.0, height: 40.0 };
        let mut svg = String::new();
        draw_group(&mut svg, &group, area);
        assert!(svg.contains("<svg x=\"10.0\" y=\"20.0\" width=\"34.0\" height=\"40.0\" overflow=\"hidden\">"));
        assert!(svg.contains("<text x=\"5.0\" y=\"16.0\""));
    }
}
