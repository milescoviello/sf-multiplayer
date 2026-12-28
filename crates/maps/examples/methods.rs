use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = PathBuf::from(std::env::args().nth(1).ok_or("methods GAME_DATA")?);
    for (class, methods) in sf_maps::managed::methods_of_the_game(&data)? {
        if methods.is_empty() {
            println!("{class}");
            continue;
        }
        let methods: Vec<String> = methods.iter().map(|(name, size)| format!("{name}:{size}")).collect();
        println!("{class}\t{}", methods.join(" "));
    }
    Ok(())
}
