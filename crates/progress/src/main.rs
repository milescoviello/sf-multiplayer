mod chart;
mod code;
mod compare;
mod history;
mod list;
mod methods;
mod page;
mod report;
mod treemap;

use std::error::Error;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::list::List;
use crate::report::Report;

const USAGE: &str = "usage:
  sf-progress site OUT_DIR [ROOT]    writes the picture, the page, the history and progress.json
  sf-progress json [ROOT]            prints progress.json
  sf-progress todo [CLASS]           lists the functions of the game without a counterpart, the largest first
  sf-progress note plays|maps|matches|pictures|frames    reads `NAME ALIKE ALL` lines and writes them to docs/compared
  sf-progress compare BASE HEAD      prints what differs between two progress.json files, as Markdown";
const SOURCE: &str = "https://github.com/milescoviello/sf-multiplayer/blob/main";

pub(crate) fn list(root: &Path) -> Result<List, Box<dyn Error>> {
    let list = List::parse(&std::fs::read_to_string(root.join("docs/progress.toml"))?)?;
    let missing = list.missing_proofs(root)?;
    if !missing.is_empty() {
        return Err(format!("docs/progress.toml names proofs that do not exist: {missing:?}").into());
    }
    Ok(list)
}

fn read(path: &str) -> Result<Report, Box<dyn Error>> {
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

fn site(out: &Path, root: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(out)?;
    let list = list(root)?;
    let report = list.report(root)?;
    let days = history::days(root, &out.join("trees"))?;
    let files = [
        ("progress.json", serde_json::to_string_pretty(&report)?),
        ("history.json", serde_json::to_string_pretty(&days)?),
        ("progress.svg", chart::draw(&report)),
        ("history.svg", history::draw(&days)),
        ("index.html", page::write(&report, &list.notes, &days, SOURCE)),
    ];
    for (name, text) in files {
        std::fs::write(out.join(name), text)?;
    }
    Ok(())
}

fn write_to(mut out: impl Write, text: &str) -> std::io::Result<()> {
    match out.write_all(text.as_bytes()) {
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let here = |root: Option<&&str>| PathBuf::from(root.copied().unwrap_or("."));
    match &words[..] {
        ["site", out, rest @ ..] if rest.len() < 2 => site(Path::new(out), &here(rest.first()))?,
        ["json", rest @ ..] if rest.len() < 2 => {
            let root = here(rest.first());
            let text = serde_json::to_string_pretty(&list(&root)?.report(&root)?)?;
            write_to(std::io::stdout().lock(), &(text + "\n"))?;
        }
        ["todo", class @ ..] if class.len() < 2 => {
            let text = methods::left(Path::new("."), class.first())?;
            write_to(std::io::stdout().lock(), &text)?;
        }
        ["note", of] => list::note_results(Path::new("."), of, &std::io::read_to_string(std::io::stdin())?)?,
        ["compare", base, head] => {
            let text = compare::compare(&read(base)?, &read(head)?).unwrap_or_default();
            write_to(std::io::stdout().lock(), &text)?;
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{chart, list, write_to};
    use crate::report::{AROUND_IT, CODE, GAME};

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    struct ClosedPipe;

    impl std::io::Write for ClosedPipe {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(std::io::ErrorKind::BrokenPipe, "closed"))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_closed_output_pipe_is_not_an_error() {
        assert!(write_to(ClosedPipe, "text").is_ok());
    }

    #[test]
    fn the_list_fits_the_code_and_every_part_is_drawn_once() {
        let report = list(&root()).expect("a valid list").report(&root()).expect("a report");
        let mut names: Vec<[&String; 3]> = Vec::new();
        for section in &report.sections {
            for group in &section.groups {
                names.extend(group.parts.iter().map(|part| [&section.title, &group.name, &part.name]));
            }
        }
        let parts = [GAME, AROUND_IT, CODE].map(|kinds| report.count(kinds).all).iter().sum::<usize>();
        assert_eq!(chart::draw(&report).matches("<title>").count(), parts);
        names.sort();
        names.dedup();
        assert_eq!(names.len(), parts);
    }
}
