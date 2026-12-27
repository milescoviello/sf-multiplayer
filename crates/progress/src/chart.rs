use std::fmt::Write;

use crate::treemap::{Area, cells, squarified};
use crate::{Count, Group, Section};

const WIDTH: f64 = 1000.0;
const GAP: f64 = 10.0;
const HEAD: f64 = 96.0;
const TITLE: f64 = 30.0;
const MAP: f64 = 170.0;
const BACKGROUND: &str = "#0d1117";
const EXACT: &str = "#2ea043";
const RUNS: &str = "#d29922";
const OPEN: &str = "#6e7681";
const LETTER: f64 = 7.0;
const LABEL_LETTER: f64 = 6.0;

pub fn draw(sections: &[Section]) -> String {
    let rows = sections.len().div_ceil(2);
    let height = HEAD + rows as f64 * (TITLE + MAP + GAP);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {WIDTH} {height}\" width=\"{WIDTH}\" height=\"{height}\" \
         font-family=\"sans-serif\" fill=\"#fff\">\n"
    );
    rectangle(&mut svg, Area { x: 0.0, y: 0.0, width: WIDTH, height }, BACKGROUND);
    head(&mut svg, Count::of(sections.iter().flat_map(|section| &section.group)));
    let width = (WIDTH - 3.0 * GAP) / 2.0;
    for (index, section) in sections.iter().enumerate() {
        let x = GAP + (index % 2) as f64 * (width + GAP);
        let y = HEAD + (index / 2) as f64 * (TITLE + MAP + GAP);
        draw_section(&mut svg, section, Area { x, y, width, height: MAP });
    }
    svg.push_str("</svg>\n");
    svg
}

fn head(svg: &mut String, count: Count) {
    let Count { exact, runs, all } = count;
    text(svg, GAP, 26.0, 18, &format!("The whole game on the server: {all} parts"));
    let bar = Area { x: GAP, y: 40.0, width: WIDTH - 2.0 * GAP, height: 16.0 };
    let share = |part: usize| bar.width * part as f64 / all as f64;
    rectangle(svg, bar, OPEN);
    rectangle(svg, Area { width: share(exact + runs), ..bar }, RUNS);
    rectangle(svg, Area { width: share(exact), ..bar }, EXACT);
    let open = all - exact - runs;
    let legend = [
        (EXACT, format!("{exact} same as a recording of the real game, bit for bit")),
        (RUNS, format!("{runs} on the server today, not compared yet")),
        (OPEN, format!("{open} not yet")),
    ];
    let mut x = GAP;
    for (color, words) in legend {
        rectangle(svg, Area { x, y: 67.0, width: 12.0, height: 12.0 }, color);
        text(svg, x + 18.0, 78.0, 13, &words);
        x += 50.0 + words.len() as f64 * LETTER;
    }
}

fn draw_section(svg: &mut String, section: &Section, area: Area) {
    let Count { exact, runs, all } = Count::of(&section.group);
    let state = if runs == 0 { String::new() } else { format!(", {runs} on the server today") };
    text(svg, area.x, area.y + 20.0, 15, &format!("{}: {exact} of {all} exact{state}", section.title));
    let mut groups: Vec<&Group> = section.group.iter().collect();
    groups.sort_by_key(|group| std::cmp::Reverse(group.size()));
    let sizes: Vec<usize> = groups.iter().map(|group| group.size()).collect();
    let map = Area { y: area.y + TITLE, ..area };
    for (group, place) in groups.into_iter().zip(squarified(map, &sizes)) {
        draw_group(svg, group, place);
    }
}

fn draw_group(svg: &mut String, group: &Group, area: Area) {
    let inner = Area { x: area.x + 1.0, y: area.y + 1.0, width: area.width - 2.0, height: area.height - 2.0 };
    let parts = [(&group.exact, EXACT), (&group.runs, RUNS), (&group.open, OPEN)];
    let parts = parts.into_iter().flat_map(|(names, color)| names.iter().map(move |name| (name, color)));
    for ((name, color), cell) in parts.zip(cells(inner, group.size())) {
        let Area { x, y, width, height } = cell;
        let _ = writeln!(
            svg,
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{width:.1}\" height=\"{height:.1}\" fill=\"{color}\" \
             stroke=\"{BACKGROUND}\"><title>{} {}</title></rect>",
            escaped(&group.name),
            escaped(name)
        );
    }
    let fits = ((area.width - 6.0) / LABEL_LETTER) as usize;
    let label: String = group.name.chars().take(fits).collect();
    text(svg, area.x + 5.0, area.y + 16.0, 12, label.trim_end());
}

fn rectangle(svg: &mut String, Area { x, y, width, height }: Area, color: &str) {
    let _ =
        writeln!(svg, "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{width:.1}\" height=\"{height:.1}\" fill=\"{color}\"/>");
}

fn text(svg: &mut String, x: f64, y: f64, size: u32, words: &str) {
    let _ = writeln!(
        svg,
        "<text x=\"{x:.1}\" y=\"{y:.1}\" font-size=\"{size}\" stroke=\"{BACKGROUND}\" stroke-width=\"3\" \
         paint-order=\"stroke\">{}</text>",
        escaped(words)
    );
}

fn escaped(words: &str) -> String {
    words.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
