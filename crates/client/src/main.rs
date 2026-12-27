mod grading;
mod painter;
mod picture;
mod place;
mod render;
mod view;
mod window;

use std::error::Error;
use std::path::PathBuf;

use painter::Painter;
use render::{Gpu, view_of};
use sf_maps::draw::Art;

const PICTURE_SIZE: [u32; 2] = [1920, 1080];
const PICTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const USAGE: &str = "\
usage: sf-client GAME_DATA [LEVEL]
       sf-client GAME_DATA --pictures FOLDER LEVEL...

GAME_DATA is the StickFight_Data folder of the installed game.
Without --pictures a window opens: arrow keys change the level, drag and scroll to look around, R resets the view,
E switches the effects, F11 fills the screen, Escape closes it.
--pictures saves LEVEL-plain.png and LEVEL-final.png per level, without and with the effects, and opens no window.";

fn pictures(mut art: Art, folder: &std::path::Path, levels: &[u32]) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(folder)?;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let (gpu, _) = Gpu::open(&instance, None)?;
    let mut painter = Painter::new(gpu, PICTURE_FORMAT);
    let target = painter.gpu.target(PICTURE_SIZE, PICTURE_FORMAT);
    for level in levels {
        let scene = art.scene(*level)?;
        painter.show(&art, &scene);
        for (name, with_effects) in [("plain", false), ("final", true)] {
            painter.with_effects = with_effects;
            painter.paint(&view_of(&target), PICTURE_SIZE);
            let pixels = picture::pixels(&painter.gpu, &target)?;
            picture::save(&folder.join(format!("{level}-{name}.png")), PICTURE_SIZE, &pixels)?;
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match words[..] {
        [data] if data != "--help" => window::run(Art::open(&PathBuf::from(data))?, 1),
        [data, "--pictures", folder, ref levels @ ..] if !levels.is_empty() => {
            let levels = levels.iter().map(|level| level.parse()).collect::<Result<Vec<u32>, _>>()?;
            pictures(Art::open(&PathBuf::from(data))?, &PathBuf::from(folder), &levels)
        }
        [data, level] => window::run(Art::open(&PathBuf::from(data))?, level.parse()?),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}
