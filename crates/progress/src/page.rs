use std::collections::BTreeMap;
use std::fmt::Write;

use crate::chart::{color, escaped};
use crate::history::Day;
use crate::report::Report;

const STYLE: &str = "body{background:#0d1117;color:#e6edf3;font:15px/1.5 system-ui,sans-serif;max-width:1000px;\
margin:0 auto;padding:16px}img{width:100%;height:auto}a{color:#58a6ff}table{border-collapse:collapse;width:100%}\
td,th{text-align:left;padding:4px 8px;border-bottom:1px solid #30363d;vertical-align:top;overflow-wrap:anywhere}\
i{display:inline-block;width:12px;height:12px;margin-right:8px}summary{cursor:pointer;padding:6px 0;font-weight:600}\
code{color:#9198a1}";

fn proof(text: &str, source: &str) -> String {
    match (text.strip_prefix("test:"), text.split_once('#')) {
        (Some(name), _) => format!("test <code>{}</code>", escaped(name)),
        (None, Some((path, words))) => {
            format!("<a href=\"{source}/{path}\">{path}</a> <code>{}</code>", escaped(words))
        }
        (None, None) if text.starts_with("crates/") => format!("<a href=\"{source}/{text}\">{text}</a>"),
        (None, None) => escaped(text),
    }
}

pub fn write(report: &Report, notes: &BTreeMap<String, String>, days: &[Day], source: &str) -> String {
    let mut page = format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" \
         content=\"width=device-width\"><title>Stick Fight in Rust</title><style>{STYLE}</style>\
         <h1>How much of the game is rebuilt</h1><p>Counted from the code after every merge. The first map \
         holds every function of the game's own code: one is colored when a function in Rust stands for it, by the same \
         name or by an entry in docs/ported, and blue is what nothing in the game calls. A part of the game itself is \
         green when it matches a recording of the real game bit for bit. What can be seen is green when it is the same \
         picture as in the real game. The rest is green when its own test passes.</p><img src=\"progress.svg\" alt=\"Progress map\"><h2>Day by day</h2>\
         <img src=\"history.svg\" alt=\"Progress by day\">"
    );
    page += "<details><summary>As a table</summary><table><tr><th>Day<th>Game<th>Looks and the rest";
    for day in days.iter().rev() {
        let words = |[done, runs, open]: [usize; 3]| format!("{done} done, {runs} running, {open} open");
        let _ = write!(page, "<tr><td>{}<td>{}<td>{}", day.date, words(day.game), words(day.extras));
    }
    page += "</table></details><h2>Every part</h2>";
    for section in &report.sections {
        let _ = write!(page, "<details><summary>{}</summary><table>", escaped(&section.title));
        for group in &section.groups {
            for part in &group.parts {
                let _ = write!(
                    page,
                    "<tr><td><i style=\"background:{}\"></i>{}<td>{}<td>{}<td>{}",
                    color(part.state),
                    escaped(&part.name),
                    escaped(&group.name),
                    part.state.words(section.kind),
                    proof(&part.proof, source)
                );
            }
        }
        page += "</table></details>";
    }
    page += "<h2>Notes (not exclusions)</h2><table>";
    for (name, why) in notes {
        let _ = write!(page, "<tr><td>{}<td>{}", escaped(name), escaped(why));
    }
    page + "</table></html>\n"
}
