use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let data = PathBuf::from(arguments.next().ok_or("scripts GAME_DATA LEVEL...")?);
    for level in arguments {
        for (object, scripts) in sf_maps::scripts_of_level(&data, level.parse()?)? {
            println!("{level}\t{object}\t{}", scripts.join(" "));
        }
    }
    Ok(())
}
