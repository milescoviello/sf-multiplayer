use std::error::Error;
use std::path::{Path, PathBuf};

use sf_client::bots::{Bots, Guest};
use sf_client::level_editor::visit;
use sf_client::link::{Role, user_with_account};
use sf_client::pictures;
use sf_client::speaker::Speaker;
use sf_client::window::{self, Album};
use sf_game::{Script, WorkshopMapsLoader};
use sf_maps::draw::Art;

const USAGE: &str = "\
usage: sf-client GAME_DATA [--silent]
       sf-client GAME_DATA LEVEL [--silent]
       sf-client GAME_DATA --pictures FOLDER LEVEL...
       sf-client GAME_DATA --visit VISIT.play FOLDER
       sf-client GAME_DATA --watch HOST:PORT [LOBBY] [--silent]
       sf-client GAME_DATA --play HOST:PORT [LOBBY] [--silent]
       sf-client GAME_DATA --custom FOLDER NAME [--silent]
       sf-client GAME_DATA --workshop FOLDER ITEM [--silent]
       sf-client GAME_DATA --replay FILE [--silent]
       sf-client GAME_DATA --match PLAY FOLDER FRAME...
       sf-client GAME_DATA --speed PLAY
       sf-client GAME_DATA --bot-joins HOST:PORT LOBBY FOLDER
       sf-client GAME_DATA --bots FOLDER [plain | think | sparring | me | me-think | OTHER.bot]

GAME_DATA is the StickFight_Data folder of the installed game. Alone it starts the game: everyone who presses a key or a
button joins, up to four players, and the match starts when one is left. The keyboard player joins with W, A, S, D, C, V,
B or any key bound in the menu and uses, unless others are bound there, A and D or the arrow keys to run, W to jump, S to
duck, the mouse to aim, its left button to punch, F to throw and its right button to block. Each gamepad joins by
pressing any of its buttons. Right Shift lets a second player join on the same keyboard, who takes the arrow keys from the
first: it moves and jumps with them, punches with Right Shift, throws with Right Control, blocks with Right Alt and aims
in the direction it runs.
Escape opens and closes the menu, Alt and Enter toggle fullscreen.
LEVEL opens one level to look at: arrow keys change the level, drag and scroll to look around, R resets the view and E
switches the effects.
SF_CLIENT_OPTIONS overrides the options file path.
--pictures saves LEVEL-plain.png without effects and LEVEL-screen.png as on the screen per level, and shows each one in a
window. LEVEL is a number or the folder of a map from the level editor.
--visit goes through the level editor by the lines of VISIT.play, frame by frame like the recording VISIT.steps, and
saves FRAME.png in FOLDER for each picture that it asks for.
--watch joins a lobby on a server (default MAIN) and follows it.
--play joins a lobby as a player: A and D run, W jumps, S ducks, the mouse aims, its left button punches and its right
button blocks. A controller uses the left stick or D-pad to move, the right stick to aim, Action1 or LeftBumper to jump,
LeftTrigger to block, Action4 to throw, and RightTrigger or Action3 to punch.
--custom opens NAME from FOLDER, a directory of editor maps with one Level.bin per map folder, and draws it like a level.
--workshop opens ITEM from FOLDER, a Steam workshop content folder of app 674940, reading the first file in its folder.
--replay FILE plays a recorded .sfrp match back in the client window.
--match plays a match by the lines of PLAY.play, frame by frame like the recording PLAY.steps, and saves FRAME.png in
FOLDER for each FRAME.
--speed plays the same match without a limit and prints the pictures a second and the slowest picture of each map.
--bots shows the newest bot of a training in FOLDER fighting itself, the fixed opponent or another bot. Against
itself both play every choice on for a moment before they decide; with think only one does, with plain neither. With
me it fights whoever sits at the keyboard, with me-think it thinks ahead as well. After each
round it takes the bot saved last. Whoever joins fights along.
--bot-joins lets the newest bot of a training in FOLDER play in a lobby as one of its players. It says in the
chat that it is a bot.
--silent plays no music.";

fn speaker(data: &str, silent: bool) -> Option<Speaker> {
    if silent {
        return None;
    }
    Speaker::new(PathBuf::from(data)).inspect_err(|error| eprintln!("no sound: {error}")).ok()
}

