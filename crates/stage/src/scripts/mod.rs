mod animation;
mod blinker;
mod chance;
mod follower;
mod forces;
mod ghost;
mod lava;
mod path;
mod pickup;
mod pillar;
mod rock;
mod sight;
mod spin;

use sf_maps::{CallAction, Part};
use sf_physics::math::Vec3;
use sf_physics::{BodyId, Scene};

use crate::level::Moment;

pub use animation::Animation;
pub use blinker::Blinker;
pub use follower::Follower;
pub use forces::{Lift, SteadyPush, TurnsIntoItsMotion};
pub use ghost::{Ghost, Times};
pub use lava::Lava;
pub use path::Path;
pub use pickup::Pickup;
pub use pillar::Pillar;
pub use rock::WhenTouched;
pub use sight::Sight;
pub use spin::Spin;

const LONGEST_FRAME: f32 = 0.02;

pub enum Script {
    Animation(Animation),
    WhenTouched(WhenTouched),
    Ghost(Ghost),
    Spin(Spin),
    Pickup(Pickup),
    Path(Path),
    SteadyPush(SteadyPush),
    TurnsIntoItsMotion,
    Lift(Lift),
    Sight(Sight),
    Blinker(Blinker),
    Follower(Follower),
    Lava(Lava),
    Pillar(Pillar),
}

pub struct Touch {
    pub by: Option<BodyId>,
    pub at: Vec3,
    pub is_new: bool,
}

impl Script {
    pub fn of(moment: &mut Moment, part: &Part) -> Option<Self> {
        let own = moment.own();
        Some(match part {
            Part::CodeAnimation(motion) => Self::Animation(Animation::new(motion, moment)),
            Part::CollisionEvent { calls, ignore_seconds, accepts } => Self::WhenTouched(WhenTouched {
                calls: calls.clone(),
                ignores_for_seconds: *ignore_seconds,
                accepts: *accepts,
                is_done: false,
            }),
            Part::GhostPlatform { on_seconds, off_seconds, start_after, start_on, .. } => {
                let blink = own.parts.iter().find_map(|part| match part {
                    Part::StateAnimation(blink) => Some(blink.clone()),
                    _ => None,
                })?;
                let (on_seconds, off_seconds, start_after, start_on) =
                    (*on_seconds, *off_seconds, *start_after, *start_on);
                Self::Ghost(Ghost::new(Times { on_seconds, off_seconds, start_after, start_on }, &blink, moment))
            }
            Part::Spin { degrees_per_second, start_seconds, delay, curve } => {
                Self::Spin(Spin::new(*degrees_per_second, *start_seconds, *delay, curve))
            }
            Part::WeaponPickup { up_force, unending, .. } => {
                Self::Pickup(Pickup::new(*up_force, unending.then_some(own.position)))
            }
            Part::PathMover(mover) => Self::Path(Path::new(mover, &moment.tree.nodes)),
            Part::SteadyForce { direction, amount } => {
                Self::SteadyPush(SteadyPush { direction: *direction, amount: *amount })
            }
            Part::TurnsIntoItsMotion => Self::TurnsIntoItsMotion,
            Part::LiftsMoreWhenRising => Self::Lift(Lift::of(own)),
            Part::ReachesAsFarAsItSees { layers } => {
                let carries = own.parts.iter().find_map(|part| match part {
                    Part::CarriesToWhatItSees { node } => Some(*node as usize),
                    _ => None,
                });
                Self::Sight(Sight { layers: *layers, carries })
            }
            Part::Blinks { node, on_seconds, off_seconds } => Self::Blinker(Blinker {
                node: *node as usize,
                on_seconds: *on_seconds,
                off_seconds: *off_seconds,
                counter: 0.0,
                is_on: false,
            }),
            Part::Follows { node, sets_local_place, lowest, highest, multiplier } => Self::Follower(Follower {
                node: *node as usize,
                sets_local_place: *sets_local_place,
                lowest: *lowest,
                highest: *highest,
                multiplier: *multiplier,
            }),
            Part::RandomVariation { scale, position, rotation } => {
                chance::vary(*scale, *position, *rotation, moment);
                return None;
            }
            Part::RandomObjects { nodes } => {
                chance::choose(nodes, moment);
                return None;
            }
            Part::LavaFlow(flow) => Self::Lava(Lava::new(flow)),
            Part::Pillar { value, value_cap, is_stood_on, multiplier, .. } => {
                Self::Pillar(Pillar::new(*value, *value_cap, *is_stood_on, *multiplier, moment))
            }
            _ => return None,
        })
    }

    pub fn before_the_step(&mut self, moment: &mut Moment) {
        match self {
            Self::SteadyPush(push) => push.before_the_step(moment),
            Self::Pillar(pillar) => pillar.before_the_step(),
            _ => {}
        }
    }

    pub fn touched(&mut self, moment: &mut Moment, touch: &Touch) {
        let by_a_person = touch.by.is_some_and(|body| moment.people.contains_key(&body));
        match self {
            Self::WhenTouched(event) if touch.is_new => event.touched(moment, by_a_person),
            Self::Pillar(pillar) if by_a_person => pillar.touched(moment, touch.at),
            _ => {}
        }
    }

    pub fn update(&mut self, moment: &mut Moment) {
        match self {
            Self::WhenTouched(event) => event.ignores_for_seconds -= moment.seconds,
            Self::Ghost(ghost) => ghost.update(moment),
            Self::Spin(spin) => spin.update(moment),
            Self::Pickup(pickup) => pickup.update(moment),
            Self::Path(path) => path.update(moment),
            Self::TurnsIntoItsMotion => TurnsIntoItsMotion::update(moment),
            Self::Lift(lift) => lift.update(moment),
            Self::Blinker(blinker) => blinker.update(moment),
            Self::Lava(lava) => lava.update(moment),
            Self::Pillar(pillar) => pillar.update(moment),
            Self::Animation(_) | Self::SteadyPush(_) | Self::Sight(_) | Self::Follower(_) => {}
        }
    }

    pub fn after_the_updates(&mut self, moment: &mut Moment) {
        match self {
            Self::Animation(animation) => animation.go_on(moment),
            Self::Ghost(ghost) => ghost.go_on(moment),
            _ => {}
        }
    }

    pub fn late_update(&mut self, moment: &mut Moment) {
        match self {
            Self::Sight(sight) => sight.late_update(moment),
            Self::Follower(follower) => follower.late_update(moment),
            _ => {}
        }
    }

    pub fn end_of_frame(&mut self, moment: &mut Moment) {
        match self {
            Self::Animation(animation) => animation.end_of_frame(moment),
            Self::Ghost(ghost) => ghost.end_of_frame(moment),
            _ => {}
        }
    }

    pub fn enabled(&mut self, moment: &mut Moment) {
        if let Self::Animation(animation) = self {
            animation.enabled(moment);
        }
    }

    pub fn disabled(&mut self, moment: &mut Moment) {
        if let Self::Animation(animation) = self {
            animation.disabled(moment);
        }
    }

    pub fn called(&mut self, action: CallAction, moment: &mut Moment) {
        if let (Self::Animation(animation), CallAction::RockGo | CallAction::PlayAnimation) = (self, action) {
            animation.play(moment);
        }
    }
}

pub fn act_on_an_object(action: CallAction, moment: &mut Moment) {
    if action == CallAction::RockFall {
        rock::fall(moment);
    }
}

fn place(scene: &Scene, body: BodyId) -> Vec3 {
    scene.bodies[body].pose().position
}
