use std::error::Error;
use std::path::{Path, PathBuf};

use sf_client::net::Role;
use sf_client::painter::{Loose, Painter};
use sf_client::render::{Gpu, view_of};
use sf_client::speaker::Speaker;
use sf_client::window;
use sf_maps::draw::Art;

const SECONDS_BEFORE_A_PICTURE: f32 = 0.0;
const PICTURE_SIZE: [u32; 2] = [1920, 1080];
const PICTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const USAGE: &str = "\
usage: sf-client GAME_DATA [LEVEL] [--silent]
       sf-client GAME_DATA --pictures FOLDER LEVEL...
       sf-client GAME_DATA --shot FILE [LEVEL]
       sf-client GAME_DATA --watch HOST:PORT [LOBBY] [--silent]
       sf-client GAME_DATA --play HOST:PORT [LOBBY] [--silent]
       sf-client GAME_DATA --local [--silent]
       sf-client GAME_DATA --custom FOLDER NAME [--silent]
       sf-client GAME_DATA --workshop FOLDER ITEM [--silent]
       sf-client GAME_DATA --replay FILE [--silent]

GAME_DATA is the StickFight_Data folder of the installed game.
Without --pictures, --watch or --play a window opens: arrow keys change the level, drag and scroll to look around,
R resets the view, E switches the effects, M toggles the menu, O shows options. In options, arrow keys select a row and
change its value, or click a row. F11 toggles fullscreen, Escape closes it or goes back from options.
SF_CLIENT_OPTIONS overrides the options file path.
--pictures saves LEVEL-plain.png and LEVEL-final.png per level, without and with the effects, and opens no window.
--shot saves one final frame to FILE, defaulting to level 1, and opens no window.
--watch joins a lobby on a server (default MAIN) and follows it, with a stick figure per player.
--play joins a lobby as a player: A and D run, W jumps, S ducks, the mouse aims, its left button punches and its right
button blocks. A controller uses the left stick or D-pad to move, the right stick to aim, Action1 or LeftBumper to jump,
LeftTrigger to block, Action4 to throw, and RightTrigger or Action3 to punch.
--local starts a match on this computer with the server in the same process. Players join by pressing a key: the
keyboard player joins with W, A, S, D, C, V, B, F or a mouse button and uses A and D to run, W to jump, S to duck, the
mouse to aim, its left button to punch, F to throw and its right button to block. Each gamepad joins by pressing any of
its buttons. Up to four players. Without a gamepad, the arrow keys join a second keyboard player as a fallback: it moves
and jumps with the arrows, punches with Right Shift, throws with Right Control, blocks with Right Alt and aims in the
direction it runs.
--custom opens NAME from FOLDER, a directory of editor maps with one Level.bin per map folder, and draws it like a level.
--workshop opens ITEM from FOLDER, a Steam workshop content folder of app 674940, reading the first file in its folder.
--replay FILE plays a recorded .sfrp match back in the client window.
--silent plays no music.";

fn render(painter: &mut Painter, target: &wgpu::Texture, with_effects: bool) -> Result<Vec<u8>, Box<dyn Error>> {
    painter.with_effects = with_effects;
    painter.paint(&view_of(target), PICTURE_SIZE, &[], Loose::default());
    sf_client::picture::pixels(&painter.gpu, target)
}

fn pictures(mut art: Art, folder: &Path, levels: &[u32]) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(folder)?;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let (gpu, _) = Gpu::open(&instance, None)?;
    let mut painter = Painter::new(gpu, PICTURE_FORMAT, &art.dither_images()?, Some(1234));
    let target = painter.gpu.target(PICTURE_SIZE, PICTURE_FORMAT);
    for level in levels {
        let scene = art.scene(*level)?;
        painter.show(&art, &scene, art.gravity()?);
        painter.step(SECONDS_BEFORE_A_PICTURE);
        for (name, with_effects) in [("plain", false), ("final", true)] {
            let pixels = render(&mut painter, &target, with_effects)?;
            sf_client::picture::save(&folder.join(format!("{level}-{name}.png")), PICTURE_SIZE, &pixels)?;
        }
    }
    Ok(())
}

fn shot(mut art: Art, path: &Path, level: u32) -> Result<(), Box<dyn Error>> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let (gpu, _) = Gpu::open(&instance, None)?;
    let mut painter = Painter::new(gpu, PICTURE_FORMAT, &art.dither_images()?, Some(1234));
    let target = painter.gpu.target(PICTURE_SIZE, PICTURE_FORMAT);
    let scene = art.scene(level)?;
    painter.show(&art, &scene, art.gravity()?);
    painter.step(SECONDS_BEFORE_A_PICTURE);
    let pixels = render(&mut painter, &target, true)?;
    sf_client::picture::save(path, PICTURE_SIZE, &pixels)
}

fn speaker(data: &str, silent: bool) -> Option<Speaker> {
    if silent {
        return None;
    }
    Speaker::new(PathBuf::from(data)).inspect_err(|error| eprintln!("no sound: {error}")).ok()
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let silent = arguments.iter().any(|word| word == "--silent");
    let words: Vec<&str> = arguments.iter().map(String::as_str).filter(|word| *word != "--silent").collect();
    let open = |data: &str| Art::open(Path::new(data));
    match words[..] {
        [data, how @ ("--watch" | "--play"), server, ref lobby @ ..] if lobby.len() < 2 => {
            let no_steam_account = u64::from(fastrand::u32(1..));
            let lobby = (server.parse()?, *lobby.first().unwrap_or(&"MAIN"));
            let role = if how == "--play" { Role::Plays } else { Role::OnlyWatches };
            window::go_online(Path::new(data), lobby, no_steam_account, role, speaker(data, silent))
        }
        [data, "--local"] => window::go_local(Path::new(data), speaker(data, silent)),
        [data, "--custom", folder, name] => {
            let path = Path::new(folder).join(name).join("Level.bin");
            let level = sf_maps::editor::read_custom_level(&std::fs::read(path)?)?;
            window::run_custom(open(data)?, name, level, speaker(data, silent))
        }
        [data, "--workshop", folder, item] => {
            let item_number = item.parse()?;
            let level = sf_maps::editor::read_workshop_level(Path::new(folder), item_number)?;
            window::run_custom(open(data)?, item, level, speaker(data, silent))
        }
        [data, "--replay", file] => window::go_replay(Path::new(data), Path::new(file), speaker(data, silent)),
        [data, "--shot", file, ref level @ ..] if level.len() <= 1 => {
            let level = if let Some(level) = level.first() { level.parse()? } else { 1 };
            shot(open(data)?, Path::new(file), level)
        }
        [data, "--pictures", folder, ref levels @ ..] if !levels.is_empty() => {
            let levels = levels.iter().map(|level| level.parse()).collect::<Result<Vec<u32>, _>>()?;
            pictures(open(data)?, Path::new(folder), &levels)
        }
        [data] if !data.starts_with("--") => window::run(open(data)?, 1, speaker(data, silent)),
        [data, level] => window::run(open(data)?, level.parse()?, speaker(data, silent)),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}
