use std::error::Error;
use std::io;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use glam::Vec2;
use sf_characters::Input;
use sf_game::network_player::sending::on_talked;
use sf_game::{Controls, Device, Game, Happening, matchmaking_handler};
use sf_maps::draw::Art;
use sf_physics::math::vec3;
use sf_protocol::SteamId;
use sf_stage::Frame;
use sf_world::GameFiles;
use winit::keyboard::KeyCode;

use crate::fight::Fight;
use crate::hands::{Hands, HandsSettings};
use crate::keys::Key;
use crate::link::{Link, Refusal, Role};
use crate::match_view::{MapTurn, MatchView};
use crate::noises::Noise;
use crate::replay::Replay;
use crate::show::Props;
use crate::talk::{Talk, Typing};

pub struct Online {
    link: Link,
    hands: Hands,
    pub game: Game,
    pub view: MatchView,
}

impl Online {
    pub fn open(
        art: &mut Art,
        game_data: &Path,
        (server, lobby): (SocketAddr, &str),
        own: SteamId,
        role: Role,
    ) -> Result<Self, Box<dyn Error>> {
        let files = Arc::new(GameFiles::read(game_data)?);
        Self::new(Link::open(server, lobby, own, role)?, files, Props::of(art)?)
    }

    pub fn of_a_replay(art: &mut Art, game_data: &Path, replay: &Replay) -> Result<Self, Box<dyn Error>> {
        let files = Arc::new(GameFiles::read(game_data)?);
        Self::new(Link::to_a_recording(&replay.roster, replay.options), files, Props::of(art)?)
    }

    pub fn new(mut link: Link, files: Arc<GameFiles>, props: Props) -> Result<Self, Box<dyn Error>> {
        let mut game = Game::new(files, fastrand::i32(..))?;
        link.join(&mut game)?;
        Ok(Self { view: MatchView::new(props, &game), game, link, hands: Hands::new(HandsSettings::default()) })
    }

    pub fn plays(&self) -> bool {
        self.link.plays()
    }

    pub fn has_a_seat(&self) -> bool {
        self.link.has_a_seat()
    }

    pub fn change_key(&mut self, key: Key, is_down: bool) {
        if !is_down || !self.is_typing() {
            self.hands.keys.change(key, is_down);
        }
    }

    pub fn let_go_of_all_keys(&mut self) {
        self.hands.let_go();
    }

    pub fn look_at(&mut self, place: Vec2) {
        self.hands.point_at(place);
    }

    pub fn note_where_the_mouse_is(&mut self, is_over_the_window: bool) {
        self.game.mouse_is_over_the_window = is_over_the_window;
    }

    pub fn move_the_mouse(&mut self, pixels: Vec2) {
        self.hands.move_the_mouse(pixels);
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

    pub fn step(&mut self, seconds: f32) -> Result<Option<MapTurn>, Box<dyn Error>> {
        self.view.show.end_of_frame();
        self.receive()?;
        self.game.brawl.is_typing = self.is_typing();
        let input = if self.plays() { self.hands.act() } else { Input::default() };
        self.link.send_the_input(self.game.multiplayer_manager.local_player_index, input)?;
        self.game.frame(seconds, &Controls { pressed: vec![], inputs: vec![(Device::Keyboard, input)] });
        self.link.tell(&mut self.game)?;
        for thrown in &self.game.thrown {
            eprintln!("a message made the game throw {thrown:?}");
        }
        let passed = self.game.passed_in(seconds);
        self.announce(seconds, passed.seconds);
        Ok(self.view.show_the_frame(&mut self.game, &passed))
    }

    pub fn press(&mut self, key: KeyCode, letters: Option<&str>) -> io::Result<bool> {
        let Some(player) = self.game.multiplayer_manager.local_chat_manager else { return Ok(false) };
        let Some(typing) = self.view.show.props.talk.as_mut().and_then(|talk| talk.press(key, letters)) else {
            return Ok(false);
        };
        let slot = Fight::of(&self.game).slot_of(player).unwrap_or_default();
        match typing {
            Typing::Began => {
                self.let_go_of_all_keys();
                self.view.show.sound(slot, Noise::StartsTyping);
            }
            Typing::Changed => self.shake_a_little(),
            Typing::GaveUp => self.view.show.sound(slot, Noise::StopsTyping),
            Typing::Said(text) => {
                on_talked(&mut self.game, player, &text);
                self.link.tell(&mut self.game)?;
            }
        }
        Ok(true)
    }

    fn shake_a_little(&mut self) {
        const STRENGTH: f32 = 0.01;
        let toward = Vec2::from_angle(fastrand::f32() * std::f32::consts::TAU) * fastrand::f32().sqrt() * STRENGTH;
        self.game.brawl.shakes.push(vec3(0.0, toward.x, toward.y));
    }

    pub fn is_typing(&self) -> bool {
        self.view.show.props.talk.as_ref().is_some_and(|talk| talk.typed().is_some())
    }

    fn announce(&mut self, unscaled_seconds: f32, seconds: f32) {
        let fight = Fight::of(&self.game);
        let Props { announcer, talk, .. } = &mut self.view.show.props;
        if let Some(announcer) = announcer {
            if self.game.happened.contains(&Happening::MapLoads) {
                announcer.show_the_names();
            }
            announcer.tell_someone_loads(self.game.manager.is_wait_text_shown);
            announcer.follow_the_names(unscaled_seconds, |slot| fight.torso(slot));
            announcer.show_what_is_typed(talk.as_ref().and_then(Talk::typed), unscaled_seconds);
        }
        if let Some(talk) = talk {
            talk.step(Frame { seconds, unscaled_seconds, pause_time: 1.0 }, |slot| fight.head(slot));
        }
    }

    pub fn is_fight_on(&self) -> bool {
        self.game.manager.in_fight
    }

    pub fn pace(&self) -> f32 {
        self.game.time.time_scale
    }
}
