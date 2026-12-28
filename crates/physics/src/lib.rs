//! The parts of NVIDIA PhysX that Stick Fight uses, ported to Rust. Licence: LICENSE in this folder.
#![allow(clippy::many_single_char_names, clippy::similar_names)]

mod body;
mod bounds;
mod boxes;
mod capsule;
pub mod casts;
mod constraint;
pub mod cook;
mod epa;
mod friction;
mod gjk;
mod groups;
mod hull;
mod joint;
mod limits;
mod manifold;
mod mass;
pub mod math;
mod merge;
mod near;
mod population;
mod projection;
mod rotations;
mod round;
mod rounds;
mod rows;
mod scene;
pub mod script;
mod simplex;
mod sleep;
mod solids;
mod sse;
mod sweep;
mod trig;
pub mod unity;

pub use body::{Body, Locks, Push, UNITY_TOP_SPIN};
pub use capsule::Capsule;
pub use friction::{Combine, Surface};
pub use hull::Solid;
pub use joint::{Drive, Freedom, Give, Joint};
pub use manifold::Contact;
pub use mass::Balance;
pub use population::{JointId, ShapeId};
pub use scene::{BodyId, Form, Scene, Settings, Shape};
pub use sleep::Sleep;
