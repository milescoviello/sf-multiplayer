use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::{from_euler_degrees, stored_rotation};
use sf_unused_scripts::text_examples::matrix::Matrix;
use sf_unused_scripts::ultimate_fracturing::mesh_data::{
    MeshData, Parts, Place, Sources, SplitAxis, decreasing_size, increasing_size,
};
use sf_unused_scripts::ultimate_fracturing::mesh_data_connectivity::{Face, MeshDataConnectivity};
use sf_unused_scripts::ultimate_fracturing::mesh_face_connectivity::MeshFaceConnectivity;
use sf_unused_scripts::ultimate_fracturing::vertex_data::VertexData;

use super::connectivity::tell_the_faces;
use super::vertices::{place, some_mesh, tell_the_vertex};
use super::{listed, spot};
use crate::answers::{Answers, compare, yes};
use crate::bosses::{word, words};
use crate::dice::Dice;

const ONE: Vec3 = vec3(1.0, 1.0, 1.0);
const MATERIALS: [&str; 1] = ["wood"];

pub fn corner(dice: &mut Dice) -> Vec3 {
    let mut part = |size: f32| dice.roll(3) as f32 * size;
    let (x, y) = (part(0.75), part(0.5));
    vec3(x, y, part(1.25))
}

pub fn turn(dice: &mut Dice) -> Quat {
    let across = dice.roll(8) as f32 * 45.0;
    from_euler_degrees([across, dice.roll(4) as f32 * 90.0, 0.0])
}

pub fn in_words(turn: Quat) -> String {
    [turn.x, turn.y, turn.z, turn.w].map(word).join(",")
}

pub fn triangles(dice: &mut Dice, count: u32, corners: u32) -> Vec<i32> {
    (0..count * 3).map(|_| dice.roll(corners) as i32).collect()
}

pub fn tell_the_mesh(own: &MeshData, told: &mut Answers) {
    let Place { position, rotation, scale } = own.place;
    let place = format!("{} {} {}", words(position), in_words(rotation), words(scale));
    let materials = listed(own.materials.iter().map(|own| own.map_or("none", |own| MATERIALS[own])));
    let bounds = format!("{} {}", words(own.min), words(own.max));
    let close = own.split_close_sub_mesh.map_or(-1, |own| own as i32);
    let counts = (own.indices.len(), close);
    told.say(format_args!("{} {} {place} {bounds} {} {materials}", counts.0, counts.1, own.current_vertex_hash));
    own.indices.iter().for_each(|indices| told.say(format_args!("indices {}", listed(indices))));
    for one in &own.vertex_data {
        tell_the_vertex(one, told);
    }
    tell_the_faces(&own.connectivity, told);
}

#[test]
fn a_mesh_is_taken_apart_and_put_together_again() {
    compare("UltimateFracturing.MeshData", |dice, told| {
        dice.roll(1_000_000);
        let corners = dice.of(&[4, 24]);
        let mut mesh = some_mesh(dice, corners);
        mesh.vertices = (0..corners).map(|_| corner(dice)).collect();
        mesh.triangles = dice.some(1, 2, |dice, _| {
            let count = dice.roll(4);
            triangles(dice, count, corners as u32)
        });
        let materials = if dice.chance() { None } else { Some([Some(0), None]) };
        let position = spot(dice);
        let own = Place { position, rotation: stored_rotation(turn(dice)), scale: ONE };
        let to_world = place(dice);
        let to_world = dice.chance().then_some(&to_world);
        let split_close_sub_mesh = Some(dice.roll(3) as usize);
        let materials = materials.as_ref().map(<[_; 2]>::as_slice);
        let made = MeshData::of_mesh(own, &mesh, materials, to_world, split_close_sub_mesh, dice.chance());
        tell_the_mesh(&made, told);
        let to_local = Matrix::trs(own.position, stored_rotation(own.rotation), own.scale).inverse();
        let filled = made.get_deep_copy().fill_mesh_filter(dice.chance().then_some(&to_local));
        told.say("yes");
        told.say(filled.vertices.iter().map(|vertex| words(*vertex)).collect::<Vec<_>>().join(" "));
        let counts = [filled.normals.len(), filled.tangents.len(), filled.colors32.len()].map(|len| len.to_string());
        let counts = counts.join(" ");
        let lengths = listed(filled.triangles.iter().map(Vec::len));
        told.say(format_args!("{counts} {} {} {lengths}", filled.uv.len(), filled.uv2.len()));
        let low = spot(dice);
        let position = spot(dice);
        let own = Place { position, rotation: turn(dice), scale: ONE };
        let cube = MeshData::create_box_mesh_data(own, low, low + corner(dice));
        tell_the_mesh(&cube, told);
        let axis = dice.of(&[SplitAxis::X, SplitAxis::Y, SplitAxis::Z, SplitAxis::Longest]);
        told.say(format_args!("{} {}", increasing_size(axis, &made, &cube), decreasing_size(axis, &made, &cube)));
    });
}

