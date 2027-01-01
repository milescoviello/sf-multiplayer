use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use sf_characters::{Input, KILLING_BLOW};
use sf_game::chat_manager::Chatting;
use sf_game::{Game, Happening};
use sf_trainer::bot::{About, Bot};
use sf_trainer::diary::{Diary, Fight};
use sf_trainer::foresight::Foresight;
use sf_trainer::head::Fighter;
use sf_trainer::outcome::seat_of;
use sf_trainer::pilots::Pilots;
use sf_trainer::thinker::Punctuality;

const NEWEST: &str = "newest.bot";
const FIGHTS: &str = "fights";
const SPARRING: &str = "sparring";
const THINKING: &str = "think";
const PLAIN: &str = "plain";
const ME: &str = "me";
const ME_AND_ONE_THAT_THINKS: &str = "me-think";

enum Other {
    Itself { thinks: bool },
    WithoutForesight,
    Me { thinks: bool },
    Is(Fighter, String),
}

pub struct Bots {
    folder: PathBuf,
    other: Other,
    pilots: Pilots,
    about: About,
    saved: Option<SystemTime>,
    seconds_in_the_room: f32,
    seconds_unhurt: f32,
    health: f32,
    rounds: usize,
    are_sides_swapped: bool,
    scene: Option<u32>,
}

fn load(path: &Path) -> Result<Arc<Bot>, String> {
    Bot::load(path).map(Arc::new)
}

fn when_saved(folder: &Path) -> Option<SystemTime> {
    std::fs::metadata(folder.join(NEWEST)).and_then(|file| file.modified()).ok()
}

fn thinking(bot: Arc<Bot>) -> Fighter {
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    Fighter::ThinkingAside(bot, Foresight { threads, ..Foresight::default() })
}

fn short_generation(about: &About) -> String {
    format!("GEN {}", about.round)
}

pub struct Guest {
    pilots: Pilots,
    greeting: Option<String>,
}

impl Guest {
    pub fn newest(folder: &Path) -> Result<Self, String> {
        let bot = load(&folder.join(NEWEST))?;
        let greeting = Some(format!("I AM A BOT, GENERATION {}", bot.about.round));
        Ok(Self { pilots: Pilots::new(&[thinking(bot)], fastrand::u64(..)), greeting })
    }

    pub fn input(&mut self, game: &mut Game, seconds: f32) -> Input {
        let own = usize::from(game.multiplayer_manager.local_player_index);
        let players = &game.controller_handler.players;
        let Some(seat) = players.iter().position(|player| player.player_id == own) else { return Input::default() };
        let fighter = players[seat].fighter;
        if players.len() > 1
            && let Some(greeting) = self.greeting.take()
        {
            game.on_talked(fighter, &greeting);
        }
        self.pilots.input_in(seat, game, seconds)
    }
}

impl Bots {
    pub fn open(folder: &Path, other: Option<&str>) -> Result<Self, String> {
        let other = match other {
            Some(SPARRING) => Other::Is(Fighter::Sparring, "BY HAND".into()),
            Some(THINKING) => Other::WithoutForesight,
            Some(PLAIN) => Other::Itself { thinks: false },
            Some(ME) => Other::Me { thinks: false },
            Some(ME_AND_ONE_THAT_THINKS) => Other::Me { thinks: true },
            Some(file) => {
                let bot = load(Path::new(file))?;
                let name = short_generation(&bot.about);
                Other::Is(Fighter::Bot(bot), name)
            }
            None => Other::Itself { thinks: true },
        };
        let (pilots, about) = Self::newest(folder, &other)?;
        let saved = when_saved(folder);
        Ok(Self {
            folder: folder.into(),
            other,
            pilots,
            about,
            saved,
            seconds_in_the_room: 0.0,
            seconds_unhurt: 0.0,
            health: 0.0,
            rounds: 0,
            are_sides_swapped: false,
            scene: None,
        })
    }

    fn newest(folder: &Path, other: &Other) -> Result<(Pilots, About), String> {
        let newest = load(&folder.join(NEWEST))?;
        let about = newest.about;
        let plain = Fighter::Bot(Arc::clone(&newest));
        let fighters = match other {
            Other::Itself { thinks: true } => vec![thinking(Arc::clone(&newest)), thinking(newest)],
            Other::Itself { thinks: false } => vec![plain.clone(), plain],
            Other::WithoutForesight => vec![thinking(newest), plain],
            Other::Me { thinks: true } => vec![thinking(newest)],
            Other::Me { thinks: false } => vec![plain],
            Other::Is(other, _) => vec![plain, other.clone()],
        };
        let mut pilots = Pilots::new(&fighters, fastrand::u64(..));
        pilots.diary = Some(Diary::of(fighters.len()));
        Ok((pilots, about))
    }

    pub fn count(&self) -> usize {
        if self.is_against_me() { 1 } else { 2 }
    }

