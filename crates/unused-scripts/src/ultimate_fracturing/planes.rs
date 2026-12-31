use sf_maps::UnityRandom;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::turn_turn;
use sf_physics::unity::{from_euler_degrees, look_with_up};

use super::engine::approximately;
use super::fracture_settings::FractureSettings;
use super::mesh_data::{MeshData, SplitAxis};
use super::vertex_data::VertexData;
use crate::text_examples::matrix::Matrix;

const ONE: Vec3 = vec3(1.0, 1.0, 1.0);
const UP: Vec3 = vec3(0.0, 1.0, 0.0);
const RIGHT: Vec3 = vec3(1.0, 0.0, 0.0);
const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);

pub fn longest_axis(size: Vec3) -> SplitAxis {
    if size.x >= size.y && size.x >= size.z {
        SplitAxis::X
    } else if size.y >= size.x && size.y >= size.z {
        SplitAxis::Y
    } else {
        SplitAxis::Z
    }
}

fn drawn_axis([x, y, z]: [f32; 3], random: &mut UnityRandom) -> SplitAxis {
    let mut chosen = None;
    let [never_x, never_y, never_z] = [x, y, z].map(|share| approximately(share, 0.0));
    for _ in 0..3 {
        let value = random.value();
        if !never_x && (value <= x || (never_y && never_z)) {
            chosen = Some(SplitAxis::X);
        }
        if !never_y && chosen.is_none() && (value <= x + y || never_z) {
            chosen = Some(SplitAxis::Y);
        }
        chosen.get_or_insert(SplitAxis::Z);
    }
    chosen.unwrap_or(SplitAxis::Z)
}

pub fn get_random_plane_split_matrix(
    mesh: &MeshData,
    settings: &FractureSettings,
    source_rotation: Quat,
    random: &mut UnityRandom,
) -> (Matrix, SplitAxis) {
    const TILT: f32 = 45.0;
    let place = mesh.place;
    let (low, high) = if settings.splits_world_space {
        (mesh.min - place.position, mesh.max - place.position)
    } else {
        let to_local = Matrix::trs(place.position, place.rotation, place.scale).inverse();
        let turned = |own: &VertexData| VertexData {
            vertex: to_local.multiply_point_3x4(own.vertex),
            ..VertexData::new(own.vertex_hash)
        };
        MeshData::compute_min_max(&mesh.vertex_data.iter().map(turned).collect::<Vec<_>>())
    };
    let size = high - low;
    let axis =
        if settings.split_regularly { longest_axis(size) } else { drawn_axis(settings.split_probability, random) };
    let [x, y, z] = settings.split_variation;
    let mut tilts = |variation: f32| [0; 2].map(|_| random.between(-TILT, TILT) * variation);
    let (along, turn) = match axis {
        SplitAxis::X => {
            let [about_y, about_z] = tilts(x);
            (size.x, turn_turn(look_with_up(-UP, RIGHT), from_euler_degrees([0.0, about_y, about_z])))
        }
        SplitAxis::Y => {
            let [about_x, about_z] = tilts(y);
            (size.y, from_euler_degrees([about_x, 0.0, about_z]))
        }
        SplitAxis::Z | SplitAxis::Longest => {
            let [about_x, about_y] = tilts(z);
            (size.z, turn_turn(look_with_up(-UP, FORWARD), from_euler_degrees([about_x, about_y, 0.0])))
        }
    };
    let reach = along * 0.5;
    let reach = (f64::from(reach) * f64::from(settings.split_size_variation) * f64::from(0.8_f32)) as f32;
    let [x, y, z] = [0; 3].map(|_| random.between(-1.0, 1.0) * reach);
    let turn = if settings.splits_world_space { turn } else { turn_turn(source_rotation, turn) };
    (Matrix::trs(vec3(x, y, z) + place.position, turn, ONE), axis)
}
