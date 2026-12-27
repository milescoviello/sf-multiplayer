//! The parts of NVIDIA PhysX that Stick Fight uses, ported to Rust. Licence: LICENSE in this folder.

mod body;
pub mod math;
mod scene;

pub use body::{Body, Locks, UNITY_TOP_SPIN};
pub use scene::{BodyId, Scene, Settings};
