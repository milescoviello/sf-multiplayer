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
const RESOURCE_MANAGER: i32 = 147;
const TAG_MANAGER: i32 = 78;
const GLOBALS: &str = "globalgamemanagers";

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

pub struct Script {
    pub name: Rc<str>,
    pub execution_order: i32,
    pub class: String,
    pub assembly: String,
}

impl Script {
    fn read(mut data: Reader) -> Result<Self> {
        let name = data.string()?.into();
        let execution_order = data.i32()?;
        data.bytes(16)?;
        let (class, namespace) = (data.string()?, data.string()?);
        let class = if namespace.is_empty() { class } else { format!("{namespace}.{class}") };
        Ok(Self { name, execution_order, class, assembly: data.string()? })
    }
}

pub struct GameFiles {
    pub directory: PathBuf,
    open: RefCell<HashMap<String, Rc<AssetFile>>>,
    scripts: HashMap<(String, i64), Rc<Script>>,
    tags: Vec<String>,
}

impl GameFiles {
    pub fn open(directory: &Path) -> Result<Self> {
        let mut files =
            Self { directory: directory.to_owned(), open: RefCell::default(), scripts: HashMap::new(), tags: vec![] };
        let globals = "globalgamemanagers.assets";
        let scripts = files.file(globals)?;
        for &path in scripts.order.iter().filter(|path| scripts.class(**path) == Some(MONO_SCRIPT)) {
            files.scripts.insert((globals.to_owned(), path), Rc::new(Script::read(scripts.object(path)?)?));
        }
        files.tags = files.manager(TAG_MANAGER)?.read()?.list(Reader::string)?;
        Ok(files)
    }

    pub fn manager(&self, class: i32) -> Result<Pointer> {
        let file = self.file(GLOBALS)?;
        let Some(path) = file.order.iter().copied().find(|path| file.class(*path) == Some(class)) else {
            return fail(format!("no settings of the class {class}"));
        };
        Ok(Pointer { file, file_name: GLOBALS.into(), path })
    }

    pub fn tag(&self, number: u16) -> Option<&str> {
        const FIRST_OF_THE_GAME: u16 = 20_000;
        self.tags.get(usize::from(number.checked_sub(FIRST_OF_THE_GAME)?)).map(String::as_str)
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

    pub fn resource(&self, name: &str) -> Result<Pointer> {
        let at = self.manager(RESOURCE_MANAGER)?;
        let listed = at.read()?.list(|data| Ok((data.string()?, data.pointer()?)))?;
        let Some((_, target)) = listed.into_iter().find(|(listed, _)| listed == name) else {
            return fail(format!("no resource named {name}"));
        };
        self.follow(&at, target)?.map_or_else(|| fail(format!("the resource {name} is empty")), Ok)
    }

    pub fn script_names(&self) -> Vec<(String, i32)> {
        self.scripts.values().map(|script| (script.name.to_string(), script.execution_order)).collect()
    }

    pub fn script(&self, behaviour: &Pointer) -> Option<Rc<Script>> {
        let script = behaviour.file.script(behaviour.path)?;
        let file = match script.file {
            0 => behaviour.file_name.to_string(),
            index => behaviour.file.externals.get(index as usize - 1)?.clone(),
        };
        self.scripts.get(&(file, script.path)).cloned()
    }

    pub fn script_name(&self, behaviour: &Pointer) -> Option<Rc<str>> {
        self.script(behaviour).map(|script| script.name.clone())
    }
}
