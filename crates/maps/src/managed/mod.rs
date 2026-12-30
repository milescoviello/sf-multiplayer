mod calls;
mod layout;
mod metadata;
mod methods;
mod value;
mod wordings;
mod words;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub use methods::{Method, Methods};
pub use value::{Record, Value};

use crate::model::StatWords;
pub use crate::unity::Script;
use crate::unity::{GameFiles, Pointer, Result, fail};
use layout::Layouts;

const LIBRARIES: &str = "Managed";
const GAME_CODE: &str = "Assembly-CSharp.dll";
const MONO_BEHAVIOUR: i32 = 114;
const LEVELS: u32 = 125;

pub struct Settings {
    layouts: Layouts,
}

pub struct ScriptSettings {
    pub script: Rc<Script>,
    pub enabled: bool,
    pub values: Record,
}

impl Settings {
    pub fn new(files: &GameFiles) -> Self {
        Self { layouts: Layouts::new(&files.directory.join(LIBRARIES)) }
    }

    pub(crate) fn read(&self, files: &GameFiles, behaviour: &Pointer) -> Result<ScriptSettings> {
        let Some(script) = files.script(behaviour) else { return fail("a behaviour without a script") };
        let mut data = behaviour.read()?;
        data.pointer()?;
        let enabled = data.script_bool()?;
        data.pointer()?;
        data.string()?;
        let layout = self.layouts.of_script(&script.assembly, &script.class)?;
        let values = Record::read(&mut data, &layout)?;
        data.finish()?;
        Ok(ScriptSettings { script, enabled, values })
    }
}

pub(crate) fn lists_of_a_new(files: &GameFiles, class: &str) -> Result<Vec<Vec<String>>> {
    words::lists_of_a_new(&std::fs::read(files.directory.join(LIBRARIES).join(GAME_CODE))?, class)
}

pub(crate) fn words_for_statistics(files: &GameFiles) -> Result<StatWords> {
    wordings::words_for_statistics(&std::fs::read(files.directory.join(LIBRARIES).join(GAME_CODE))?)
}

pub fn methods_of_the_game(game_data: &Path) -> Result<Methods> {
    let libraries = game_data.join(LIBRARIES);
    let mut names = HashSet::new();
    for library in files_of(&libraries)?.iter().filter(|library| has_ending(library, "dll")) {
        names.extend(calls::texts(&std::fs::read(library)?)?);
    }
    for file in files_of(game_data)?.iter().filter(|file| has_ending(file, "assets") || file.extension().is_none()) {
        names.extend(calls::names_in_an_asset_file(&std::fs::read(file)?));
    }
    methods::methods(&std::fs::read(libraries.join(GAME_CODE))?, names)
}

fn files_of(folder: &Path) -> Result<Vec<PathBuf>> {
    let files = std::fs::read_dir(folder)?.map(|entry| entry.map(|entry| entry.path()));
    let files: Vec<PathBuf> = files.collect::<std::io::Result<_>>()?;
    Ok(files.into_iter().filter(|path| path.is_file()).collect())
}

fn has_ending(file: &Path, ending: &str) -> bool {
    file.extension().is_some_and(|own| own == ending)
}

pub fn count_scripts_and_errors(game_data: &Path) -> Result<(usize, Vec<(String, String)>)> {
    let files = GameFiles::open(game_data)?;
    let settings = Settings::new(&files);
    let mut errors: Vec<(String, String)> = Vec::new();
    let mut read = 0;
    let named = |kind: &'static str, end: &'static str| (0..LEVELS).map(move |number| format!("{kind}{number}{end}"));
    let rest = ["resources.assets".to_owned(), "globalgamemanagers.assets".to_owned()];
    for name in named("level", "").chain(named("sharedassets", ".assets")).chain(rest) {
        let file = files.file(&name)?;
        for &path in file.order.iter().filter(|path| file.class(**path) == Some(MONO_BEHAVIOUR)) {
            let behaviour = Pointer { file: file.clone(), file_name: name.as_str().into(), path };
            read += 1;
            if let Err(error) = settings.read(&files, &behaviour) {
                let script = files.script_name(&behaviour).map_or_else(|| "none".to_owned(), |name| name.to_string());
                if errors.iter().all(|(known, _)| *known != script) {
                    errors.push((script, format!("{name} object {path}: {error}")));
                }
            }
        }
        files.close(&name);
    }
    Ok((read, errors))
}
