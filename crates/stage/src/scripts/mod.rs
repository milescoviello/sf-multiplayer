mod animation;
mod blinker;
mod chance;
mod clip;
mod countdown;
mod follower;
mod forces;
mod gathering;
mod ghost;
mod lava;
mod path;
mod pickup;
mod piece;
mod pillar;
mod rock;
mod screen;
mod sight;
mod spawner;
mod spin;
mod time;
mod treadmill;

use sf_maps::{CallAction, Part};
use sf_physics::BodyId;
use sf_physics::math::Vec3;
use sf_physics::unity::from_euler_degrees;

use crate::level::{Moment, State};

pub use forces::twist_into_the_motion;

const LONGEST_FRAME: f32 = 0.02;

pub struct Touch {
    pub by: Option<BodyId>,
    pub at: Vec3,
    pub rush: Vec3,
    pub is_new: bool,
}

impl Touch {
    fn by_a_person(&self, moment: &Moment) -> Option<usize> {
        moment.people.get(&self.by?).copied()
    }
}

pub trait Copied {
    fn copy(&self) -> Box<dyn Script>;
}

impl<S: Script + Clone + 'static> Copied for S {
    fn copy(&self) -> Box<dyn Script> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn Script> {
    fn clone(&self) -> Self {
        (**self).copy()
    }
}

pub trait Script: Copied + Send {
    fn before_the_step(&mut self, _: &mut Moment) {}
    fn touched(&mut self, _: &mut Moment, _: &Touch) {}
    fn update(&mut self, _: &mut Moment) {}
    fn after_the_updates(&mut self, _: &mut Moment) {}
    fn play_clips(&mut self, _: &mut Moment) {}
    fn late_update(&mut self, _: &mut Moment) {}
    fn end_of_frame(&mut self, _: &mut Moment) {}
    fn enabled(&mut self, _: &mut Moment) {}
    fn disabled(&mut self, _: &mut Moment) {}
    fn called(&mut self, _: CallAction, _: &mut Moment) {}
    fn struck(&mut self, _: &mut Moment, _: Vec3, _: f32) {}
    fn broken(&mut self, _: &mut Moment, _: Vec3, _: f32) {}
    fn state(&self) -> Option<State> {
        None
    }

    fn follow_the_host(&mut self, _: State) {}
}

pub fn script_of(part: &Part, moment: &mut Moment) -> Option<Box<dyn Script>> {
    moving(part, moment).or_else(|| switching(part, moment)).or_else(|| making(part, moment))
}

fn moving(part: &Part, moment: &mut Moment) -> Option<Box<dyn Script>> {
    let own = moment.own();
    Some(match part {
        Part::CodeAnimation(motion) => Box::new(animation::Animation::new(motion, moment)),
        Part::Clip(clip) => Box::new(clip::Player::new(clip, moment)),
        Part::FacesTheCamera => Box::new(screen::FacesTheCamera),
        Part::Spin { degrees_per_second, start_seconds, delay, curve } => {
            Box::new(spin::Spin::new(*degrees_per_second, *start_seconds, *delay, curve))
        }
        Part::WeaponPickup { up_force, unending, .. } => {
            Box::new(pickup::Pickup::new(*up_force, unending.then_some(own.position)))
        }
        Part::PathMover(mover) => Box::new(path::Path::new(mover, &moment.tree.nodes)),
        Part::SteadyForce { direction, amount } => {
            Box::new(forces::SteadyPush { direction: *direction, amount: *amount })
        }
        Part::TurnsIntoItsMotion => Box::new(forces::TurnsIntoItsMotion),
        Part::LiftsMoreWhenRising => Box::new(forces::Lift::of(own)),
        Part::Follows { node, sets_local_place, lowest, highest, multiplier } => Box::new(follower::Follower {
            node: *node as usize,
            sets_local_place: *sets_local_place,
            lowest: *lowest,
            highest: *highest,
            multiplier: *multiplier,
        }),
        Part::Pillar { value, value_cap, is_stood_on, multiplier, .. } => {
            Box::new(pillar::Pillar::new(*value, *value_cap, *is_stood_on, *multiplier, moment))
        }
        Part::SteadyMove { speed } => Box::new(screen::SteadyMove { speed: *speed }),
        Part::Treadmill => Box::new(treadmill::Treadmill::default()),
        Part::LaunchForce { velocity, whole_tree, own_forward } => {
            forces::launch(*velocity, *whole_tree, *own_forward, moment);
            return None;
        }
        _ => return None,
    })
}

