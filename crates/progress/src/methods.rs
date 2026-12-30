use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::Write;
use std::path::Path;

use crate::code::Code;
use crate::report::{Kind, State};

const FOLDER: &str = "docs/ported";
const ALL: &str = "methods.tsv";
const OWN: &str = "own:";
const MOVE_NEXT: &str = "MoveNext";

#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    pub place: String,
    pub note: String,
    pub proof: Option<String>,
    pub inline: bool,
}

impl Port {
    pub fn in_words(&self) -> String {
        let place = if self.inline { format!("{} (inline)", self.place) } else { self.place.clone() };
        let more = self.proof.iter().chain((!self.note.is_empty()).then_some(&self.note));
        more.fold(place, |text, more| format!("{text}; {more}"))
    }
}

#[derive(Debug, PartialEq)]
enum Answer {
    PortedTo(Port),
    InlineTo(Port),
    OwnVersion(Port),
    Missing(String),
}

#[derive(Debug, PartialEq)]
pub struct Method<'a> {
    pub class: &'a str,
    pub name: &'a str,
    pub bytes: usize,
    pub is_called: bool,
}

#[derive(Debug, PartialEq)]
struct Listed {
    name: String,
    bytes: usize,
    is_called: bool,
}

#[derive(Default)]
pub struct Methods {
    listed: BTreeMap<String, Vec<Listed>>,
    answers: BTreeMap<String, Answer>,
}

impl Methods {
    pub fn read(root: &Path) -> Result<Self, Box<dyn Error>> {
        let folder = root.join(FOLDER);
        let mut methods = Self::default();
        if !folder.is_dir() {
            return Ok(methods);
        }
        methods.list(&std::fs::read_to_string(folder.join(ALL))?)?;
        for entry in std::fs::read_dir(&folder)? {
            let entry = entry?;
            if entry.file_name() != ALL {
                methods.answer(&std::fs::read_to_string(entry.path())?)?;
            }
        }
        Ok(methods)
    }

    fn list(&mut self, text: &str) -> Result<(), Box<dyn Error>> {
        for line in text.lines().filter(|line| !line.is_empty()) {
            let (class, methods) = line.split_once('\t').map_or((line, ""), |(class, methods)| (class, methods));
            let listed = |method: &str| -> Result<Listed, Box<dyn Error>> {
                let called = method.strip_suffix(":uncalled");
                let (name, bytes) =
                    called.unwrap_or(method).rsplit_once(':').ok_or_else(|| format!("no size: {method}"))?;
                Ok(Listed { name: name.into(), bytes: bytes.parse()?, is_called: called.is_none() })
            };
            let methods = if methods.is_empty() {
                Vec::new()
            } else {
                methods.split(' ').map(listed).collect::<Result<_, _>>()?
            };
            if self.listed.insert(class.into(), methods).is_some() {
                return Err(format!("two inventories for {class}").into());
            }
        }
        Ok(())
    }

    fn answer(&mut self, text: &str) -> Result<(), Box<dyn Error>> {
        for line in text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')) {
            let cells: Vec<&str> = line.split('\t').map(str::trim).collect();
            let name = cells.first().copied().unwrap_or_default();
            let verdict = cells.get(1).copied().unwrap_or_default();
            let place = cells.get(2).copied().unwrap_or_default();
            let note = cells.get(3).copied().unwrap_or_default();
            let proof = cells.get(4).copied().unwrap_or_default();
            if cells.len() > 5 {
                return Err(format!("too many cells: {line}").into());
            }
            let answer = if verdict.contains('#') || verdict.starts_with(OWN) {
                let own = verdict.starts_with(OWN);
                let port = Port {
                    place: verdict.trim_start_matches(OWN).into(),
                    note: place.into(),
                    proof: None,
                    inline: false,
                };
                if own { Answer::OwnVersion(port) } else { Answer::PortedTo(port) }
            } else {
                match verdict {
                    "port" | "inline" | "own" => {
                        if !place.contains('#') && !place.contains("::") {
                            return Err(format!("no function in {line}").into());
                        }
                        if !proof.is_empty()
                            && !["alike in ", "recorded in "].iter().any(|kind| proof.starts_with(kind))
                        {
                            return Err(format!("unknown proof in {line}").into());
                        }
                        let port = Port {
                            place: place.strip_prefix(OWN).unwrap_or(place).into(),
                            note: note.into(),
                            proof: (!proof.is_empty()).then(|| proof.into()),
                            inline: verdict == "inline",
                        };
                        match verdict {
                            "own" => Answer::OwnVersion(port),
                            "inline" => Answer::InlineTo(port),
                            _ => Answer::PortedTo(port),
                        }
                    }
                    "missing" => {
                        if !place.is_empty() && cells.len() > 3 {
                            return Err(format!("missing has a function in {line}").into());
                        }
                        Answer::Missing(if cells.len() > 3 { note.into() } else { place.into() })
                    }
                    "skip" => return Err("skipped methods are not allowed; unfinished methods stay open".into()),
                    _ => return Err(format!("not an answer: {line}").into()),
                }
            };
            if self.inventory_of(name).is_none() {
                return Err(format!("the game has no method {name}").into());
            }
            if self.answers.insert(name.into(), answer).is_some() {
                return Err(format!("two answers for {name}").into());
            }
        }
        Ok(())
    }

    pub fn without_function<'a>(&'a self, code: &'a Code) -> impl Iterator<Item = &'a String> {
        self.answers.values().filter_map(move |answer| match answer {
            Answer::PortedTo(port) | Answer::InlineTo(port) | Answer::OwnVersion(port) => {
                (!code.has_function(&port.place)).then_some(&port.place)
            }
            Answer::Missing(_) => None,
        })
    }

    pub fn classes(&self) -> impl Iterator<Item = &String> {
        self.listed.keys()
    }

    pub fn of<'a>(&'a self, class: &'a str) -> impl Iterator<Item = Method<'a>> {
        let methods = self.listed.get(class).into_iter().flatten();
        methods.map(move |Listed { name, bytes, is_called }| Method {
            class,
            name,
            bytes: *bytes,
            is_called: *is_called,
        })
    }

    pub fn ported_to(&self, method: &Method, code: &Code) -> Option<Port> {
        match self.answers.get(&method.full_name()) {
            Some(Answer::PortedTo(port) | Answer::InlineTo(port)) => Some(port.clone()),
            Some(Answer::OwnVersion(_) | Answer::Missing(_)) => None,
            None => code.function_named(method.class, method.name).map(|place| Port {
                place,
                note: String::new(),
                proof: None,
                inline: false,
            }),
        }
    }

    pub fn open_proof(&self, method: &Method) -> Option<String> {
        match self.answers.get(&method.full_name()) {
            Some(Answer::OwnVersion(port)) => {
                let mut text = port.place.clone();
                if let Some(exact) = &port.proof {
                    text = format!("{text}; {exact}");
                }
                if !port.note.is_empty() {
                    text = format!("{text}; {}", port.note);
                }
                Some(text)
            }
            Some(Answer::Missing(note)) => Some(note.clone()),
            _ => None,
        }
    }

    pub fn code_of_its_coroutine<'a>(&'a self, method: &Method<'a>) -> Option<Method<'a>> {
        let is_made_around_it = method.class.contains(">c__Iterator") && method.name != MOVE_NEXT;
        is_made_around_it.then(|| self.of(method.class).find(|other| other.name == MOVE_NEXT))?
    }

    pub fn has_answer(&self, method: &Method) -> bool {
        self.answers.contains_key(&method.full_name())
    }

    fn inventory_of(&self, full_name: &str) -> Option<(&str, usize)> {
        self.listed.iter().find_map(|(class, methods)| {
            let own = full_name.strip_prefix(class.as_str())?.strip_prefix('.')?;
            methods.iter().find(|method| method.name == own).map(|method| (class.as_str(), method.bytes))
        })
    }
}