fn recorded(play: &Path) -> Result<(Script, WorkshopMapsLoader), Box<dyn Error>> {
    let [lines, steps] = ["play", "steps"].map(|kind| std::fs::read_to_string(play.with_extension(kind)));
    let levels = WorkshopMapsLoader::of_the_levels_in(play.with_extension("levels"))?;
    Ok((Script::read(&lines?)?.with_the_frames_of(&steps?)?, levels))
}

fn done_in_the_menu(play: &str) -> Result<Vec<(usize, String)>, Box<dyn Error>> {
    let mut done = Vec::new();
    for line in play.lines() {
        if let ["menu", frame, ref action @ ..] = line.split_whitespace().collect::<Vec<_>>()[..] {
            done.push((frame.parse()?, action.join(" ")));
        }
    }
    Ok(done)
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let silent = arguments.iter().any(|word| word == "--silent");
    let words: Vec<&str> = arguments.iter().map(String::as_str).filter(|word| *word != "--silent").collect();
    match words[..] {
        [data, how @ ("--watch" | "--play"), server, ref lobby @ ..] if lobby.len() < 2 => {
            let no_steam_account = user_with_account(fastrand::u32(1..));
            let lobby = (server.parse()?, *lobby.first().unwrap_or(&"MAIN"));
            let role = if how == "--play" { Role::Plays } else { Role::OnlyWatches };
            window::go_online(Path::new(data), lobby, no_steam_account, (role, None), speaker(data, silent))
        }
        [data, "--bot-joins", server, lobby, folder] => {
            let no_steam_account = user_with_account(fastrand::u32(1..));
            let role = (Role::Plays, Some(Guest::newest(Path::new(folder))?));
            window::go_online(Path::new(data), (server.parse()?, lobby), no_steam_account, role, speaker(data, silent))
        }
        [data, "--custom", folder, name] => {
            let path = Path::new(folder).join(name).join("Level.bin");
            let level = sf_maps::editor::read_custom_level(&std::fs::read(path)?)?;
            window::run_custom(Path::new(data), name, level, speaker(data, silent))
        }
        [data, "--workshop", folder, item] => {
            let item_number = item.parse()?;
            let level = sf_maps::editor::read_workshop_level(Path::new(folder), item_number)?;
            window::run_custom(Path::new(data), item, level, speaker(data, silent))
        }
        [data, "--replay", file] => window::go_replay(Path::new(data), Path::new(file), speaker(data, silent)),
        [data, "--pictures", folder, ref levels @ ..] if !levels.is_empty() => {
            let levels = levels.iter().map(|level| (*level).to_owned()).collect();
            pictures::save(Art::open(Path::new(data))?, folder.into(), levels)
        }
        [data, "--visit", play, folder] => visit::replay(Path::new(data), Path::new(play), folder.into()),
        [data, "--speed", play] => window::race_through_a_match(Path::new(data), recorded(Path::new(play))?),
        [data, "--match", play, folder, ref frames @ ..] if !frames.is_empty() => {
            let script = recorded(Path::new(play))?;
            let frames = frames.iter().map(|frame| frame.parse()).collect::<Result<_, _>>()?;
            std::fs::create_dir_all(folder)?;
            let text = std::fs::read_to_string(play)?;
            let shows_particles = text.lines().any(|line| line == "particles");
            let album = Album {
                recording: play.into(),
                folder: folder.into(),
                frames,
                shows_particles,
                menu: done_in_the_menu(&text)?,
            };
            window::go_through_a_match(Path::new(data), script, album)
        }
        [data, "--bots", folder, ref other @ ..] if other.len() < 2 => {
            let bots = Bots::open(Path::new(folder), other.first().copied())?;
            window::go_local(Path::new(data), speaker(data, silent), Some(bots))
        }
        [data] if !data.starts_with("--") => window::go_local(Path::new(data), speaker(data, silent), None),
        [data, level] => window::run(Path::new(data), level.parse()?, speaker(data, silent)),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::done_in_the_menu;

    #[test]
    fn a_play_says_what_is_done_in_the_menu() {
        let done = done_in_the_menu("match\nmenu 40 Escape\nat 50 0 press jump\nmenu 140 PointAt Woods2\n")
            .expect("two lines");
        assert_eq!(done, [(40, "Escape".to_owned()), (140, "PointAt Woods2".to_owned())]);
        assert!(done_in_the_menu("menu soon Escape").is_err());
    }
}
