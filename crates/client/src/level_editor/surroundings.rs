use std::io;
use std::path::PathBuf;

use sf_game::ticks_of_the_clock;
use sf_level_editor::editor_system_ui::BackToTheGame;
use sf_level_editor::scene::{Level, Picture, Thing};
use sf_level_editor::world::{Outside, Photograph};

#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Sound(Option<String>),
    PausesTheSounds(bool),
    Preference(String, i32),
    TimeScale(f32),
    GoesBack(BackToTheGame),
}

#[derive(Default)]
pub struct Surroundings {
    pub unscaled_time: f32,
    pub ticks: Option<i64>,
    pub heard: Vec<Heard>,
    pub photographs: Vec<Undeveloped>,
    pub takes_control: Option<Thing>,
}

/// The drawing needs the graphics card, which the editor's own functions do not know, so it follows in the same frame.
pub struct Undeveloped {
    pub photograph: Photograph,
    pub prints: Vec<(PathBuf, [i32; 2])>,
}

impl Outside for Surroundings {
    fn take_local_control(&mut self, character: Thing) {
        self.takes_control = Some(character);
    }

    fn init_ground_weapon_that_stays(&mut self, _: Thing) {
        unreachable!("only a match over the network lays weapons down");
    }

    fn init_network_index(&mut self, _: Thing, _: u16) {
        unreachable!("only a match over the network numbers things");
    }

    fn photograph(&mut self, photograph: Photograph) -> Picture {
        let picture = Picture { id: self.photographs.len() as u32, size: photograph.size };
        self.photographs.push(Undeveloped { photograph, prints: vec![] });
        picture
    }

    fn write_scaled(&mut self, path: &str, picture: Picture, size: [i32; 2]) -> io::Result<()> {
        self.photographs[picture.id as usize].prints.push((path.into(), size));
        Ok(())
    }

    fn play_one_shot(&mut self, clip: Option<&str>) {
        self.heard.push(Heard::Sound(clip.map(str::to_owned)));
    }

    fn set_preference(&mut self, key: &str, value: i32) {
        self.heard.push(Heard::Preference(key.to_owned(), value));
    }

    fn unscaled_time(&self) -> f32 {
        self.unscaled_time
    }

    fn pause_sounds(&mut self, paused: bool) {
        self.heard.push(Heard::PausesTheSounds(paused));
    }

    fn go_back_to_the_game(&mut self, state: BackToTheGame) {
        self.heard.push(Heard::GoesBack(state));
    }

    fn set_time_scale(&mut self, scale: f32) {
        self.heard.push(Heard::TimeScale(scale));
    }

    fn ticks_now(&self) -> i64 {
        self.ticks.unwrap_or_else(ticks_of_the_clock)
    }

    fn log(&mut self, level: Level, text: String) {
        if level != Level::Info {
            eprintln!("{text}");
        }
    }
}
