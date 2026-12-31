mod cap;
mod chunks;
mod combined_mesh;
mod connectivity;
mod edges;
mod mesh_data;
mod split;
mod support_plane;
mod vertices;

use sf_physics::math::{Vec3, vec3};

use crate::dice::Dice;

pub fn spot(dice: &mut Dice) -> Vec3 {
    let mut part = |parts: f32| (dice.roll(33) as f32 - 16.0) / parts;
    let (x, y) = (part(8.0), part(7.0));
    vec3(x, y, part(3.0))
}

pub fn listed(all: impl IntoIterator<Item = impl std::fmt::Display>) -> String {
    all.into_iter().map(|one| one.to_string()).collect::<Vec<_>>().join(",")
}
