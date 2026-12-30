use std::error::Error;

use fastrand::Rng;
use glam::{Affine3A, Vec3};
use sf_game::Passed;
use sf_maps::draw::{Art, Scene};
use sf_stage::Frame;

use crate::board::Board;
use crate::particles::Emitter;
use crate::sight::{Seen, Sight};

const RIG: &str = "RigidCam";
const SECONDS_UNTIL_IT_SAYS_WHY: f32 = 1.0;
const SECONDS_UNTIL_IT_IS_READ: f32 = 1.0;
const SECONDS_TO_READ: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionErrorType {
    TimeOut,
    MatchFull,
    NoConnection,
    NoConnectionToHost,
    Unknown,
    SteamNotInit,
    InvalidVersion,
    Kicked,
    DownloadFailure,
}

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

#[derive(Clone, Copy, Debug)]
enum LoadFail {
    Waits { seconds: f32, error: ConnectionErrorType },
    HasFailed { seconds: f32 },
    IsRead { seconds: f32 },
}

#[derive(Clone, Copy, Debug)]
enum Turn {
    Waits(LoadFail),
    Fails(ConnectionErrorType),
    IsOver,
}

impl LoadFail {
    fn go_on(self, &Passed { unscaled_seconds, realtime_seconds, .. }: &Passed) -> Turn {
        match self {
            Self::Waits { seconds, error } if seconds + realtime_seconds >= SECONDS_UNTIL_IT_SAYS_WHY => {
                Turn::Fails(error)
            }
            Self::Waits { seconds, error } => Turn::Waits(Self::Waits { seconds: seconds + realtime_seconds, error }),
            Self::HasFailed { seconds } if seconds + realtime_seconds < SECONDS_UNTIL_IT_IS_READ => {
                Turn::Waits(Self::HasFailed { seconds: seconds + realtime_seconds })
            }
            Self::HasFailed { .. } => Turn::Waits(Self::IsRead { seconds: unscaled_seconds }),
            Self::IsRead { seconds } if seconds < SECONDS_TO_READ => {
                Turn::Waits(Self::IsRead { seconds: seconds + unscaled_seconds })
            }
            Self::IsRead { .. } => Turn::IsOver,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    GoesOn,
    StartsOver,
}

pub struct LoadingScreenManager {
    pub board: Board,
    sight: Sight,
    seen: Seen,
    img: usize,
    error_text: usize,
    part: Option<usize>,
    cross_part: Option<usize>,
    alpha: f32,
    part_is_playing: bool,
    since_stopped: f32,
    is_showing_loading_screen: bool,
    load_fail: Option<LoadFail>,
}

impl LoadingScreenManager {
    pub fn new(art: &mut Art, rig: &Scene, first_spark: usize) -> Result<Self, Box<dyn Error>> {
        let screen = art.screen(RIG)?;
        let board = Board::new(art, screen);
        let find = |name: &str| board.find(name).ok_or_else(|| format!("the loading screen has no {name}"));
        let (img, error_text) = (find("Image")?, find("ErrorText")?);
        let node = |name: &str| rig.nodes.iter().position(|node| node.name == name);
        let (part, cross_part) = (node("Ring"), node("X"));
        let sight = Sight::new(rig, first_spark);
        let mut seen = sight.begin(&sight.placed.world, art.gravity()?, &mut Rng::new());
        for node in [part, cross_part].into_iter().flatten() {
            seen.emitter(&sight, node).into_iter().for_each(Emitter::stop);
        }
        Ok(Self {
            board,
            sight,
            seen,
            img,
            error_text,
            part,
            cross_part,
            alpha: 0.0,
            part_is_playing: false,
            since_stopped: 0.0,
            is_showing_loading_screen: false,
            load_fail: None,
        })
    }

    pub fn load_then_fail(&mut self, error: ConnectionErrorType) {
        if self.load_fail.is_none() {
            self.is_showing_loading_screen = true;
            self.load_fail = Some(LoadFail::Waits { seconds: 0.0, error });
        }
    }

    pub fn look_at_the_local_side(&mut self, is_local: bool) {
        self.board.switch(0, is_local);
    }

    pub fn camera(&self) -> f32 {
        self.board.position_of(0).z
    }

    pub fn update(&mut self, passed: &Passed) -> After {
        let &Passed { seconds, unscaled_seconds, .. } = passed;
        self.fade(seconds);
        let after = self.go_on_failing(passed);
        self.board.step(Frame { seconds, unscaled_seconds }, false);
        let slid = Vec3::Z * self.camera();
        let world: Vec<Affine3A> =
            self.sight.placed.world.iter().map(|world| Affine3A::from_translation(slid) * *world).collect();
        self.seen.step(&self.sight, &world, seconds);
        after
    }

    fn fade(&mut self, seconds: f32) {
        const PER_SECOND: f32 = 2.0;
        const STAYS_FOR: f32 = 0.5;
        if self.is_showing_loading_screen {
            self.since_stopped = 0.0;
            self.alpha = (self.alpha + seconds * PER_SECOND).clamp(0.0, 1.0);
        } else {
            self.since_stopped += seconds;
            if self.since_stopped > STAYS_FOR {
                self.alpha = (self.alpha - seconds * PER_SECOND).clamp(0.0, 1.0);
            }
        }
        self.board.set_alpha(self.img, self.alpha);
        self.board.show(self.img, self.alpha > 0.0);
        let shows = self.is_showing_loading_screen;
        if std::mem::replace(&mut self.part_is_playing, shows) != shows
            && let Some(part) = self.part.and_then(|part| self.seen.emitter(&self.sight, part))
        {
            part.let_emit(shows);
            if shows {
                part.play();
            }
        }
    }

    fn go_on_failing(&mut self, passed: &Passed) -> After {
        match self.load_fail.take().map(|load_fail| load_fail.go_on(passed)) {
            None => {}
            Some(Turn::Waits(load_fail)) => self.load_fail = Some(load_fail),
            Some(Turn::Fails(error)) => {
                self.connection_failed();
                self.change_loading_screen_text(&format!("{}\n", error_message_for(error)));
                self.load_fail = Some(LoadFail::HasFailed { seconds: 0.0 });
            }
            Some(Turn::IsOver) => {
                self.is_showing_loading_screen = false;
                return After::StartsOver;
            }
        }
        After::GoesOn
    }

    fn connection_failed(&mut self) {
        if let Some(cross) = self.cross_part.and_then(|cross| self.seen.emitter(&self.sight, cross)) {
            cross.play();
        }
    }

    fn change_loading_screen_text(&mut self, text: &str) {
        self.board.write_text(self.error_text, text);
        self.board.show(self.error_text, true);
    }

    pub fn emitters(&self) -> impl Iterator<Item = (usize, &Emitter)> {
        self.sight.emitters(&self.seen, |node| self.sight.placed.shown[node])
    }
}

#[cfg(test)]
mod tests {
    use sf_game::Passed;

    use super::{ConnectionErrorType, LoadFail, Turn};

    #[test]
    fn it_says_why_after_a_second_and_starts_over_four_seconds_later() {
        const FRAME: f32 = 1.0 / 64.0;
        let passed = Passed { seconds: 0.0, unscaled_seconds: FRAME, realtime_seconds: FRAME };
        let mut now = LoadFail::Waits { seconds: 0.0, error: ConnectionErrorType::SteamNotInit };
        let mut says_why_in = None;
        for frame in 1.. {
            now = match now.go_on(&passed) {
                Turn::Waits(now) => now,
                Turn::Fails(error) => {
                    says_why_in = Some((frame, error));
                    LoadFail::HasFailed { seconds: 0.0 }
                }
                Turn::IsOver => {
                    assert_eq!(says_why_in, Some((64, ConnectionErrorType::SteamNotInit)));
                    assert_eq!(frame, 64 + 64 + 3 * 64);
                    return;
                }
            };
        }
    }
}
