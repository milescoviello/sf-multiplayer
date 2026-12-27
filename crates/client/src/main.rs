use std::error::Error;
use std::path::PathBuf;

use sf_client::painter::Painter;
use sf_client::render::{Gpu, view_of};
use sf_maps::draw::Art;

const SECONDS_BEFORE_A_PICTURE: f32 = 2.0;
const PICTURE_SIZE: [u32; 2] = [1920, 1080];
const PICTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const USAGE: &str = "\
usage: sf-client GAME_DATA [LEVEL]
       sf-client GAME_DATA --pictures FOLDER LEVEL...
       sf-client GAME_DATA --watch HOST:PORT [LOBBY]

GAME_DATA is the StickFight_Data folder of the installed game.
Without --pictures or --watch a window opens: arrow keys change the level, drag and scroll to look around, R resets
the view, E switches the effects, F11 fills the screen, Escape closes it.
--pictures saves LEVEL-plain.png and LEVEL-final.png per level, without and with the effects, and opens no window.
--watch joins a lobby on a server (default MAIN) and follows whatever map is loaded, with a marker per player.";

fn pictures(mut art: Art, folder: &std::path::Path, levels: &[u32]) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(folder)?;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let (gpu, _) = Gpu::open(&instance, None)?;
    let mut painter = Painter::new(gpu, PICTURE_FORMAT);
    let target = painter.gpu.target(PICTURE_SIZE, PICTURE_FORMAT);
    for level in levels {
        let scene = art.scene(*level)?;
        painter.show(&art, &scene, art.gravity()?);
        painter.step(SECONDS_BEFORE_A_PICTURE);
        for (name, with_effects) in [("plain", false), ("final", true)] {
            painter.with_effects = with_effects;
            painter.paint(&view_of(&target), PICTURE_SIZE, &[]);
            let pixels = sf_client::picture::pixels(&painter.gpu, &target)?;
            sf_client::picture::save(&folder.join(format!("{level}-{name}.png")), PICTURE_SIZE, &pixels)?;
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match words[..] {
        [data, "--watch", server, ref rest @ ..] => {
            let server: std::net::SocketAddr = server.parse()?;
            let lobby = rest.first().copied().unwrap_or("MAIN");
            let steam_id = 76_561_197_960_265_728 + std::process::id() as u64;
            sf_client::window::watch(Art::open(&PathBuf::from(data))?, server, lobby, steam_id)
        }
        [data] if data != "--help" => sf_client::window::run(Art::open(&PathBuf::from(data))?, 1),
        [data, "--pictures", folder, ref levels @ ..] if !levels.is_empty() => {
            let levels = levels.iter().map(|level| level.parse()).collect::<Result<Vec<u32>, _>>()?;
            pictures(Art::open(&PathBuf::from(data))?, &PathBuf::from(folder), &levels)
        }
        [data, level] => sf_client::window::run(Art::open(&PathBuf::from(data))?, level.parse()?),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}
