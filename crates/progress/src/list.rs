use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::code::Code;
use crate::methods::{Method, Methods};
use crate::report::{self, Kind, Part, Report, State};

const PLAYS: (&str, &[&str]) = ("docs/compared/plays.toml", &["characters", "physics", "runtime", "stage"]);
const MAPS: (&str, &[&str]) = ("docs/compared/maps.toml", &["characters", "physics", "runtime", "stage", "world"]);
const MATCHES: (&str, &[&str]) = ("docs/compared/matches.toml", &["characters", "game", "physics", "runtime", "stage"]);
const PICTURES: (&str, &[&str]) = ("docs/compared/pictures.toml", &["client", "maps"]);
const FRAMES: (&str, &[&str]) =
    ("docs/compared/frames.toml", &["characters", "client", "game", "maps", "physics", "runtime", "stage"]);

pub const FOLDER: &str = "docs/progress";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct List {
    #[serde(default, alias = "left_out")]
    pub notes: BTreeMap<String, String>,
    pub section: Vec<Section>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    title: String,
    kind: Kind,
    #[serde(default)]
    recordings: Vec<String>,
    group: Vec<Group>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    name: String,
    #[serde(default)]
    scenes: Vec<String>,
    #[serde(default)]
    scripts: Vec<String>,
    #[serde(default)]
    parts: Vec<String>,
    by: Option<String>,
    #[serde(default)]
    proofs: BTreeMap<String, String>,
    #[serde(default)]
    open: Vec<String>,
    #[serde(default)]
    compared_in: BTreeMap<String, Vec<String>>,
    compared_as: Option<String>,
    compared_in_play_as: Option<String>,
    #[serde(default)]
    all_compared_in: Vec<String>,
    values: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Compared {
    code: String,
    results: Results,
}

type Results = BTreeMap<String, [u32; 2]>;

impl Compared {
    fn read(root: &Path, (path, crates): (&str, &[&str]), code: &Code) -> Result<Results, Box<dyn Error>> {
        match std::fs::read_to_string(root.join(path)) {
            Ok(text) => {
                let Self { code: compared, results } = toml::from_str(&text)?;
                Ok(if compared == code.fingerprint(crates) { results } else { Results::new() })
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Results::new()),
            Err(error) => Err(error.into()),
        }
    }
}

struct Facts<'a> {
    root: &'a Path,
    code: &'a Code,
    recordings: &'a [String],
    compared: Option<&'a Results>,
    kind: Kind,
}

impl Facts<'_> {
    fn is_recorded(&self, scene: &str) -> bool {
        self.recordings.iter().any(|folder| self.root.join(folder).join(format!("{scene}.steps")).is_file())
    }

    fn is_alike(&self, names: &[String]) -> bool {
        self.compared.is_some_and(|compared| alike(compared, names))
    }

    fn valued(&self, file: &str) -> Vec<Part> {
        let text = std::fs::read_to_string(self.root.join(file)).unwrap_or_default();
        let names: BTreeSet<&str> = text.lines().filter_map(|line| line.split_whitespace().next()).collect();
        let proof = "the game's own answers, compared by the tests";
        names.into_iter().map(|name| Part { name: name.into(), state: State::Done, proof: proof.into() }).collect()
    }

    fn proven(&self, name: &str, proof: &str) -> Part {
        let state = match (self.kind, proof.starts_with("test:")) {
            _ if !self.code.proves(proof) => State::Open,
            (Kind::Extra, true) => State::Done,
            _ => State::Runs,
        };
        Part { name: name.into(), state, proof: proof.into() }
    }
}

fn open(name: &str) -> Part {
    Part { name: name.into(), state: State::Open, proof: String::new() }
}

fn alike(compared: &Results, names: &[String]) -> bool {
    let result = |wanted: &String| {
        let folder = wanted.strip_suffix('*');
        let mut found =
            compared.iter().filter(|(name, _)| folder.map_or(*name == wanted, |folder| name.starts_with(folder)));
        found.clone().next().is_some() && found.all(|(_, [alike, all])| alike == all)
    };
    !names.is_empty() && names.iter().all(result)
}

