use std::path::PathBuf;

const USAGE: &str = "usage: plays_on_every_map GAME_DATA FOLDER";

const ACTS: &str = "\
at 5 0 press throw
at 7 0 release throw
at 10 1 press throw
at 12 1 release throw
at 100 0 hurt 500 1
at 360 0 press jump
at 364 0 release jump
at 380 1 press punch
at 382 1 release punch
at 440 1 press jump
at 444 1 release jump
at 500 0 press punch
at 502 0 release punch
";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [data, folder] = &arguments[..] else { return Err(USAGE.into()) };
    let folder = PathBuf::from(folder);
    std::fs::create_dir_all(&folder)?;
    let pack = sf_maps::extract(data.as_ref())?.pack;
    let worlds = pack.levels.of_the_worlds();
    for map in pack.maps.iter().filter(|map| worlds.iter().any(|(_, scenes)| scenes.contains(&map.scene))) {
        let play =
            format!("match\nsteps 820\nmaps {}\npictures 330 450 610 810\nplayer 0\nplayer 1\n{ACTS}", map.scene);
        std::fs::write(folder.join(format!("{}.play", map.name.to_lowercase())), play)?;
    }
    Ok(())
}
