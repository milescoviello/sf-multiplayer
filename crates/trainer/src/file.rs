use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

pub fn save(path: &Path, kind: &str, header: &impl Serialize, floats: &[&[f32]]) -> Result<(), String> {
    let unfinished = path.with_extension("unfinished");
    let written = || -> std::io::Result<()> {
        let mut file = BufWriter::new(File::create(&unfinished)?);
        writeln!(file, "{kind}\n{}", serde_json::to_string(header)?)?;
        for number in floats.iter().copied().flatten() {
            file.write_all(&number.to_le_bytes())?;
        }
        file.into_inner()?.sync_all()?;
        fs::rename(&unfinished, path)
    };
    written().map_err(|error| format!("{}: {error}", path.display()))
}

pub fn load<T: DeserializeOwned>(path: &Path, kind: &str) -> Result<(T, Vec<f32>), String> {
    let problem = |what: &dyn std::fmt::Display| format!("{}: {what}", path.display());
    let bytes = fs::read(path).map_err(|error| problem(&error))?;
    let mut parts = bytes.splitn(3, |byte| *byte == b'\n');
    let (first, header, floats) = (parts.next(), parts.next(), parts.next());
    if first != Some(kind.as_bytes()) {
        return Err(problem(&format_args!("not a file of the kind \"{kind}\"")));
    }
    let (header, floats) = header.zip(floats).ok_or_else(|| problem(&"it ends too early"))?;
    let header = serde_json::from_slice(header).map_err(|error| problem(&error))?;
    let (floats, rest) = floats.as_chunks::<4>();
    if !rest.is_empty() {
        return Err(problem(&"it ends too early"));
    }
    Ok((header, floats.iter().copied().map(f32::from_le_bytes).collect()))
}