fn is_recorded_in(root: &Path, place: &str) -> bool {
    let Some((file, row)) = place.split_once('#') else { return false };
    let rows = std::fs::read_to_string(root.join(file)).unwrap_or_default();
    rows.lines().any(|line| line.split('\t').next() == Some(row))
}

fn proof_is_exact(root: &Path, proof: &str, game: &Results, pictures: &Results) -> bool {
    if let Some(place) = proof.strip_prefix("recorded in ") {
        return is_recorded_in(root, place);
    }
    let Some(names) = proof.strip_prefix("alike in ") else { return false };
    let names: Vec<String> = names.split(", ").map(str::to_owned).collect();
    [game, pictures].into_iter().any(|results| alike(results, &names))
}

impl Group {
    fn report(&self, facts: &Facts) -> report::Group {
        let scene = |name: &String| {
            let state = if facts.is_recorded(name) { State::Done } else { State::Open };
            Part { name: name.clone(), state, proof: "recorded in the game and compared by the tests".into() }
        };
        let script = |name: &String| match (self.proofs.get(name), facts.code.runs_script(name)) {
            (Some(proof), _) => facts.proven(name, proof),
            (None, Some(path)) => Part { name: name.clone(), state: State::Runs, proof: path },
            (None, None) => open(name),
        };
        let part = |name: &String| {
            let proof = self.proofs.get(name).or(self.by.as_ref());
            proof.map_or_else(|| open(name), |proof| facts.proven(name, proof))
        };
        let found = self.scenes.iter().map(scene).chain(self.scripts.iter().map(script));
        let found = found.chain(self.parts.iter().map(part)).chain(self.open.iter().map(|name| open(name)));
        let values = self.values.iter().flat_map(|file| facts.valued(file));
        let mut parts: Vec<Part> = found
            .chain(values)
            .map(|part| {
                let names = self.compared_in.get(&part.name).cloned();
                let names = names.or_else(|| {
                    let once = format!("{}{}", self.compared_as.as_ref()?, part.name);
                    let in_play = self.compared_in_play_as.as_ref().map(|all| format!("{all}{}-*", part.name));
                    Some(std::iter::once(once).chain(in_play).collect())
                });
                let names = names.unwrap_or_else(|| self.all_compared_in.clone());
                let is_alike = part.state == State::Runs && facts.is_alike(&names);
                let proof = if is_alike { format!("alike in {}", names.join(", ")) } else { part.proof.clone() };
                Part { state: if is_alike { State::Done } else { part.state }, proof, ..part }
            })
            .collect();
        parts.sort_by_key(|part| part.state);
        report::Group { name: self.name.clone(), parts }
    }
}

pub fn note_results(root: &Path, of: &str, lines: &str) -> Result<(), Box<dyn Error>> {
    let (path, crates) = match of {
        "plays" => PLAYS,
        "maps" => MAPS,
        "matches" => MATCHES,
        "pictures" => PICTURES,
        "frames" => FRAMES,
        other => return Err(format!("nothing is compared as {other}").into()),
    };
    let result = |line: &str| -> Result<(String, [u32; 2]), Box<dyn Error>> {
        let [name, alike, all] = line.split_whitespace().collect::<Vec<_>>()[..] else {
            return Err(format!("not a result: {line}").into());
        };
        Ok((name.into(), [alike.parse()?, all.parse()?]))
    };
    let results = lines.lines().map(result).collect::<Result<BTreeMap<_, _>, _>>()?;
    let compared = Compared { code: Code::read(root)?.fingerprint(crates), results };
    std::fs::create_dir_all(root.join("docs/compared"))?;
    Ok(std::fs::write(root.join(path), toml::to_string(&compared)?)?)
}

impl Section {
    fn new_scenes(&self, root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
        let mut found = Vec::new();
        for folder in &self.recordings {
            for entry in std::fs::read_dir(root.join(folder))? {
                let path = entry?.path();
                let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let is_listed = self.group.iter().any(|group| group.scenes.contains(&name));
                if path.extension().is_some_and(|extension| extension == "steps") && !is_listed {
                    found.push(name);
                }
            }
        }
        found.sort();
        Ok(found)
    }
}

