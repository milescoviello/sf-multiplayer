use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use sf_level_editor::own_levels::OwnLevels;
use sf_maps::draw::Art;
use sf_server::{Config, Server, ping, serve_status};
use sf_world::GameFiles;
use signal_hook::consts::{SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

const USAGE: &str = "usage:
  sf-server CONFIG.toml                     run the server
  sf-server check CONFIG.toml               check a config file and its maps
  sf-server extract-maps GAME_DATA OUT.gz [WORKSHOP]
                                            save the maps of an installed game, and those in a folder of the workshop
  sf-server ping HOST:PORT                  ask a server whether it answers";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let done = match words.as_slice() {
        ["check", config] => check(config),
        ["extract-maps", game, out] => extract_maps(game, out, None),
        ["extract-maps", game, out, workshop] => extract_maps(game, out, Some(workshop.as_ref())),
        ["ping", address] => ping(address).map(|took| println!("{address} answered in {took:.1?}")),
        [config] if !config.starts_with('-') => run(config),
        _ => Err(USAGE.to_owned()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn check(config: &str) -> Result<(), String> {
    let config = Config::read(config.as_ref())?;
    config.control_token()?;
    let files = files_with_the_workshop(&config.maps, config.workshop.as_deref())?;
    Server::start(&Config { listen: ([127, 0, 0, 1], 0).into(), ..config.clone() }, files)?;
    println!("{} lobbies, the maps and the settings are fine", config.lobbies.len());
    Ok(())
}

fn files_with_the_workshop(maps: &Path, workshop: Option<&Path>) -> Result<GameFiles, String> {
    let mut files = GameFiles::read(maps)?;
    let Some(workshop) = workshop else { return Ok(files) };
    if !maps.is_dir() {
        return Err(format!(
            "{}: workshop maps are built from the data folder of the game; `sf-server extract-maps` takes them along",
            maps.display()
        ));
    }
    let named = |error: &dyn std::fmt::Display| format!("{}: {error}", workshop.display());
    let art = Art::open(maps).map_err(|error| named(&error))?;
    let added = OwnLevels::add_workshop_items_to(&mut files.pack, workshop, &files.effect_numbers, &art);
    for left_out in added.map_err(|error| named(&error))?.left_out {
        eprintln!("{left_out}, so it is left out");
    }
    Ok(files)
}

fn extract_maps(game: &str, out: &str, workshop: Option<&Path>) -> Result<(), String> {
    let files = files_with_the_workshop(Path::new(game), workshop)?;
    files.save(out.as_ref())?;
    let pack = &files.pack;
    println!("{} maps and {} weapons saved to {out}", pack.maps.len(), pack.weapons.len());
    Ok(())
}

fn run(config: &str) -> Result<(), String> {
    let config = Config::read(config.as_ref())?;
    let token = config.control_token()?;
    let server = Server::start(&config, files_with_the_workshop(&config.maps, config.workshop.as_deref())?)?;
    if let Some(address) = config.http {
        println!("status page on http://{}", serve_status(&server, address, token)?);
    }
    stop_on_signal(&server)?;
    println!("version {}: {} lobbies on {}", env!("CARGO_PKG_VERSION"), config.lobbies.len(), config.listen);
    server.run()
}

fn stop_on_signal(server: &Arc<Server>) -> Result<(), String> {
    let mut signals = Signals::new([SIGINT, SIGTERM]).map_err(|error| format!("signals: {error}"))?;
    let server = server.clone();
    std::thread::spawn(move || {
        if signals.forever().next().is_some() {
            println!("stopping");
            server.stop();
        }
    });
    Ok(())
}
