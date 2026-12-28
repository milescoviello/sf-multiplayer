use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;

use crate::code::Code;

const FOLDER: &str = "docs/ported";
const ALL: &str = "methods.tsv";
const SKIPPED: &str = "skip";
const OWN: &str = "own:";

#[derive(Debug, PartialEq)]
enum Answer {
    PortedTo(String),
    OwnVersion(String),
    Skipped,
}

#[derive(Debug, PartialEq)]
pub struct Method<'a> {
    pub class: &'a str,
    pub name: &'a str,
    pub bytes: usize,
}

#[derive(Default)]
pub struct Methods {
    bytes: BTreeMap<String, Vec<(String, usize)>>,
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
        for line in text.lines() {
            let (class, methods) = line.split_once('\t').ok_or_else(|| format!("no methods: {line}"))?;
            let sized = |method: &str| -> Result<(String, usize), Box<dyn Error>> {
                let (name, bytes) = method.rsplit_once(':').ok_or_else(|| format!("no size: {method}"))?;
                Ok((name.into(), bytes.parse()?))
            };
            self.bytes.insert(class.into(), methods.split(' ').map(sized).collect::<Result<_, _>>()?);
        }
        Ok(())
    }

    fn answer(&mut self, text: &str) -> Result<(), Box<dyn Error>> {
        for line in text.lines() {
            let cells: Vec<&str> = line.split('\t').collect();
            let (name, answer) = match cells[..] {
                [name, SKIPPED, _why] => (name, Answer::Skipped),
                [name, place] | [name, place, _] if place.contains('#') => (
                    name,
                    match place.strip_prefix(OWN) {
                        Some(place) => Answer::OwnVersion(place.into()),
                        None => Answer::PortedTo(place.into()),
                    },
                ),
                _ => return Err(format!("not an answer: {line}").into()),
            };
            let (class, method) = name.rsplit_once('.').ok_or_else(|| format!("no method: {name}"))?;
            if self.bytes.get(class).is_none_or(|methods| methods.iter().all(|(known, _)| known != method)) {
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
            Answer::PortedTo(place) | Answer::OwnVersion(place) => (!code.has_function(place)).then_some(place),
            Answer::Skipped => None,
        })
    }

    pub fn classes(&self) -> impl Iterator<Item = &String> {
        self.bytes.keys()
    }

    pub fn of<'a>(&'a self, class: &'a str) -> impl Iterator<Item = Method<'a>> {
        let methods = self.bytes.get(class).into_iter().flatten();
        methods
            .map(move |(name, bytes)| Method { class, name, bytes: *bytes })
            .filter(|method| self.answers.get(&method.full_name()) != Some(&Answer::Skipped))
    }

    pub fn ported_to(&self, method: &Method, code: &Code) -> Option<String> {
        match self.answers.get(&method.full_name()) {
            Some(Answer::PortedTo(place)) => Some(place.clone()),
            Some(Answer::OwnVersion(_) | Answer::Skipped) => None,
            None => code.function_named(method.class, method.name),
        }
    }
}

pub fn left(root: &Path, left_out: &BTreeMap<String, String>, class: Option<&&str>) -> Result<String, Box<dyn Error>> {
    let (methods, code) = (Methods::read(root)?, Code::read(root)?);
    let classes = methods.classes().filter(|name| class.map_or(!left_out.contains_key(*name), |class| name == class));
    let mut open: Vec<Method> = classes.flat_map(|name| methods.of(name)).collect();
    open.retain(|method| methods.ported_to(method, &code).is_none());
    open.sort_by_key(|method| std::cmp::Reverse(method.bytes));
    Ok(open.iter().map(|method| format!("{}\t{}\n", method.bytes, method.full_name())).collect())
}

impl Method<'_> {
    pub fn full_name(&self) -> String {
        format!("{}.{}", self.class, self.name)
    }
}