pub fn left(root: &Path, class: Option<&&str>) -> Result<String, Box<dyn Error>> {
    let list = crate::list(root)?;
    let report = list.report(root)?;
    let methods = Methods::read(root)?;
    let mut open = Vec::new();
    for section in report.sections.iter().filter(|section| section.kind == Kind::Code) {
        for part in section.groups.iter().flat_map(|group| &group.parts) {
            if [State::Done, State::Uncalled].contains(&part.state) {
                continue;
            }
            let (class_name, bytes) = if let Some(class_name) = part.name.strip_suffix(" (no methods)") {
                (class_name, 0)
            } else {
                methods.inventory_of(&part.name).ok_or_else(|| format!("no inventory for {}", part.name))?
            };
            if class.is_some_and(|wanted| class_name != *wanted) {
                continue;
            }
            open.push((bytes, part.name.clone()));
        }
    }
    open.sort_by_key(|(bytes, _)| std::cmp::Reverse(*bytes));
    let mut text = String::new();
    for (bytes, name) in open {
        let _ = writeln!(text, "{bytes}\t{name}");
    }
    Ok(text)
}

impl Method<'_> {
    pub fn full_name(&self) -> String {
        format!("{}.{}", self.class, self.name)
    }

    pub fn does_nothing(&self) -> Option<&'static str> {
        const ONLY_RETURNS: usize = 1;
        const ONLY_CALLS_THE_ONE_OF_ITS_PARENT: usize = 7;
        match (self.bytes, self.name) {
            (0, _) => Some("the game has no code for it"),
            (ONLY_RETURNS, _) => Some("does nothing in the game"),
            (ONLY_CALLS_THE_ONE_OF_ITS_PARENT, ".ctor") => Some("a constructor that does nothing of its own"),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Methods;

    fn methods() -> Methods {
        let mut methods = Methods::default();
        let inventory =
            "A\t.ctor:7 Awake:1 Load:20 Show:7 Hide:9:uncalled\nA.<Load>c__Iterator0\t.ctor:7 Dispose:15 MoveNext:90";
        methods.list(inventory).expect("an inventory");
        methods
    }

    #[test]
    fn a_method_without_code_does_nothing() {
        let methods = methods();
        let empty: Vec<&str> =
            methods.of("A").filter(|method| method.does_nothing().is_some()).map(|method| method.name).collect();
        assert_eq!(empty, [".ctor", "Awake"]);
    }

    #[test]
    fn the_list_tells_what_nothing_calls() {
        let methods = methods();
        let uncalled: Vec<&str> =
            methods.of("A").filter(|method| !method.is_called).map(|method| method.name).collect();
        assert_eq!(uncalled, ["Hide"]);
    }

    #[test]
    fn what_is_made_around_a_coroutine_stands_for_its_code() {
        let methods = methods();
        let class = "A.<Load>c__Iterator0";
        let code: Vec<Option<&str>> = methods
            .of(class)
            .map(|method| methods.code_of_its_coroutine(&method).map(|coroutine| coroutine.name))
            .collect();
        assert_eq!(code, [Some("MoveNext"), Some("MoveNext"), None]);
        assert!(methods.of("A").all(|method| methods.code_of_its_coroutine(&method).is_none()));
    }
}
