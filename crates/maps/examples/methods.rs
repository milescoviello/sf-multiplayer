use std::path::PathBuf;

use sf_maps::managed::Method;

fn in_words((name, method): (&String, &Method)) -> String {
    let uncalled = if method.is_called { "" } else { ":uncalled" };
    format!("{name}:{}{uncalled}", method.bytes)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = PathBuf::from(std::env::args().nth(1).ok_or("methods GAME_DATA")?);
    for (class, methods) in sf_maps::managed::methods_of_the_game(&data)? {
        if methods.is_empty() {
            println!("{class}");
            continue;
        }
        let methods: Vec<String> = methods.iter().map(in_words).collect();
        println!("{class}\t{}", methods.join(" "));
    }
    Ok(())
}