fn switching(part: &Part, moment: &mut Moment) -> Option<Box<dyn Script>> {
    let own = moment.own();
    Some(match part {
        Part::CollisionEvent { calls, ignore_seconds, accepts } => Box::new(rock::WhenTouched {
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
            let (on_seconds, off_seconds, start_after, start_on) = (*on_seconds, *off_seconds, *start_after, *start_on);
            Box::new(ghost::Ghost::new(ghost::Times { on_seconds, off_seconds, start_after, start_on }, &blink, moment))
        }
        Part::ReachesAsFarAsItSees { layers } => {
            let carries = own.parts.iter().find_map(|part| match part {
                Part::CarriesToWhatItSees { node } => Some(*node as usize),
                _ => None,
            });
            Box::new(sight::Sight { layers: *layers, carries })
        }
        Part::CountsDown { shows, seconds_each } => {
            Box::new(countdown::CountDown::new(shows.map(|node| node as usize), *seconds_each))
        }
        Part::Blinks { node, on_seconds, off_seconds } => Box::new(blinker::Blinker {
            node: *node as usize,
            on_seconds: *on_seconds,
            off_seconds: *off_seconds,
            counter: 0.0,
            is_on: false,
        }),
        Part::LavaFlow(flow) => Box::new(lava::Lava::new(flow)),
        Part::HiddenBelowScreen { .. } => Box::new(screen::HiddenBelow { layer: own.layer }),
        Part::TimeEvent { seconds, calls, repeat, disable_after, once, enabled } => Box::new(time::Timer {
            seconds: *seconds,
            calls: calls.clone(),
            repeats: *repeat,
            ends_after: *disable_after,
            fires_once: *once,
            is_on: *enabled,
            counter: 0.0,
            has_fired: false,
        }),
        Part::RemoveAfter { seconds } => Box::new(time::Expiry { seconds_left: *seconds }),
        Part::Shrinks { seconds } => {
            Box::new(time::Shrinking { seconds: *seconds, left: 1.0, start: moment.local().scale })
        }
        Part::RemovedOffScreen => Box::new(screen::GoneOffScreen::default()),
        Part::GathersWhatIsBelow => {
            gathering::gather(moment);
            return None;
        }
        _ => return None,
    })
}

fn making(part: &Part, moment: &mut Moment) -> Option<Box<dyn Script>> {
    Some(match part {
        Part::ObjectSpawner { spawnable, start_delay, rate, random, limit, sync_position, .. } => {
            Box::new(spawner::Spawner {
                spawnable: *spawnable,
                start_delay: *start_delay,
                rate: *rate,
                random: *random,
                counter: -moment.draw([0.0, *random]),
                left: *limit,
                is_shared: *sync_position,
            })
        }
        Part::AreaSpawner(own) => Box::new(spawner::Area { spawner: own.clone(), age: 0.0, counter: 0.0 }),
        Part::DelayedSpawn(own) => Box::new(spawner::Fuse {
            seconds_left: own.seconds * moment.stretch(),
            is_burning: !own.waits_for_start,
            is_done: false,
            removes_self: own.removes_self,
            rotation: own.turned.map(from_euler_degrees),
            makes: own.makes,
        }),
        Part::Destructible(makeup) => Box::new(piece::Piece { makeup: makeup.clone(), is_reported: false }),
        Part::RandomSize { between, curve } => {
            chance::resize(*between, curve, moment);
            return None;
        }
        Part::RandomVariation { scale, position, rotation } => {
            chance::vary(*scale, *position, *rotation, moment);
            return None;
        }
        Part::RandomObjects { nodes } => {
            chance::choose(nodes, moment);
            return None;
        }
        _ => return None,
    })
}

pub fn act_on_an_object(action: CallAction, moment: &mut Moment) {
    match action {
        CallAction::RockFall => rock::fall(moment),
        CallAction::SetKinematic { on } => moment.set_kinematic(moment.node, on),
        CallAction::EnableCollider { on } => moment.switch_colliders(on),
        _ => {}
    }
}