    pub fn is_against_me(&self) -> bool {
        matches!(self.other, Other::Me { .. })
    }

    pub fn names(&self) -> [String; 2] {
        let own = short_generation(&self.about);
        match &self.other {
            Other::Itself { .. } => [own.clone(), own],
            Other::WithoutForesight => ["THINKER".into(), own],
            Other::Me { thinks: true } => ["THINKER".into(), "YOU".into()],
            Other::Me { thinks: false } => [own, "YOU".into()],
            Other::Is(_, name) => [own, name.clone()],
        }
    }

    fn thinks(&self) -> bool {
        matches!(self.other, Other::Itself { thinks: true } | Other::Me { thinks: true })
    }

    pub fn punctuality(&self) -> Punctuality {
        self.pilots.punctuality()
    }

    pub fn caption(&self) -> String {
        let how = if self.thinks() { ", thinking ahead" } else { "" };
        format!("GENERATION {}, {:.0} million decisions{how}", self.about.round, self.about.decisions as f64 / 1e6)
    }

    pub fn inputs(&mut self, game: &mut Game, seconds: f32) -> Vec<Input> {
        self.leave_the_room(game, seconds);
        self.end_a_standoff(game, seconds);
        self.pilots.inputs(game, seconds)
    }

    pub fn hear(&mut self, game: &mut Game, happened: &[Happening]) {
        for happening in happened {
            match happening {
                Happening::Won { winner, .. } => {
                    self.write_down_the_fight(game, *winner);
                    self.take_the_newest();
                    self.rounds += 1;
                    self.swap_the_sides(game, self.rounds % 2 == 1);
                }
                Happening::MapIsThere { scene } => self.scene = Some(*scene),
                Happening::MapComes => self.swap_the_sides(game, false),
                _ => {}
            }
        }
    }

    fn write_down_the_fight(&mut self, game: &Game, winner: Option<usize>) {
        let (frames_a_second, thinks, bots) = (self.pilots.frames_a_second(), self.thinks(), self.count());
        let Some(diary) = &mut self.pilots.diary else { return };
        let seat = winner.and_then(|winner| seat_of(game, winner));
        let fight = Fight {
            generation: self.about.round,
            thinks,
            has_the_bot_won: seat.map(|seat| seat < bots),
            scene: self.scene,
            frames_a_second,
        };
        let folder = self.folder.join(FIGHTS);
        let when = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis();
        let written = std::fs::create_dir_all(&folder).map_err(|error| error.to_string());
        if let Err(problem) = written.and_then(|()| diary.save(&folder.join(format!("{when}.fight")), fight)) {
            eprintln!("this fight is not written down: {problem}");
        }
    }

    // The game sends the first player to the first place of a map every time. For the way there the players change places.
    fn swap_the_sides(&mut self, game: &mut Game, swapped: bool) {
        if self.are_sides_swapped != swapped {
            game.controller_handler.players.reverse();
            self.are_sides_swapped = swapped;
        }
    }

    fn take_the_newest(&mut self) {
        let saved = when_saved(&self.folder);
        if saved == self.saved {
            return;
        }
        match Self::newest(&self.folder, &self.other) {
            Ok((pilots, about)) => (self.pilots, self.about, self.saved) = (pilots, about, saved),
            Err(problem) => eprintln!("the bot before goes on: {problem}"),
        }
    }

    fn end_a_standoff(&mut self, game: &mut Game, seconds: f32) {
        const LONGEST_SECONDS_UNHURT: f32 = 30.0;
        let fighters = || game.controller_handler.players.iter().map(|player| player.fighter);
        let health = fighters().map(|fighter| game.brawl.fighters[fighter].health_handler.health).sum::<f32>();
        let goes_on = game.manager.in_fight && !game.manager.still_in_menu && !self.is_against_me();
        let is_quiet = goes_on && health.to_bits() == self.health.to_bits();
        self.seconds_unhurt = if is_quiet { self.seconds_unhurt + seconds } else { 0.0 };
        self.health = health;
        if self.seconds_unhurt > LONGEST_SECONDS_UNHURT {
            for fighter in fighters().collect::<Vec<_>>() {
                game.hurt(fighter, KILLING_BLOW, None);
            }
        }
    }

    fn leave_the_room(&mut self, game: &mut Game, seconds: f32) {
        const LONGEST_SECONDS_IN_THE_ROOM: f32 = 6.0;
        if !game.manager.still_in_menu || self.is_against_me() {
            return;
        }
        self.seconds_in_the_room += seconds;
        if self.seconds_in_the_room > LONGEST_SECONDS_IN_THE_ROOM && game.controller_handler.players.len() >= 2 {
            let last = game.controller_handler.players[1].fighter;
            game.hurt(last, KILLING_BLOW, None);
            self.seconds_in_the_room = 0.0;
        }
    }
}
