use std::collections::HashMap;
use std::path::Path;

use super::reader::{LocalPointer, Reader, Result, fail};

const SUPPORTED_FORMAT: u32 = 17;
const MONO_BEHAVIOUR: i32 = 114;

#[derive(Clone, Copy)]
struct Entry {
    start: usize,
    size: usize,
    class: i32,
    script: Option<usize>,
}

pub struct AssetFile {
    bytes: Vec<u8>,
    entries: HashMap<i64, Entry>,
    pub order: Vec<i64>,
    scripts: Vec<LocalPointer>,
    pub externals: Vec<String>,
}

impl AssetFile {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(std::fs::read(path)?).map_err(|error| super::FormatError(format!("{}: {error}", path.display())))
    }

    fn parse(bytes: Vec<u8>) -> Result<Self> {
        let header: Vec<u32> = bytes.as_chunks().0.iter().take(4).map(|word| u32::from_be_bytes(*word)).collect();
        let [_, _, format, data_start] = header[..] else { return fail("too short for a header") };
        if format != SUPPORTED_FORMAT {
            return fail(format!("asset format {format}, this reader knows {SUPPORTED_FORMAT}"));
        }
        if bytes.get(16) != Some(&0) {
            return fail("big-endian asset file");
        }
        let mut reader = Reader::new(&bytes[20..]);
        reader.c_string()?;
        reader.i32()?;
        if reader.flag()? {
            return fail("asset file with embedded type trees");
        }
        let types = read_types(&mut reader)?;
        let mut entries = HashMap::new();
        let mut order = Vec::new();
        for _ in 0..reader.length()? {
            reader.align();
            let path = reader.i64()?;
            let start = reader.u32()? as usize + data_start as usize;
            let size = reader.u32()? as usize;
            let type_index = reader.i32()? as usize;
            let Some(&(class, script)) = types.get(type_index) else { return fail("object with an unknown type") };
            entries.insert(path, Entry { start, size, class, script });
            order.push(path);
        }
        let scripts = read_scripts(&mut reader)?;
        let externals = read_externals(&mut reader)?;
        Ok(Self { bytes, entries, order, scripts, externals })
    }

    pub fn class(&self, path: i64) -> Option<i32> {
        self.entries.get(&path).map(|entry| entry.class)
    }

    pub fn object(&self, path: i64) -> Result<Reader<'_>> {
        let Some(entry) = self.entries.get(&path) else { return fail(format!("no object {path}")) };
        match self.bytes.get(entry.start..entry.start + entry.size) {
            Some(bytes) => Ok(Reader::new(bytes)),
            None => fail(format!("object {path} lies outside the file")),
        }
    }

    pub fn script(&self, path: i64) -> Option<LocalPointer> {
        self.entries.get(&path)?.script.and_then(|index| self.scripts.get(index)).copied()
    }
}

fn read_types(reader: &mut Reader) -> Result<Vec<(i32, Option<usize>)>> {
    (0..reader.length()?)
        .map(|_| {
            let class = reader.i32()?;
            reader.flag()?;
            let script = usize::try_from(reader.i16()?).ok();
            let hashes = if class == MONO_BEHAVIOUR { 32 } else { 16 };
            reader.bytes(hashes)?;
            Ok((class, script))
        })
        .collect()
}

fn read_scripts(reader: &mut Reader) -> Result<Vec<LocalPointer>> {
    (0..reader.length()?)
        .map(|_| {
            let file = reader.i32()?;
            reader.align();
            Ok(LocalPointer { file, path: reader.i64()? })
        })
        .collect()
}

fn read_externals(reader: &mut Reader) -> Result<Vec<String>> {
    (0..reader.length()?)
        .map(|_| {
            reader.c_string()?;
            reader.bytes(20)?;
            reader.c_string()
        })
        .collect()
}
