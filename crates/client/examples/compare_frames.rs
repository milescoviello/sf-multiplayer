use std::error::Error;
use std::path::Path;

use sf_client::picture::{compare, load, save};

const USAGE: &str = "usage: compare_frames REFERENCE_FOLDER CLIENT_FOLDER PLAY";

fn frames(folder: &Path, play: &str) -> Result<Vec<u32>, Box<dyn Error>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        let frame = name.strip_prefix(play).and_then(|rest| rest.strip_prefix('-')?.strip_suffix(".png"));
        found.extend(frame.and_then(|frame| frame.parse::<u32>().ok()));
    }
    found.sort_unstable();
    if found.is_empty() { Err(format!("no pictures of {play} in {}", folder.display()).into()) } else { Ok(found) }
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [reference, client, play] = &arguments[..] else { return Err(USAGE.into()) };
    let (reference, client) = (Path::new(reference), Path::new(client));
    std::fs::create_dir_all(client.join("diffs"))?;
    for frame in frames(reference, play)? {
        let recorded = load(&reference.join(format!("{play}-{frame}.png")))?;
        let own = load(&client.join(format!("{frame}.png"))).map_err(|error| format!("frame {frame}: {error}"))?;
        let found = compare(&recorded, &own).map_err(|error| format!("frame {frame}: {error}"))?;
        println!("frames/{play}-{frame} {} {}", found.exact, found.all);
        if let Some((x, y)) = found.first_difference {
            eprintln!(
                "frames/{play}-{frame}: {} pixels differ, the first at {x},{y}, a channel by at most {}",
                found.all - found.exact,
                found.largest_channel_difference
            );
        }
        save(&client.join("diffs").join(format!("{frame}.png")), found.difference.size, &found.difference.pixels)?;
    }
    Ok(())
}
