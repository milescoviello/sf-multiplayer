mod file;
mod reader;

pub use file::AssetFile;
pub use reader::{FormatError, LocalPointer, Reader, Result, fail};

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::rc::Rc;

const MONO_SCRIPT: i32 = 115;

#[derive(Clone)]
pub struct Pointer {
    pub file: Rc<AssetFile>,
    pub file_name: Rc<str>,
    pub path: i64,
}

impl Pointer {
    pub fn key(&self) -> (Rc<str>, i64) {
        (self.file_name.clone(), self.path)
    }

    pub fn class(&self) -> Option<i32> {
        self.file.class(self.path)
    }

    pub fn read(&self) -> Result<Reader<'_>> {
        self.file.object(self.path)
    }
}

pub struct GameFiles {
    directory: PathBuf,
    open: RefCell<HashMap<String, Rc<AssetFile>>>,
    script_names: HashMap<(String, i64), Rc<str>>,
}

impl GameFiles {
    pub fn open(directory: &Path) -> Result<Self> {
        let mut files =
            Self { directory: directory.to_owned(), open: RefCell::default(), script_names: HashMap::new() };
        let globals = "globalgamemanagers.assets";
        let scripts = files.file(globals)?;
        for &path in scripts.order.iter().filter(|path| scripts.class(**path) == Some(MONO_SCRIPT)) {
            files.script_names.insert((globals.to_owned(), path), scripts.object(path)?.string()?.into());
        }
        Ok(files)
    }

    pub fn file(&self, name: &str) -> Result<Rc<AssetFile>> {
        if let Some(file) = self.open.borrow().get(name) {
            return Ok(file.clone());
        }
        let place = match name.split_once('/') {
            Some(("library" | "resources", built_in)) => self.directory.join("Resources").join(built_in),
            _ => self.directory.join(name),
        };
        let file = Rc::new(AssetFile::open(&place)?);
        self.open.borrow_mut().insert(name.to_owned(), file.clone());
        Ok(file)
    }

    pub fn streamed(&self, name: &str, start: usize, size: usize) -> Result<Vec<u8>> {
        let mut file = File::open(self.directory.join(name))?;
        file.seek(SeekFrom::Start(start as u64))?;
        let mut bytes = vec![0; size];
        file.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    pub fn close(&self, name: &str) {
        self.open.borrow_mut().remove(name);
    }

    pub fn follow(&self, from: &Pointer, target: LocalPointer) -> Result<Option<Pointer>> {
        if target.is_null() {
            return Ok(None);
        }
        if target.file == 0 {
            return Ok(Some(Pointer { path: target.path, ..from.clone() }));
        }
        let Some(name) = from.file.externals.get(target.file as usize - 1) else {
            return fail(format!("{} has no external file {}", from.file_name, target.file));
        };
        let file = self.file(name)?;
        Ok(Some(Pointer { file, file_name: name.as_str().into(), path: target.path }))
    }

    pub fn script_name(&self, behaviour: &Pointer) -> Option<Rc<str>> {
        let script = behaviour.file.script(behaviour.path)?;
        let file = match script.file {
            0 => behaviour.file_name.to_string(),
            index => behaviour.file.externals.get(index as usize - 1)?.clone(),
        };
        self.script_names.get(&(file, script.path)).cloned()
    }
}
