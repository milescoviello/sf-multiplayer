use sf_maps::Part;
use sf_physics::math::{Vec3, vec3};

use super::Script;
use super::coroutines::{Coroutines, Yield};
use crate::level::{Happening, MapSound, Materials, State};
use crate::moment::Moment;
use crate::vector;

#[derive(Clone)]
pub struct GhostPlatform {
    on_time: f32,
    off_time: f32,
    start_after: f32,
    counter: f32,
    is_on: bool,
    has_anim: bool,
    start_position: Vec3,
    coroutines: Coroutines<Fade>,
}

#[derive(Clone, Copy)]
enum Fade {
    InTurnsOn,
    OutBlinks,
    OutTurnsOff,
    OutLetsThrough,
}

impl GhostPlatform {
    /// The game's `Start` fails on a platform without a `CodeStateAnimation`, which leaves it on for good.
    pub fn start([on_time, off_time, start_after]: [f32; 3], start_on: bool, moment: &mut Moment) -> Self {
        let start_position = vector(moment.own().position);
        let anim = moment.tree.nodes[moment.node].parts.iter_mut().find_map(|part| match part {
            Part::StateAnimation(anim) => Some(anim),
            _ => None,
        });
        let has_anim = anim.is_some();
        if let Some(anim) = anim {
            (anim.dont_play_for, anim.starts_in_first) = (1.0, start_on);
        }
        let is_on = start_on || !has_anim;
        let coroutines = Coroutines::default();
        let made = Self { on_time, off_time, start_after, counter: 0.0, is_on, has_anim, start_position, coroutines };
        if !is_on {
            made.turn_off(moment);
            moment.switch_colliders(false);
        } else if has_anim {
            made.turn_on(moment);
        }
        made
    }

    fn fade_in(&mut self, moment: &mut Moment) {
        moment.happened.push(Happening::Heard(MapSound::GhostPlatform));
        if self.has_anim {
            moment.set_state1(true);
            self.coroutines.wait(Yield::WaitForSeconds(2.0), Fade::InTurnsOn);
        }
    }

    fn fade_out(&mut self) {
        self.coroutines.wait(Yield::WaitForSeconds(1.0), Fade::OutBlinks);
    }

    fn turn_off(&self, moment: &mut Moment) {
        moment.look().materials = Materials::Off;
        let mut to = moment.local();
        to.position = self.start_position + vec3(2.0, 0.0, 0.0);
        moment.write(to);
    }

    fn turn_on(&self, moment: &mut Moment) {
        moment.look().materials = Materials::On;
        let mut to = moment.local();
        to.position = self.start_position;
        moment.write(to);
    }
}

impl Script for GhostPlatform {
    fn begin_a_frame(&mut self, seconds: f32) {
        self.coroutines.begin_a_frame(seconds);
    }

    fn update(&mut self, moment: &mut Moment) {
        if self.start_after > 0.0 {
            self.start_after -= moment.seconds;
            return;
        }
        self.counter += moment.seconds;
        if moment.is_guest() {
            return;
        }
        if self.is_on && self.counter > self.on_time {
            (self.is_on, self.counter) = (false, -3.0);
            self.fade_out();
        }
        if !self.is_on && self.counter > self.off_time {
            (self.is_on, self.counter) = (true, -3.0);
            self.fade_in(moment);
        }
    }

    fn after_the_updates(&mut self, moment: &mut Moment) {
        for fade in self.coroutines.due_after_the_updates() {
            match fade {
                Fade::InTurnsOn => {
                    self.turn_on(moment);
                    moment.switch_colliders(true);
                }
                Fade::OutBlinks => {
                    moment.happened.push(Happening::Heard(MapSound::GhostPlatform));
                    if self.has_anim {
                        moment.set_state1(false);
                        self.coroutines.wait(Yield::WaitForSeconds(2.0), Fade::OutTurnsOff);
                    }
                }
                Fade::OutTurnsOff => {
                    self.turn_off(moment);
                    self.coroutines.wait(Yield::WaitForSeconds(0.1), Fade::OutLetsThrough);
                }
                Fade::OutLetsThrough => moment.switch_colliders(false),
            }
        }
    }

    fn on_disable(&mut self, _: &mut Moment) {
        self.coroutines.stop_all();
    }

    fn get_data(&self) -> Option<State> {
        Some(State::Ghost { is_on: self.is_on })
    }

    fn set_data(&mut self, state: State, moment: &mut Moment) {
        let State::Ghost { is_on } = state else { return };
        if self.is_on && !is_on {
            (self.is_on, self.counter) = (false, -2.0);
            self.fade_out();
        } else if !self.is_on && is_on {
            (self.is_on, self.counter) = (true, -2.0);
            self.fade_in(moment);
        }
    }
}
