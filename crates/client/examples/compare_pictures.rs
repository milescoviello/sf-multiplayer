use std::collections::{BTreeSet, HashMap};
use std::error::Error;
use std::path::Path;

use sf_client::picture::{Comparison, compare, load, save};

const USAGE: &str = "usage: compare_pictures GAME_DATA REFERENCE_FOLDER CLIENT_FOLDER [LEVEL...]";

fn levels(folder: &Path, requested: &[String]) -> Result<Vec<u32>, Box<dyn Error>> {
    if !requested.is_empty() {
        return requested.iter().map(|level| Ok(level.parse()?)).collect();
    }
    let mut found = BTreeSet::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else { continue };
        let Some(level) = name.strip_suffix("-plain.png").or_else(|| name.strip_suffix("-final.png")) else {
            continue;
        };
        let Ok(level) = level.parse() else { continue };
        found.insert(level);
    }
    if found.is_empty() {
        return Err(format!("no pictures in {}", folder.display()).into());
    }
    Ok(found.into_iter().collect())
}

fn compare_one(
    reference_folder: &Path,
    client_folder: &Path,
    level: u32,
    kind: &str,
) -> Result<Comparison, Box<dyn Error>> {
    let file = format!("{level}-{kind}.png");
    let reference_path = reference_folder.join(&file);
    let client_path = client_folder.join(&file);
    let reference = load(&reference_path).map_err(|error| format!("{}: {error}", reference_path.display()))?;
    let actual = load(&client_path).map_err(|error| format!("{}: {error}", client_path.display()))?;
    let comparison = compare(&reference, &actual)
        .map_err(|error| format!("{} and {}: {error}", reference_path.display(), client_path.display()))?;
    let difference_path = client_folder.join("diffs").join(&file);
    save(&difference_path, comparison.difference.size, &comparison.difference.pixels)
        .map_err(|error| format!("{}: {error}", difference_path.display()))?;
    Ok(comparison)
}

fn report(name: &str, plain: &Comparison, final_picture: &Comparison) {
    let exact = plain.exact + final_picture.exact;
    let within_one = plain.within_one + final_picture.within_one;
    let all = plain.all + final_picture.all;
    let largest = plain.largest_channel_difference.max(final_picture.largest_channel_difference);
    println!("pictures/{name} {within_one} {all}");
    eprintln!(
        "pictures/{name}: exact {exact} of {all}; within one {within_one} of {all}; largest channel difference {largest}"
    );
    for (kind, comparison) in [("plain", plain), ("final", final_picture)] {
        eprintln!(
            "pictures/{name}/{kind}: exact {} of {}; within one {} of {}; largest channel difference {}",
            comparison.exact,
            comparison.all,
            comparison.within_one,
            comparison.all,
            comparison.largest_channel_difference
        );
        if let Some((x, y)) = comparison.first_difference {
            eprintln!("pictures/{name}/{kind}: first exact difference at {x},{y}");
        }
        if let Some((x, y)) = comparison.first_outside_tolerance {
            eprintln!("pictures/{name}/{kind}: first pixel outside tolerance at {x},{y}");
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [game_data, reference, client, requested @ ..] = &arguments[..] else { return Err(USAGE.into()) };
    let reference = Path::new(reference);
    let client = Path::new(client);
    std::fs::create_dir_all(client.join("diffs"))?;
    let maps = sf_maps::extract(game_data.as_ref())?.pack.maps;
    let names: HashMap<u32, String> = maps.into_iter().map(|map| (map.scene, map.name.to_lowercase())).collect();
    for level in levels(reference, requested)? {
        let plain = compare_one(reference, client, level, "plain")?;
        let final_picture = compare_one(reference, client, level, "final")?;
        let name = names.get(&level).cloned().unwrap_or_else(|| format!("level{level}"));
        report(&name, &plain, &final_picture);
    }
    Ok(())
}
