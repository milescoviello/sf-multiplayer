mod forces;
mod path;
mod pickup;

use sf_maps::{Node, Part};
use sf_physics::math::Vec3;
use sf_physics::{BodyId, Scene};

use crate::level::Moment;

pub use forces::{Lift, SteadyPush, TurnsIntoItsMotion};
pub use path::Path;
pub use pickup::Pickup;

pub enum Script {
    Pickup(Pickup),
    Path(Path),
    SteadyPush(SteadyPush),
    TurnsIntoItsMotion,
    Lift(Lift),
}

impl Script {
    pub fn of(nodes: &[Node], node: usize, part: &Part) -> Option<Self> {
        Some(match part {
            Part::WeaponPickup { up_force, unending, .. } => {
                Self::Pickup(Pickup::new(*up_force, unending.then_some(nodes[node].position)))
            }
            Part::PathMover(mover) => Self::Path(Path::new(mover, nodes)),
            Part::SteadyForce { direction, amount } => {
                Self::SteadyPush(SteadyPush { direction: *direction, amount: *amount })
            }
            Part::TurnsIntoItsMotion => Self::TurnsIntoItsMotion,
            Part::LiftsMoreWhenRising => Self::Lift(Lift::of(&nodes[node])),
            _ => return None,
        })
    }

    pub fn before_the_step(&mut self, moment: &mut Moment) {
        if let Self::SteadyPush(push) = self {
            push.before_the_step(moment);
        }
    }

    pub fn update(&mut self, moment: &mut Moment) {
        match self {
            Self::Pickup(pickup) => pickup.update(moment),
            Self::Path(path) => path.update(moment),
            Self::TurnsIntoItsMotion => TurnsIntoItsMotion::update(moment),
            Self::Lift(lift) => lift.update(moment),
            Self::SteadyPush(_) => {}
        }
    }
}

fn place(scene: &Scene, body: BodyId) -> Vec3 {
    scene.bodies[body].pose().position
}
