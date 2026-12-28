use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde::Serialize;
use serde::de::DeserializeOwned;

pub type PackError = std::io::Error;

pub fn save(pack: &impl Serialize, path: &Path) -> Result<(), PackError> {
    let mut out = GzEncoder::new(BufWriter::new(File::create(path)?), Compression::best());
    serde_json::to_writer(&mut out, pack)?;
    out.finish()?.flush()
}

pub fn load<P: DeserializeOwned>(path: &Path) -> Result<P, PackError> {
    Ok(serde_json::from_reader(BufReader::new(GzDecoder::new(BufReader::new(File::open(path)?))))?)
}
