use glam::Vec3;
use sf_stage::{Coroutines, Yield};

use crate::board::Board;
use crate::real_time::RealTime;

const ABOVE_THE_TORSO: Vec3 = Vec3::new(0.0, 1.5, 0.0);
const SECONDS_UNTIL_IT_SHOWS: f32 = 0.5;
const SHOWS_FOR_SECONDS: f32 = 2.5;
const FOLLOWS_FOR_SECONDS: f32 = 0.5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientOnScreen {
    pub player_name: String,
    pub ping: String,
    pub player: usize,
}

#[derive(Clone, Copy, Debug)]
enum Stage {
    Waits { until: f32 },
    Shows { seconds: f32 },
    Leaves { seconds: f32 },
}

#[derive(Clone, Copy, Debug)]
struct ShowText {
    text: usize,
    player: usize,
    stage: Stage,
}

#[derive(Clone, Debug, Default)]
pub struct OnlinePlayerUI {
    player_texts: Vec<usize>,
    has_clients: bool,
    is_staying: bool,
    coroutines: Coroutines<ShowText>,
    realtime: RealTime,
}

impl OnlinePlayerUI {
    pub fn awake(board: &mut Board, player_texts: Vec<usize>, player_colors: &[[f32; 4]]) -> Self {
        for (text, color) in player_texts.iter().zip(player_colors) {
            board.color_text(*text, *color);
        }
        Self { player_texts, ..Self::default() }
    }

    pub fn begin_a_frame(&mut self, seconds: f32, realtime_seconds: f32) {
        self.realtime.pass(realtime_seconds);
        self.coroutines.begin_a_frame(seconds);
    }

    pub fn init(&mut self, board: &mut Board, is_network_match: bool, clients: &[Option<ClientOnScreen>]) {
        if !is_network_match {
            self.hide(board);
        }
        self.has_clients = true;
        self.populate(board, clients);
    }

    pub fn on_updated(&mut self, board: &mut Board, clients: &[Option<ClientOnScreen>]) {
        self.populate(board, clients);
    }

    pub fn text_stay(&mut self) {
        self.is_staying |= self.has_clients;
    }

    pub fn update(
        &self,
        board: &mut Board,
        clients: &[Option<ClientOnScreen>],
        torso_of: impl Fn(usize) -> Option<Vec3>,
    ) {
        if !self.is_staying {
            return;
        }
        for (text, client) in self.player_texts.iter().zip(clients) {
            let Some(client) = client else {
                board.write_text(*text, "");
                continue;
            };
            board.write_text(*text, &client.player_name);
            board.switch(*text, true);
            if let Some(torso) = torso_of(client.player) {
                board.hold_at(*text, torso + ABOVE_THE_TORSO);
            }
        }
    }

    pub fn go_on(&mut self, board: &mut Board, unscaled_seconds: f32, torso_of: impl Fn(usize) -> Option<Vec3>) {
        for own in self.coroutines.due_after_the_updates() {
            if let Some(stage) = self.show_text(board, own, unscaled_seconds, torso_of(own.player)) {
                self.coroutines.wait(Yield::Null, ShowText { stage, ..own });
            }
        }
    }

    fn populate(&mut self, board: &mut Board, clients: &[Option<ClientOnScreen>]) {
        if !self.has_clients {
            return;
        }
        self.is_staying = false;
        for (text, client) in self.player_texts.iter().zip(clients) {
            let Some(ClientOnScreen { player_name, ping, player }) = client else {
                board.write_text(*text, "");
                continue;
            };
            board.write_text(*text, &format!("{player_name}{ping}"));
            let stage = Stage::Waits { until: self.realtime.since_startup() + SECONDS_UNTIL_IT_SHOWS };
            self.coroutines.wait(Yield::Null, ShowText { text: *text, player: *player, stage });
        }
    }

    fn show_text(
        &self,
        board: &mut Board,
        ShowText { text, mut stage, .. }: ShowText,
        unscaled_seconds: f32,
        target: Option<Vec3>,
    ) -> Option<Stage> {
        if let Stage::Waits { until } = stage {
            if self.realtime.since_startup() < until {
                return Some(stage);
            }
            board.switch(text, true);
            stage = Stage::Shows { seconds: 0.0 };
        }
        if let Stage::Shows { seconds } = stage {
            if let Some(torso) = target.filter(|_| seconds < SHOWS_FOR_SECONDS) {
                board.hold_at(text, torso + ABOVE_THE_TORSO);
                return Some(Stage::Shows { seconds: seconds + unscaled_seconds });
            }
            board.switch(text, false);
            stage = Stage::Leaves { seconds: 0.0 };
        }
        let Stage::Leaves { seconds } = stage else { return None };
        let torso = target.filter(|_| seconds < FOLLOWS_FOR_SECONDS)?;
        board.hold_at(text, torso + ABOVE_THE_TORSO);
        Some(Stage::Leaves { seconds: seconds + unscaled_seconds })
    }

