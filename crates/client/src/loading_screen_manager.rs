use sf_game::{ConnectionErrorType, Passed};
use sf_stage::{Coroutines, Yield};

use crate::board::Board;
use crate::real_time::RealTime;

const HELP_WITH_THE_FIREWALL: &str = "https://support.steampowered.com/kb_article.php?ref=8571-GLVN-8711";

fn error_message_for(error: ConnectionErrorType) -> &'static str {
    match error {
        ConnectionErrorType::TimeOut => "Host time out",
        ConnectionErrorType::MatchFull => "Match is full",
        ConnectionErrorType::NoConnection => "No connection to steam",
        ConnectionErrorType::NoConnectionToHost => {
            "No connection to the host could be made, please check firewall, press enter for help"
        }
        ConnectionErrorType::Unknown => "An unknown error occured!",
        ConnectionErrorType::SteamNotInit => "STEAM is not initialized",
        ConnectionErrorType::InvalidVersion => "Game version of host does not match local version",
        ConnectionErrorType::Kicked => "Kicked due to inactivity",
        ConnectionErrorType::DownloadFailure => "Failed to download custom map",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadingRequest {
    PlayPart,
    StopPart,
    PlayCrossPart,
    Disconnect,
    RestartGame,
    ActivateGameOverlayToWebPage(&'static str),
}

#[derive(Clone, Debug)]
struct LoadFail {
    error: Option<ConnectionErrorType>,
    extra_argument: String,
    until: Until,
}

#[derive(Clone, Copy, Debug)]
enum Until {
    Failure { realtime: f32 },
    Reading { realtime: f32 },
    Restart { current_time: f32 },
}

#[derive(Clone, Debug)]
enum Routine {
    Load,
    LoadFail(LoadFail),
}

#[derive(Clone, Debug, Default)]
pub struct LoadingScreenManager {
    pub is_showing_loading_screen: bool,
    img: usize,
    error_text: usize,
    alpha: f32,
    since_stopped: f32,
    is_playing_disconnect: bool,
    is_part_playing: bool,
    connection_tries: Vec<(ConnectionErrorType, u16)>,
    coroutines: Coroutines<Routine>,
    realtime: RealTime,
    requests: Vec<LoadingRequest>,
}

impl LoadingScreenManager {
    pub fn new(board: &Board, img: usize, error_text: usize) -> Self {
        Self { img, error_text, alpha: board.alpha(img), ..Self::default() }
    }

    pub fn take_requests(&mut self) -> Vec<LoadingRequest> {
        std::mem::take(&mut self.requests)
    }

    pub fn begin_a_frame(&mut self, passed: &Passed) {
        self.realtime.pass(passed.realtime_seconds);
        self.coroutines.begin_a_frame(passed.seconds);
    }

    pub fn update(&mut self, board: &mut Board, passed: &Passed, return_was_pressed: bool) {
        self.fade(board, passed.seconds);
        for routine in self.coroutines.due_after_the_updates() {
            match routine {
                Routine::Load => self.is_showing_loading_screen = false,
                Routine::LoadFail(own) => self.go_on_failing(board, own, passed.unscaled_seconds, return_was_pressed),
            }
        }
    }

    fn fade(&mut self, board: &mut Board, seconds: f32) {
        const PER_SECOND: f32 = 2.0;
        const STAYS_FOR: f32 = 0.5;
        if self.is_showing_loading_screen {
            self.since_stopped = 0.0;
            self.alpha = (self.alpha + seconds * PER_SECOND).clamp(0.0, 1.0);
            if !std::mem::replace(&mut self.is_part_playing, true) {
                self.requests.push(LoadingRequest::PlayPart);
            }
        } else {
            self.since_stopped += seconds;
            if self.since_stopped > STAYS_FOR {
                self.alpha = (self.alpha - seconds * PER_SECOND).clamp(0.0, 1.0);
            }
            if std::mem::take(&mut self.is_part_playing) {
                self.requests.push(LoadingRequest::StopPart);
            }
        }
        board.set_alpha(self.img, self.alpha);
    }

    pub fn start_loading(&mut self) {
        self.is_showing_loading_screen = true;
    }

    pub fn stop_loading(&mut self, board: &mut Board) {
        self.change_loading_screen_text(board, "");
        self.is_showing_loading_screen = false;
    }

    pub fn load_for_seconds(&mut self, time: f32) {
        self.is_showing_loading_screen = true;
        self.coroutines.wait(Yield::WaitForSeconds(time), Routine::Load);
    }

    pub fn load_then_fail(&mut self, error: Option<ConnectionErrorType>, extra_argument: &str) {
        const SECONDS_UNTIL_IT_FAILS: f32 = 1.0;
        if std::mem::replace(&mut self.is_playing_disconnect, true) {
            return;
        }
        self.is_showing_loading_screen = true;
        self.requests.push(LoadingRequest::Disconnect);
        let until = Until::Failure { realtime: self.realtime.since_startup() + SECONDS_UNTIL_IT_FAILS };
        let own = LoadFail { error, extra_argument: extra_argument.into(), until };
        self.coroutines.wait(Yield::Null, Routine::LoadFail(own));
    }

    fn go_on_failing(&mut self, board: &mut Board, mut own: LoadFail, unscaled_seconds: f32, return_was_pressed: bool) {
        const SECONDS_AFTER_IT_HAS_FAILED: f32 = 1.0;
        const SECONDS_TO_READ: f32 = 3.0;
        match own.until {
            Until::Failure { realtime } if self.realtime.since_startup() >= realtime => {
                self.requests.push(LoadingRequest::PlayCrossPart);
                if let Some(error) = own.error {
                    self.tell_the_error(board, error, &own.extra_argument);
                }
                own.until = Until::Reading { realtime: self.realtime.since_startup() + SECONDS_AFTER_IT_HAS_FAILED };
            }
            Until::Reading { realtime } if self.realtime.since_startup() >= realtime => {
                own.until = Until::Restart { current_time: if own.error.is_some() { 0.0 } else { SECONDS_TO_READ } };
            }
            _ => {}
        }
        if let Until::Restart { current_time } = &mut own.until {
            if *current_time >= SECONDS_TO_READ {
                (self.is_showing_loading_screen, self.is_playing_disconnect) = (false, false);
                self.requests.push(LoadingRequest::RestartGame);
                return;
            }
            if own.error == Some(ConnectionErrorType::NoConnectionToHost) && return_was_pressed {
                self.requests.push(LoadingRequest::ActivateGameOverlayToWebPage(HELP_WITH_THE_FIREWALL));
            }
            *current_time += unscaled_seconds;
        }
        self.coroutines.wait(Yield::Null, Routine::LoadFail(own));
    }

    fn tell_the_error(&mut self, board: &mut Board, error: ConnectionErrorType, extra_argument: &str) {
        self.change_loading_screen_text(board, &format!("{}\n{extra_argument}", error_message_for(error)));
        match self.connection_tries.iter_mut().find(|(known, _)| *known == error) {
            Some((_, tries)) => *tries = tries.wrapping_add(1),
            None => self.connection_tries.push((error, 1)),
        }
    }

    pub fn change_loading_screen_text(&self, board: &mut Board, text: &str) {
        board.write_text(self.error_text, text);
        board.show(self.error_text, true);
    }

    pub fn get_most_frequent_error(&self) -> Option<ConnectionErrorType> {
        let most = self.connection_tries.iter().map(|(_, tries)| *tries).max()?;
        self.connection_tries.iter().find(|(_, tries)| *tries == most).map(|(error, _)| *error)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use sf_game::{ConnectionErrorType, Passed};
    use sf_maps::draw::{Element, Screen};

    use super::{LoadingRequest, LoadingScreenManager};
    use crate::answers::{Answers, compare, yes};
    use crate::board::Board;
    use crate::invented_screen::{element, label, picture};

    const ERRORS: [(&str, Option<ConnectionErrorType>); 10] = [
        ("None", None),
        ("TimeOut", Some(ConnectionErrorType::TimeOut)),
        ("MatchFull", Some(ConnectionErrorType::MatchFull)),
        ("NoConnection", Some(ConnectionErrorType::NoConnection)),
        ("NoConnectionToHost", Some(ConnectionErrorType::NoConnectionToHost)),
        ("Unknown", Some(ConnectionErrorType::Unknown)),
        ("SteamNotInit", Some(ConnectionErrorType::SteamNotInit)),
        ("InvalidVersion", Some(ConnectionErrorType::InvalidVersion)),
        ("Kicked", Some(ConnectionErrorType::Kicked)),
        ("DownloadFailure", Some(ConnectionErrorType::DownloadFailure)),
    ];

    fn tell(answers: &mut Answers, own: &mut LoadingScreenManager, board: &Board) {
        for request in own.take_requests() {
            match request {
                LoadingRequest::PlayPart => answers.say("plays part"),
                LoadingRequest::StopPart => answers.say("stops part"),
                LoadingRequest::PlayCrossPart => answers.say("plays cross"),
                LoadingRequest::Disconnect => answers.say("disconnects no"),
                LoadingRequest::RestartGame => answers.say("restarts"),
                LoadingRequest::ActivateGameOverlayToWebPage(page) => answers.say(format_args!("opens {page}")),
            }
        }
        let text = board.label(1).map_or("", |label| &label.text).replace('\n', "|");
        let (alpha, since) = (board.alpha(0).to_bits(), own.since_stopped.to_bits());
        answers.say(format_args!("{} {alpha:08x} {since:08x}", yes(own.is_showing_loading_screen)));
        let error = own.get_most_frequent_error();
        let error = ERRORS.iter().find(|(_, known)| *known == error).map_or("", |(name, _)| *name);
        answers.say(format_args!("{} {text} {error}", yes(board.is_on(1))));
    }

    #[test]
    fn it_loads_and_fails_as_in_the_game() {
        compare("LoadingScreenManager", |dice, answers| {
            dice.roll(1_000_000);
            let mut img = Element { picture: Some(picture()), ..element(None, "img") };
            img.picture = img.picture.map(|own| sf_maps::draw::Picture { color: [1.0, 1.0, 1.0, 0.0], ..own });
            let text = Element { label: Some(label()), is_active: false, ..element(None, "error") };
            let mut board = Board::with(Screen { elements: vec![img, text], ..Screen::default() }, &[], HashMap::new());
            let mut own = LoadingScreenManager::new(&board, 0, 1);
            for _ in 0..120 {
                let seconds = dice.of(&[1.0, 2.0, 8.0]) / 64.0;
                let unscaled_seconds = dice.of(&[1.0, 2.0, 8.0, 24.0]) / 64.0;
                let passed = Passed { seconds, unscaled_seconds, realtime_seconds: unscaled_seconds, pause_time: 1.0 };
                own.begin_a_frame(&passed);
                let return_was_pressed = dice.one_in(5);
                match dice.roll(24) {
                    0 => own.load_for_seconds(dice.of(&[0.1, 0.5])),
                    1 | 2 => {
                        let (_, error) = dice.of(&ERRORS);
                        own.load_then_fail(error, dice.of(&["", "more"]));
                    }
                    3 => own.start_loading(),
                    4 => own.stop_loading(&mut board),
                    _ => {}
                }
                own.update(&mut board, &passed, return_was_pressed);
                tell(answers, &mut own, &board);
            }
        });
    }
}