const NEW: &str = "New";

impl List {
    pub fn read(root: &Path) -> Result<Self, Box<dyn Error>> {
        let files = std::fs::read_dir(root.join(FOLDER))?.map(|file| file.map(|file| file.path()));
        let mut files = files.collect::<std::io::Result<Vec<_>>>()?;
        files.sort_unstable();
        let texts = files.iter().map(std::fs::read_to_string).collect::<std::io::Result<Vec<_>>>()?;
        Ok(Self::parse(&texts.join("\n"))?)
    }

    pub fn parse(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }

    pub fn missing_proofs(&self, root: &Path) -> Result<Vec<&String>, Box<dyn Error>> {
        let code = Code::read(root)?;
        let groups = || self.section.iter().flat_map(|section| &section.group);
        let proofs = groups().flat_map(|group| group.by.iter().chain(group.proofs.values()));
        let values = groups().filter_map(|group| group.values.as_ref()).filter(|file| !root.join(file).is_file());
        Ok(proofs.filter(|proof| !code.proves(proof)).chain(values).collect())
    }

    fn methods(
        &self,
        methods: &Methods,
        root: &Path,
        code: &Code,
        game: &Results,
        pictures: &Results,
    ) -> report::Section {
        let topics = || self.section.iter().flat_map(|section| &section.group);
        let topic = |class: &str| {
            let has = |names: &[String]| names.iter().any(|name| name == class);
            topics().find(|group| has(&group.scripts) || has(&group.parts) || has(&group.open))
        };
        let judge = |method: &Method| {
            let port = methods.ported_to(method, code);
            let is_exact = |proof: &String| proof_is_exact(root, proof, game, pictures);
            let state = match &port {
                None => State::Open,
                Some(port) if port.proof.as_ref().is_some_and(is_exact) => State::Done,
                Some(_) => State::Runs,
            };
            let proof = match &port {
                Some(port) => port.in_words(),
                None => methods.open_proof(method).unwrap_or_default(),
            };
            Part { name: method.full_name(), state, proof }
        };
        let judge = |method: &Method| {
            if let Some(why) = method.does_nothing() {
                return Part { name: method.full_name(), state: State::Done, proof: why.into() };
            }
            match methods.code_of_its_coroutine(method).filter(|_| !methods.has_answer(method)) {
                Some(coroutine) => Part { name: method.full_name(), ..judge(&coroutine) },
                None => judge(method),
            }
        };
        let mut groups: BTreeMap<&str, Vec<Part>> = BTreeMap::new();
        for class in methods.classes() {
            let outer = class.split('.').next().unwrap_or(class);
            let mut parts: Vec<Part> = methods.of(class).map(|method| judge(&method)).collect();
            if parts.is_empty() {
                let made_by_the_compiler = class.starts_with('<').then_some("made by the compiler");
                let found = made_by_the_compiler.or_else(|| code.type_named(class).map(String::as_str));
                parts.push(Part {
                    name: format!("{class} (no methods)"),
                    state: if found.is_some() { State::Done } else { State::Open },
                    proof: found.unwrap_or("only holds values").into(),
                });
            }
            groups.entry(topic(outer).map_or(NEW, |group| &group.name)).or_default().extend(parts);
        }
        let groups = groups.into_iter().map(|(name, mut parts)| {
            parts.sort_by_key(|part| part.state);
            report::Group { name: name.into(), parts }
        });
        report::Section { title: "The game's own code".into(), kind: Kind::Code, groups: groups.collect() }
    }

