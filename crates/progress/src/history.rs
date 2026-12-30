use std::error::Error;
use std::fmt::Write;
use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::chart::{DONE, OPEN, RUNS, opened, text};
use crate::list::{FOLDER, List};
use crate::report::{AROUND_IT, Count, GAME};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Day {
    pub date: String,
    pub commit: String,
    pub game: [usize; 3],
    pub extras: [usize; 3],
}

/// The list named the state of every part by hand until it was counted from the code.
#[derive(Deserialize)]
struct ByHand {
    section: Vec<HandSection>,
}

#[derive(Deserialize)]
struct HandSection {
    title: String,
    group: Vec<HandGroup>,
}

#[derive(Deserialize)]
struct HandGroup {
    #[serde(default)]
    exact: Vec<String>,
    #[serde(default)]
    runs: Vec<String>,
    #[serde(default)]
    open: Vec<String>,
}

fn git(root: &Path, words: &[&str]) -> Result<String, Box<dyn Error>> {
    let output = Command::new("git").arg("-C").arg(root).args(words).output()?;
    if !output.status.success() {
        return Err(format!("git {}: {}", words.join(" "), String::from_utf8_lossy(&output.stderr)).into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn parts(count: Count) -> [usize; 3] {
    [count.done, count.runs, count.open()]
}

fn by_hand(list: &ByHand) -> [[usize; 3]; 2] {
    let is_extra = |title: &str| ["Client", "Bot", "Modes"].iter().any(|start| title.starts_with(start));
    let mut counts = [[0; 3]; 2];
    for section in &list.section {
        let count = &mut counts[usize::from(is_extra(&section.title))];
        for group in &section.group {
            for (sum, names) in count.iter_mut().zip([&group.exact, &group.runs, &group.open]) {
                *sum += names.len();
            }
        }
    }
    counts
}

/// The list was one file at first.
fn list_at(root: &Path, commit: &str) -> Result<Option<String>, Box<dyn Error>> {
    let show = |file: &str| git(root, &["show", &format!("{commit}:{file}")]);
    if let Ok(text) = show("docs/progress.toml") {
        return Ok(Some(text));
    }
    let files = git(root, &["ls-tree", "--name-only", commit, &format!("{FOLDER}/")])?;
    let texts = files.lines().map(show).collect::<Result<Vec<_>, _>>()?;
    Ok((!texts.is_empty()).then(|| texts.join("\n")))
}

fn measure(root: &Path, commit: &str, work: &Path) -> Result<Option<[[usize; 3]; 2]>, Box<dyn Error>> {
    let Some(text) = list_at(root, commit)? else { return Ok(None) };
    let Ok(list) = List::parse(&text) else { return Ok(Some(by_hand(&toml::from_str(&text)?))) };
    let tree = work.join(commit);
    let place = tree.to_string_lossy().into_owned();
    git(root, &["worktree", "add", "--detach", "--quiet", &place, commit])?;
    let report = list.report(&tree);
    git(root, &["worktree", "remove", "--force", &place])?;
    let report = report?;
    Ok(Some([GAME, AROUND_IT].map(|kinds| parts(report.count(kinds)))))
}

pub fn days(root: &Path, work: &Path) -> Result<Vec<Day>, Box<dyn Error>> {
    let log = git(root, &["log", "--first-parent", "--date=format:%Y-%m-%d", "--format=%h %cd", "HEAD"])?;
    let mut last: Vec<(&str, &str)> = Vec::new();
    for (commit, date) in log.lines().filter_map(|line| line.split_once(' ')) {
        if last.last().is_none_or(|(_, known)| *known != date) {
            last.push((commit, date));
        }
    }
    let mut days = Vec::new();
    for (commit, date) in last.into_iter().rev() {
        if let Some([game, extras]) = measure(root, commit, work)? {
            days.push(Day { date: date.into(), commit: commit.into(), game, extras });
        }
    }
    Ok(days)
}

pub fn draw(days: &[Day]) -> String {
    const WIDTH: f64 = 1000.0;
    const PANEL: f64 = 230.0;
    let mut svg = opened(WIDTH, 2.0 * PANEL);
    let panels = [
        ("The game itself", days.iter().map(|day| day.game).collect::<Vec<_>>()),
        ("Its looks and everything around it", days.iter().map(|day| day.extras).collect()),
    ];
    for (index, (title, counts)) in panels.iter().enumerate() {
        panel(&mut svg, index as f64 * PANEL, title, days, counts);
    }
    svg.push_str("</svg>\n");
    svg
}

fn panel(svg: &mut String, top: f64, title: &str, days: &[Day], counts: &[[usize; 3]]) {
    const LEFT: f64 = 60.0;
    const RIGHT: f64 = 980.0;
    const LABELS: usize = 14;
    let (high, low) = (top + 45.0, top + 195.0);
    let most = counts.iter().map(|count| count.iter().sum::<usize>()).max().unwrap_or(1).max(1);
    text(svg, 10.0, top + 26.0, 16, title);
    let x = |index: usize| LEFT + (RIGHT - LEFT) * (index as f64 + 0.5) / days.len().max(1) as f64;
    let y = |parts: usize| low - (low - high) * parts as f64 / most as f64;
    let width = (RIGHT - LEFT) / days.len().max(1) as f64 * 0.7;
    let every = days.len().div_ceil(LABELS).max(1);
    for (index, (day, [done, runs, open])) in days.iter().zip(counts).enumerate() {
        let mut from = 0;
        for (parts, color) in [(*done, DONE), (*runs, RUNS), (*open, OPEN)] {
            let (upper, lower) = (y(from + parts), y(from));
            from += parts;
            let _ = writeln!(
                svg,
                "<rect x=\"{:.1}\" y=\"{upper:.1}\" width=\"{width:.1}\" height=\"{:.1}\" fill=\"{color}\">\
                 <title>{}: {done} done, {runs} running, {open} open</title></rect>",
                x(index) - width / 2.0,
                lower - upper,
                day.date
            );
        }
        if index % every == 0 || index + 1 == days.len() {
            text(svg, x(index) - 16.0, low + 18.0, 12, day.date.get(5..).unwrap_or(&day.date));
        }
    }
    text(svg, 14.0, high + 5.0, 12, &most.to_string());
    text(svg, 14.0, low + 4.0, 12, "0");
}
