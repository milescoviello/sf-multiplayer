use std::error::Error;
use std::io;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use sf_characters::Input;
use sf_game::chat_manager::KeysDown;
use sf_game::tmp_input_field::KeyEvent;
use sf_game::{Controls, Device, Game, Happening, Preferences, matchmaking_handler};
use sf_incontrol::CharacterActions;
use sf_level_editor::own_levels::OwnLevels;
use sf_maps::draw::Art;
use sf_protocol::SteamId;
use sf_stage::Frame;
use sf_world::GameFiles;

use crate::bots::Guest;
use crate::fight::Fight;
use crate::hands::Hands;
use crate::inputs::Inputs;
use crate::link::{Link, Refusal, Role};
use crate::match_view::{MapTurn, MatchView};
use crate::replay::Replay;
use crate::show::Props;

pub struct Online {
    link: Link,
    pub hands: Option<Hands>,
    pub game: Game,
    pub view: MatchView,
    pub own_levels: Option<OwnLevels>,
    bot: Option<Guest>,
}

impl Online {
    pub fn open(
        art: &mut Art,
        game_data: &Path,
        (server, lobby): (SocketAddr, &str),
        own: SteamId,
        role: Role,
    ) -> Result<Self, Box<dyn Error>> {
        const WORKSHOP: &str = "../../../workshop/content/674940";
        let mut files = GameFiles::read(game_data)?;
        let GameFiles { pack, effect_numbers, .. } = &mut files;
        let workshop = Some(game_data.join(WORKSHOP)).filter(|folder| folder.is_dir());
        let own_levels =
            workshop.map(|folder| OwnLevels::add_workshop_items_to(pack, &folder, effect_numbers, art)).transpose()?;
        let mut online = Self::new(Link::open(server, lobby, own, role)?, Arc::new(files), Props::of(art)?)?;
        for left_out in own_levels.iter().flat_map(|own| &own.left_out) {
            eprintln!("{left_out}, so it can't be played");
        }
        online.own_levels = own_levels;
        online.game.chat.text_filter = art.dont_be_rude()?;
        Ok(online)
    }

    pub fn of_a_replay(art: &mut Art, game_data: &Path, replay: &Replay) -> Result<Self, Box<dyn Error>> {
        let files = Arc::new(GameFiles::read(game_data)?);
        Self::new(Link::to_a_recording(&replay.roster, replay.options), files, Props::of(art)?)
    }

    pub fn new(mut link: Link, files: Arc<GameFiles>, props: Props) -> Result<Self, Box<dyn Error>> {
        let mut game = Game::new(files, fastrand::i32(..))?;
        link.join(&mut game)?;
        if let Some(announcer) = &props.announcer {
            game.chat.field.letters_of_the_font = announcer.letters_to_type_with();
        }
        Ok(Self { view: MatchView::new(props, &game), game, link, hands: None, bot: None, own_levels: None })
    }

    pub fn plays(&self) -> bool {
        self.link.plays()
    }

    pub fn has_a_seat(&self) -> bool {
        self.link.has_a_seat()
    }

    pub fn note_where_the_mouse_is(&mut self, is_over_the_window: bool) {
        self.game.mouse_is_over_the_window = is_over_the_window;
    }

    pub fn hear(&mut self, datagram: &[u8]) {
        self.link.hear(datagram, &mut self.game);
    }

    fn receive(&mut self) -> Result<(), Box<dyn Error>> {
        self.link.receive(&mut self.game)?;
        match self.link.refusal {
            Some(Refusal::NoSuchLobby) => Err("the server has no such lobby".into()),
            Some(Refusal::NoSeat) => Err("the lobby has no free seat".into()),
            None => Ok(()),
        }
    }

    pub fn leave(&mut self) -> io::Result<()> {
        matchmaking_handler::disconnect(&mut self.game, false);
        self.link.tell(&mut self.game)
    }

    pub fn restart(&mut self) -> io::Result<()> {
        self.game.restart_game();
        self.link.tell(&mut self.game)
    }

    pub fn let_a_bot_play(&mut self, bot: Guest) {
        self.bot = Some(bot);
    }

    fn input(&mut self, seconds: f32, inputs: &mut Inputs, preferences: &Preferences) -> Input {
        match &mut self.bot {
            _ if !self.link.plays() => Input::default(),
            Some(bot) => bot.input(&mut self.game, seconds),
            None => {
                let hands = self.hands.get_or_insert_with(|| {
                    Hands::new(CharacterActions::create_with_any_bindings(preferences, &mut inputs.manager))
                });
                hands.act(inputs)
            }
        }
    }

    pub fn step(
        &mut self,
        seconds: f32,
        inputs: &mut Inputs,
        preferences: &Preferences,
    ) -> Result<Option<MapTurn>, Box<dyn Error>> {
        self.view.show.end_of_frame();
        self.receive()?;
        let input = self.input(seconds, inputs, preferences);
        let sent = if self.is_typing() { Input::default() } else { input };
        self.link.send_the_input(self.game.multiplayer_manager.local_player_index, sent)?;
        self.game.frame(seconds, &Controls { pressed: vec![], inputs: vec![(Device::Keyboard, input)] });
        self.link.tell(&mut self.game)?;
        for thrown in &self.game.thrown {
            eprintln!("a message made the game throw {thrown:?}");
        }
        let passed = self.game.passed_in(seconds);
        self.announce(seconds, passed.seconds);
        Ok(self.view.show_the_frame(&mut self.game, &passed))
    }

    pub fn note_the_keys(&mut self, keys_down: KeysDown) {
        self.game.chat.keys_down = keys_down;
    }

    pub fn type_a_key(&mut self, event: KeyEvent) {
        self.game.chat.field.events.push(event);
    }

    pub fn is_typing(&self) -> bool {
        self.game.brawl.is_typing
    }

    fn announce(&mut self, unscaled_seconds: f32, seconds: f32) {
        let Props { announcer, talk, .. } = &mut self.view.show.props;
        if let Some(announcer) = announcer {
            announcer.show_the_chat_field(&mut self.game.chat);
        }
        let fight = Fight::of(&self.game);
        if let Some(announcer) = announcer {
            if self.game.happened.iter().any(|own| matches!(own, Happening::MapSizeChanges { .. })) {
                announcer.show_the_names();
            }
            announcer.tell_someone_loads(self.game.manager.is_wait_text_shown);
            announcer.follow_the_names(unscaled_seconds, |slot| fight.torso(slot));
        }
        if let Some(talk) = talk {
            let talkers = self.game.chat.managers.iter().filter_map(|(player, manager)| {
                let slot = fight.slot_of(*player)?;
                Some((slot, manager, fight.head(slot)?))
            });
            talk.step(Frame { seconds, unscaled_seconds, pause_time: 1.0 }, talkers);
        }
    }

    pub fn is_fight_on(&self) -> bool {
        self.game.manager.in_fight
    }

    pub fn pace(&self) -> f32 {
        self.game.time.time_scale
    }
}