    pub fn report(&self, root: &Path) -> Result<Report, Box<dyn Error>> {
        let code = Code::read(root)?;
        let mut game = Compared::read(root, PLAYS, &code)?;
        game.extend(Compared::read(root, MAPS, &code)?);
        game.extend(Compared::read(root, MATCHES, &code)?);
        let mut pictures = Compared::read(root, PICTURES, &code)?;
        pictures.extend(Compared::read(root, FRAMES, &code)?);
        let mut sections = Vec::new();
        for section in &self.section {
            let Section { title, kind, recordings, group } = section;
            let compared = match kind {
                Kind::Game => Some(&game),
                Kind::Look => Some(&pictures),
                Kind::Extra | Kind::Code => None,
            };
            let facts = Facts { root, code: &code, recordings, compared, kind: *kind };
            let mut groups: Vec<report::Group> = group.iter().map(|group| group.report(&facts)).collect();
            let scenes = section.new_scenes(root)?;
            if !scenes.is_empty() {
                let new = Group {
                    name: NEW.into(),
                    scenes,
                    scripts: vec![],
                    parts: vec![],
                    by: None,
                    proofs: BTreeMap::new(),
                    open: vec![],
                    compared_in: BTreeMap::new(),
                    compared_as: None,
                    compared_in_play_as: None,
                    all_compared_in: vec![],
                    values: None,
                };
                groups.push(new.report(&facts));
            }
            sections.push(report::Section { title: title.clone(), kind: *kind, groups });
        }
        let methods = Methods::read(root)?;
        if let Some(gone) = methods.without_function(&code).next() {
            return Err(format!("docs/ported names a function that does not exist: {gone}").into());
        }
        if methods.classes().next().is_some() {
            sections.push(self.methods(&methods, root, &code, &game, &pictures));
        }
        Ok(Report { sections })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Facts, Group, List, Results};
    use crate::code::tests::code;
    use crate::report::{Kind, State};

    #[test]
    fn a_part_is_done_when_its_own_result_is_alike_to_the_end() {
        let text = "name = 'Castle'\nby = 'crates/a/src/x.rs#fn'\nparts = ['1', '2', '3']\ncompared_as = 'maps/castle'";
        let group: Group = toml::from_str(text).expect("a group");
        let results = Results::from([("maps/castle1".into(), [9, 9]), ("maps/castle12".into(), [8, 9])]);
        let results = results.into_iter().chain([("maps/castle2".into(), [8, 9])]).collect();
        let code = code(&[("crates/a/src/x.rs", "fn jump() {}")]);
        let facts =
            Facts { root: ".".as_ref(), code: &code, recordings: &[], compared: Some(&results), kind: Kind::Game };
        let parts = group.report(&facts).parts;
        let done: Vec<&str> = parts.iter().filter(|part| part.state == State::Done).map(|part| &*part.name).collect();
        assert_eq!((parts.len(), done), (3, vec!["1"]));
    }

    #[test]
    fn a_map_is_done_only_when_it_is_alike_while_it_is_played_too() {
        let text = "name = 'Lava'\nby = 'crates/a/src/x.rs#fn'\nparts = ['1', '2', '3']\n\
                    compared_as = 'pictures/lava'\ncompared_in_play_as = 'frames/lava'";
        let group: Group = toml::from_str(text).expect("a group");
        let alike = ["pictures/lava1", "pictures/lava2", "pictures/lava3", "frames/lava1-330", "frames/lava2-330"];
        let mut results: Results = alike.map(|name| (name.into(), [9, 9])).into();
        results.extend([("frames/lava2-610".into(), [8, 9]), ("frames/lava10-330".into(), [8, 9])]);
        let code = code(&[("crates/a/src/x.rs", "fn draw() {}")]);
        let facts =
            Facts { root: ".".as_ref(), code: &code, recordings: &[], compared: Some(&results), kind: Kind::Look };
        let parts = group.report(&facts).parts;
        let done: Vec<&str> = parts.iter().filter(|part| part.state == State::Done).map(|part| &*part.name).collect();
        assert_eq!(done, ["1"]);
    }

    #[test]
    fn every_proof_belongs_to_a_part() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let list = List::read(&root).expect("the list");
        for group in list.section.iter().flat_map(|section| &section.group) {
            let mut proven = group.proofs.keys().chain(group.compared_in.keys());
            let stale = proven.find(|name| !group.scripts.contains(name) && !group.parts.contains(name));
            assert_eq!(stale, None, "in {}", group.name);
        }
    }
}