pub fn flat(dice: &mut Dice, height: f32) -> MeshData {
    let vertex = |dice: &mut Dice, hash: i32| {
        let vertex = if dice.one_in(3) {
            corner(dice)
        } else {
            let x = dice.roll(9) as f32 / 4.0;
            vec3(x, height, dice.roll(9) as f32 / 4.0)
        };
        VertexData { vertex, ..VertexData::new(hash) }
    };
    let vertex_data = (0..6).map(|hash| vertex(dice, hash)).collect();
    let place = Place { position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: ONE };
    let indices = vec![triangles(dice, 3, 6)];
    let parts = Parts { materials: None, indices, vertex_data, split_close_sub_mesh: Some(0), place };
    let mut made = MeshData::new(parts, None, false);
    for face_index in 0..3 {
        made.connectivity.notify_new_cap_face(dice.roll(2) as i32, Face { sub_mesh: 0, face_index });
    }
    for face_index in (0..3).filter(|_| dice.chance()) {
        made.connectivity.face_to_is_clipped.set(Face { sub_mesh: 0, face_index }, true);
    }
    made
}

#[test]
fn two_chunks_know_how_much_they_touch() {
    compare("UltimateFracturing.MeshData.GetSharedFacesArea", |dice, told| {
        dice.roll(1_000_000);
        let is_split_by_planes = dice.of(&[true, false]);
        let (one, other) = (flat(dice, 0.5), flat(dice, 0.5));
        let area = one.get_shared_faces_area(&other, is_split_by_planes);
        told.say(format_args!("{} {}", yes(area.is_some()), word(area.unwrap_or_default())));
    });
}

#[test]
fn a_mesh_falls_into_what_hangs_together() {
    compare("UltimateFracturing.MeshData.PostProcessConnectivity", |dice, told| {
        dice.roll(1_000_000);
        let (mut faces, mut known) = (MeshFaceConnectivity::default(), MeshDataConnectivity::default());
        let vertices: Vec<_> = (0..9).map(|hash| VertexData { vertex: spot(dice), ..VertexData::new(hash) }).collect();
        let indices: Vec<Vec<i32>> = dice.some(1, 2, |dice, _| {
            let count = dice.roll(5);
            triangles(dice, count, 9)
        });
        for (sub_mesh, own) in indices.iter().enumerate() {
            for index in 0..own.len() {
                let next = if index % 3 == 2 { index - 2 } else { index + 1 };
                let hashes = [own[index], own[next]];
                let ends = hashes.map(|hash| hash as usize);
                faces.add_edge(sub_mesh, ends.map(|end| vertices[end].vertex), hashes, ends);
                if index % 3 == 0 && dice.chance() {
                    known.notify_new_cap_face(dice.roll(3) as i32, Face { sub_mesh, face_index: index / 3 });
                }
            }
        }
        let position = spot(dice);
        let place = Place { position, rotation: turn(dice), scale: ONE };
        let source = MeshData::create_box_mesh_data(place, Vec3::ZERO, ONE);
        let mut sources = Sources { faces: &mut faces, mesh: &known, indices: &indices, vertex_data: &vertices };
        let (split, hash) = (dice.roll(2) as usize, dice.roll(9) as i32);
        let parts = source.post_process_connectivity(&mut sources, Some(split), hash, dice.chance());
        for one in &parts {
            tell_the_mesh(one, told);
        }
        told.say(parts.len());
    });
}
