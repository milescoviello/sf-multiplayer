use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;

use crate::model::MapPack;

pub type PackError = std::io::Error;

pub fn save(pack: &MapPack, path: &Path) -> Result<(), PackError> {
    let mut out = GzEncoder::new(BufWriter::new(File::create(path)?), Compression::best());
    serde_json::to_writer(&mut out, pack)?;
    out.finish()?.flush()
}

pub fn load(path: &Path) -> Result<MapPack, PackError> {
    let pack: MapPack = serde_json::from_reader(BufReader::new(GzDecoder::new(BufReader::new(File::open(path)?))))?;
    if pack.physics.step_seconds > 0.0 {
        return Ok(pack);
    }
    Err(PackError::new(std::io::ErrorKind::InvalidData, "the map pack has no physics step"))
}
