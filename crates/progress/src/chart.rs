use std::fmt::Write;

use crate::report::{Count, Group, Report, Section, State};
use crate::treemap::{Area, cells, squarified};

const WIDTH: f64 = 1000.0;
const GAP: f64 = 10.0;
const HEAD: f64 = 2.0 * BAR_ROW;
const BAR_ROW: f64 = 92.0;
const TITLE: f64 = 30.0;
const MAP: f64 = 170.0;
pub const BACKGROUND: &str = "#0d1117";
pub const DONE: &str = "#2ea043";
pub const RUNS: &str = "#d29922";
pub const OPEN: &str = "#6e7681";
const GAME_WORDS: [&str; 3] = ["the same bit for bit", "run, not bit for bit yet", "not yet"];
const OTHER_WORDS: [&str; 3] = ["the same picture, or work by their own test", "there, not proven yet", "not yet"];
const LETTER: f64 = 7.0;
const LABEL_LETTER: f64 = 6.0;

pub fn color(state: State) -> &'static str {
    match state {
        State::Done => DONE,
        State::Runs => RUNS,
        State::Open => OPEN,
    }
}

pub fn draw(report: &Report) -> String {
    let rows = report.sections.len().div_ceil(2);
    let height = HEAD + rows as f64 * (TITLE + MAP + GAP);
    let mut svg = opened(WIDTH, height);
    bar(&mut svg, 0.0, "The game itself, against recordings of it", report.count(true), GAME_WORDS);
    bar(&mut svg, BAR_ROW, "What it looks like, and everything around it", report.count(false), OTHER_WORDS);
    let width = (WIDTH - 3.0 * GAP) / 2.0;
    for (index, section) in report.sections.iter().enumerate() {
        let x = GAP + (index % 2) as f64 * (width + GAP);
        let y = HEAD + (index / 2) as f64 * (TITLE + MAP + GAP);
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
    let Count { done, runs, all } = count;
    text(svg, GAP, y + 26.0, 18, &format!("{title}: {done} of {all} parts"));
    let bar = Area { x: GAP, y: y + 40.0, width: WIDTH - 2.0 * GAP, height: 16.0 };
    let share = |part: usize| bar.width * part as f64 / all.max(1) as f64;
    rectangle(svg, bar, OPEN);
    rectangle(svg, Area { width: share(done + runs), ..bar }, RUNS);
    rectangle(svg, Area { width: share(done), ..bar }, DONE);
    let mut x = GAP;
    let states = [(State::Done, done), (State::Runs, runs), (State::Open, count.open())];
    for ((state, number), meaning) in states.into_iter().zip(meanings) {
        let words = format!("{number} {meaning}");
        rectangle(svg, Area { x, y: y + 67.0, width: 12.0, height: 12.0 }, color(state));
        text(svg, x + 18.0, y + 78.0, 13, &words);
        x += 50.0 + words.len() as f64 * LETTER;
    }
}

fn draw_section(svg: &mut String, section: &Section, area: Area) {
    let Count { done, runs, all } = Count::of(&section.groups);
    let [is_done, is_running] = section.kind.short_words();
    let running = if runs == 0 { String::new() } else { format!(", {runs} {is_running}") };
    let done = format!("{}: {done} of {all} {is_done}{running}", section.title);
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
    let fits = ((area.width - 6.0) / LABEL_LETTER) as usize;
    let label: String = group.name.chars().take(fits).collect();
    text(svg, area.x + 5.0, area.y + 16.0, 12, label.trim_end());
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
