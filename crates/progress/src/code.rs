use std::collections::BTreeMap;
use std::error::Error;
use std::path::{Path, PathBuf};

const TESTS: &str = "#[cfg(test)]\nmod tests";
const OWN: &str = "crates/progress/";

pub struct Code {
    sources: BTreeMap<String, String>,
    tests: Vec<String>,
}

fn rust_files(folder: &Path, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            rust_files(&entry.path(), found)?;
        } else if entry.path().extension().is_some_and(|extension| extension == "rs") {
            found.push(entry.path());
        }
    }
    Ok(())
}

fn has_word(text: &str, word: &str) -> bool {
    let is_part = |letter: char| letter.is_alphanumeric() || letter == '_';
    text.match_indices(word)
        .any(|(at, _)| !text[..at].ends_with(is_part) && !text[at + word.len()..].starts_with(is_part))
}

fn snake_case(name: &str) -> String {
    let letters: Vec<char> = name.chars().collect();
    let mut snake = String::new();
    for (index, letter) in letters.iter().enumerate() {
        let after_a_small_one = index > 0 && letters[index - 1].is_lowercase();
        let before_a_small_one = index > 0 && letters.get(index + 1).is_some_and(|next| next.is_lowercase());
        if letter.is_uppercase() && (after_a_small_one || before_a_small_one) && !snake.ends_with('_') {
            snake.push('_');
        }
        snake.extend(letter.to_lowercase());
    }
    snake
}

fn declares(text: &str, function: &str) -> bool {
    text.contains(&format!("fn {function}(")) || text.contains(&format!("fn {function}<"))
}

fn body_of<'a>(text: &'a str, class: &str) -> impl Iterator<Item = &'a str> {
    let class = class.to_owned();
    text.split("\nimpl").skip(1).filter_map(move |rest| {
        let (head, body) = rest.split_once('{')?;
        let of = head.rsplit(" for ").next()?;
        has_word(of, &class).then(|| body.split("\n}").next())?
    })
}

fn tests_in(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split("#[test]\n").skip(1).filter(|rest| !rest.trim_start().starts_with("#[ignore")).filter_map(|rest| {
        let (_, name) = rest.split_once("fn ")?;
        Some(name.split('(').next()?.to_owned())
    })
}

impl Code {
    pub fn read(root: &Path) -> Result<Self, Box<dyn Error>> {
        let mut files = Vec::new();
        rust_files(&root.join("crates"), &mut files)?;
        let mut code = Self { sources: BTreeMap::new(), tests: Vec::new() };
        for file in files {
            let path = file.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
            let text = std::fs::read_to_string(&file)?;
            if path.starts_with(OWN) || path.contains("/examples/") {
                continue;
            }
            code.tests.extend(tests_in(&text));
            if path.contains("/src/") {
                let without_tests = text.split(TESTS).next().unwrap_or_default().to_owned();
                code.sources.insert(path, without_tests);
            }
        }
        Ok(code)
    }

    pub fn proves(&self, proof: &str) -> bool {
        if let Some(test) = proof.strip_prefix("test:") {
            return self.tests.iter().any(|known| known == test);
        }
        let Some((path, words)) = proof.split_once('#') else { return false };
        self.sources.get(path).is_some_and(|text| text.contains(words))
    }

    pub fn has_function(&self, place: &str) -> bool {
        let (path, function) = if let Some((path, function)) = place.split_once('#') {
            (path, function)
        } else if let Some((path, rest)) = place.split_once("::") {
            let Some((_, function)) = rest.rsplit_once("::") else { return false };
            (path, function)
        } else {
            return false;
        };
        self.sources.get(path).is_some_and(|text| declares(text, function))
    }

    pub fn function_named(&self, class: &str, method: &str) -> Option<String> {
        let accessor = method.strip_prefix("get_").or_else(|| method.strip_prefix("set_"));
        let (file, function) = (format!("/{}.rs", snake_case(class)), snake_case(accessor.unwrap_or(method)));
        let found = self.sources.iter().find(|(path, text)| {
            path.ends_with(&file) && declares(text, &function)
                || body_of(text, class).any(|body| declares(body, &function))
        });
        found.map(|(path, _)| format!("{path}#{function}"))
    }

    pub fn type_named(&self, class: &str) -> Option<&String> {
        let (outer, name) = class.rsplit_once('.').unwrap_or(("", class));
        let outer = outer.rsplit('.').next().unwrap_or(outer);
        let folder = format!("crates/{}/", outer.to_lowercase());
        let declares = |text: &str| ["struct", "enum"].iter().any(|kind| has_word(text, &format!("{kind} {name}")));
        let is_of_the_outer =
            |path: &str, text: &str| outer.is_empty() || path.starts_with(&folder) || has_word(text, outer);
        self.sources.iter().find(|(path, text)| declares(text) && is_of_the_outer(path, text)).map(|(path, _)| path)
    }