    fn hide(&self, board: &mut Board) {
        for text in &self.player_texts {
            board.write_text(*text, "");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};

    use glam::Vec3;
    use sf_maps::draw::{Element, Screen};

    use super::{ClientOnScreen, OnlinePlayerUI};
    use crate::answers::{compare, yes};
    use crate::board::Board;
    use crate::dice::Dice;
    use crate::invented_screen::{element, label, state_animation};

    const ONLY_MINE_HAS_NO_PING: &str = "a";

    struct Players {
        torsos: BTreeMap<usize, Vec3>,
        made: usize,
        shows_ping: bool,
    }

    fn place(dice: &mut Dice) -> Vec3 {
        Vec3::new(0.0, dice.roll(40) as f32 / 3.0, dice.roll(40) as f32 / 7.0)
    }

    impl Players {
        fn client(&mut self, dice: &mut Dice) -> Option<ClientOnScreen> {
            if dice.one_in(4) {
                return None;
            }
            let player_name = if dice.one_in(6) { "" } else { dice.of(&["a", "b", "c"]) };
            let ping = dice.roll(300);
            if dice.one_in(4) {
                return None;
            }
            self.made += 1;
            self.torsos.insert(self.made, place(dice));
            let has_ping = self.shows_ping && player_name != ONLY_MINE_HAS_NO_PING;
            let ping = if has_ping { format!(" : {ping} ms") } else { String::new() };
            Some(ClientOnScreen { player_name: player_name.into(), ping, player: self.made })
        }
    }

    fn with_a_valid_id(clients: &[Option<ClientOnScreen>]) -> Vec<Option<ClientOnScreen>> {
        clients.iter().cloned().map(|client| client.filter(|own| !own.player_name.is_empty())).collect()
    }

    #[test]
    fn the_names_hang_over_the_players_as_in_the_game() {
        compare("OnlinePlayerUI", |dice, answers| {
            dice.roll(1_000_000);
            let is_network_match = dice.chance();
            let mut players = Players { torsos: BTreeMap::new(), made: 0, shows_ping: dice.roll(2) == 0 };
            let state_animation = Some(state_animation());
            let name = Element { label: Some(label()), state_animation, ..element(None, "name") };
            let screen = Screen { elements: vec![name; 4], ..Screen::default() };
            let mut board = Board::with(screen, &[], HashMap::new());
            let colors: Vec<[f32; 4]> = (0..4).map(|_| [0; 4].map(|_| dice.roll(5) as f32 / 4.0)).collect();
            let mut own = OnlinePlayerUI::awake(&mut board, vec![0, 1, 2, 3], &colors);
            for text in 0..4 {
                let color = board.label(text).expect("a text").color;
                answers.say(color.map(|part| format!("{:08x}", part.to_bits())).join(" "));
            }
            let mut clients: Vec<_> = (0..4).map(|_| players.client(dice)).collect();
            for _ in 0..50 {
                let unscaled_seconds = dice.of(&[2.0, 8.0, 20.0]) / 64.0;
                own.begin_a_frame(1.0 / 64.0, unscaled_seconds);
                let who = dice.roll(4) as usize;
                let is_there = clients[who].is_some();
                let mut leaves = None;
                match dice.roll(16) {
                    0 => own.init(&mut board, is_network_match, &with_a_valid_id(&clients)),
                    1 => own.on_updated(&mut board, &with_a_valid_id(&clients)),
                    2 => own.text_stay(),
                    3 => clients[who] = players.client(dice),
                    4 if is_there => leaves = Some(who),
                    5..=7 if is_there => {
                        let player = clients[who].as_ref().map_or(0, |client| client.player);
                        players.torsos.insert(player, place(dice));
                    }
                    _ => {}
                }
                let torso_of = |player: usize| players.torsos.get(&player).copied();
                own.update(&mut board, &with_a_valid_id(&clients), torso_of);
                own.go_on(&mut board, unscaled_seconds, torso_of);
                if let Some(gone) = leaves.and_then(|who| clients[who].take()) {
                    players.torsos.remove(&gone.player);
                }
                for text in 0..4 {
                    let at = board.held_at(text).unwrap_or_default();
                    let shown = &board.label(text).expect("a text").text;
                    let (y, z) = (at.y.to_bits(), at.z.to_bits());
                    answers.say(format_args!("{} {y:08x} {z:08x} '{shown}'", yes(board.state1(text))));
                }
            }
        });
    }
}