    pub fn runs_script(&self, name: &str) -> Option<String> {
        let (literal, declared) = (format!("\"{name}\""), format!("SCRIPT: &'static str = \"{name}\""));
        self.sources.iter().filter(|(_, text)| text.contains(&literal)).find_map(|(path, text)| {
            if !text.contains(&declared) {
                return Some(path.clone());
            }
            let mut others = self.sources.iter().filter(|(other, _)| *other != path && !other.ends_with("/lib.rs"));
            others.find(|(_, text)| has_word(text, name)).map(|(other, _)| other.clone())
        })
    }

    pub fn fingerprint(&self, crates: &[&str]) -> String {
        const START: u64 = 0xcbf2_9ce4_8422_2325;
        const PRIME: u64 = 0x0100_0000_01b3;
        let folders: Vec<String> = crates.iter().map(|name| format!("crates/{name}/src/")).collect();
        let counted = self.sources.iter().filter(|(path, _)| folders.iter().any(|folder| path.starts_with(folder)));
        let bytes = counted.flat_map(|(path, text)| path.bytes().chain(text.bytes()));
        format!("{:016x}", bytes.fold(START, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(PRIME)))
    }
}

#[cfg(test)]
pub mod tests {
    use super::{Code, has_word, tests_in};

    pub fn code(files: &[(&str, &str)]) -> Code {
        let sources = files.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect();
        Code { sources, tests: vec!["it_works".into()] }
    }

    #[test]
    fn a_script_runs_where_its_settings_are_used() {
        let reader = "impl FromScript for Wobble { const SCRIPT: &'static str = \"Wobble\"; }";
        let read_only = [("crates/a/src/wobble.rs", reader), ("crates/a/src/lib.rs", "pub use wobble::Wobble;")];
        assert_eq!(code(&read_only).runs_script("Wobble"), None);
        let used = [read_only[0], read_only[1], ("crates/a/src/walk.rs", "read::<Wobble>()")];
        assert_eq!(code(&used).runs_script("Wobble"), Some("crates/a/src/walk.rs".into()));
        let named = [("crates/a/src/spin.rs", "match script { \"Spin\" => spin() }")];
        assert_eq!(code(&named).runs_script("Spin"), Some("crates/a/src/spin.rs".into()));
        assert!(!has_word("WobbleRotation", "Wobble"));
    }

    #[test]
    fn a_method_is_found_by_its_name_and_class() {
        let code = code(&[
            ("crates/a/src/game_manager.rs", "pub fn start_match(map: u32) {}"),
            (
                "crates/a/src/x.rs",
                "\nimpl Door {\n    fn on_gui() {}\n}\nfn open() {}\nimpl Shut for AI {\n    fn is_shut<T>() {}\n}",
            ),
        ]);
        let place = |class: &str, method: &str| code.function_named(class, method);
        assert_eq!(place("GameManager", "StartMatch"), Some("crates/a/src/game_manager.rs#start_match".into()));
        assert_eq!(place("Door", "OnGUI"), Some("crates/a/src/x.rs#on_gui".into()));
        assert_eq!(place("AI", "get_IsShut"), Some("crates/a/src/x.rs#is_shut".into()));
        assert_eq!((place("Door", "Open"), place("Door", "IsShut")), (None, None));
        assert!(code.has_function("crates/a/src/x.rs#open") && !code.has_function("crates/a/src/x.rs#shut"));
        assert!(code.has_function("crates/a/src/x.rs::Door::on_gui"));
        assert!(!code.has_function("crates/a/src/x.rs::Door::missing"));
        assert_eq!(
            ["P2PPackageHandler", "AI", "SetLinePositions"].map(super::snake_case),
            ["p2p_package_handler", "ai", "set_line_positions"]
        );
    }

    #[test]
    fn a_type_inside_a_class_is_found_beside_that_class() {
        let code = code(&[
            ("crates/a/src/door.rs", "struct Door;\nenum Kind { Wood }"),
            ("crates/incontrol/src/key.rs", "pub enum Key { A }"),
            ("crates/a/src/x.rs", "enum Direction { Up }"),
        ]);
        assert!(code.type_named("Door.Kind").is_some() && code.type_named("Direction").is_some());
        assert!(code.type_named("InControl.Key").is_some());
        assert!(code.type_named("Window.Kind").is_none() && code.type_named("Door.Direction").is_none());
    }

    #[test]
    fn a_proof_is_a_test_or_words_in_a_file() {
        let code = code(&[("crates/a/src/x.rs", "fn jump() {}")]);
        assert!(code.proves("test:it_works") && code.proves("crates/a/src/x.rs#fn jump"));
        assert!(!code.proves("test:it_fails") && !code.proves("crates/a/src/x.rs#fn fly") && !code.proves("jump"));
        let text = "#[test]\nfn one() {}\n#[test]\n#[ignore = \"why\"]\nfn two() {}\nfn three() {}";
        assert_eq!(tests_in(text).collect::<Vec<_>>(), ["one"]);
    }

    #[test]
    fn a_change_of_the_code_changes_its_fingerprint() {
        let of = |text: &str| code(&[("crates/a/src/x.rs", text), ("crates/b/src/x.rs", "same")]).fingerprint(&["a"]);
        assert_eq!(of("one"), of("one"));
        assert_ne!(of("one"), of("two"));
    }
}
