use std::sync::atomic::AtomicI32;

use sf_unused_scripts::ultimate_fracturing::mesh_data_connectivity::{Face, MeshDataConnectivity};
use sf_unused_scripts::ultimate_fracturing::mesh_face_connectivity::{EdgeData, MeshFaceConnectivity};

use super::{listed, spot};
use crate::answers::{Answers, compare, yes};
use crate::bosses::words;
use crate::dice::Dice;

fn tell_the_edge(edge: &EdgeData, told: &mut Answers) {
    let sides = edge.sides.iter().map(|side| {
        let place = format!("{}:{}:{}:{}", side.face, side.sub_mesh, side.sub_mesh_face, side.edge_pos);
        format!("{place}:{}:{}", side.vertex_data_v1, side.vertex_data_v2)
    });
    let flags = [edge.has_more_than_one_side(), edge.compare(1, 2)].map(yes).join(" ");
    let (v1, v2) = (words(edge.v1), words(edge.v2));
    told.say(format_args!("edge {} {v1} {v2} {flags} {}", edge.edge_index, listed(sides)));
}

pub fn tell_the_triangles(own: &MeshFaceConnectivity, told: &mut Answers) {
    for triangle in &own.triangles {
        let edges = listed(triangle.edges.iter().flatten());
        told.say(format_args!("{} {} {} {edges}", triangle.sub_mesh, triangle.triangle, yes(triangle.visited)));
        for (meshes, triangles) in triangle.neighbor_sub_meshes.iter().zip(&triangle.neighbor_triangles) {
            told.say(format_args!("beside {} {}", listed(meshes), listed(triangles)));
        }
    }
    own.edges().iter().for_each(|edge| tell_the_edge(edge, told));
}

#[test]
fn triangles_know_who_is_beside_them() {
    compare("UltimateFracturing.MeshFaceConnectivity", |dice, told| {
        dice.roll(1_000_000);
        let mut own = MeshFaceConnectivity::default();
        for _ in 0..2 {
            for _ in 0..dice.roll(8) {
                let sub_mesh = dice.roll(2) as usize;
                let corners: [i32; 3] = std::array::from_fn(|_| dice.roll(5) as i32);
                for corner in 0..3 {
                    let ends = [spot(dice), spot(dice)];
                    let vertex_data = std::array::from_fn(|_| dice.roll(9) as usize);
                    own.add_edge(sub_mesh, ends, [corners[corner], corners[(corner + 1) % 3]], vertex_data);
                }
            }
            own.triangles.iter_mut().for_each(|triangle| triangle.visited = dice.chance());
            tell_the_triangles(&own, told);
            own.reset_visited();
            told.say(own.triangles.iter().filter(|triangle| triangle.visited).count());
            if dice.chance() {
                own.clear();
            }
        }
    });
}

fn face(dice: &mut Dice) -> Face {
    let sub_mesh = dice.roll(2) as usize;
    Face { sub_mesh, face_index: dice.roll(4) as usize }
}

fn name(face: &Face) -> String {
    format!("{}:{}", face.sub_mesh, face.face_index)
}

pub fn tell_the_faces(own: &MeshDataConnectivity, told: &mut Answers) {
    for (hash, faces) in own.hash_to_faces.iter() {
        told.say(format_args!("{hash} {}", listed(faces.iter().map(name))));
    }
    for (face, hashes) in own.face_to_hashes.iter() {
        told.say(format_args!("{} {}", name(face), listed(hashes)));
    }
    for (face, is_clipped) in own.face_to_is_clipped.iter() {
        told.say(format_args!("{} {}", name(face), yes(*is_clipped)));
    }
}

#[test]
fn faces_that_touch_share_a_number() {
    compare("UltimateFracturing.MeshDataConnectivity", |dice, told| {
        dice.roll(1_000_000);
        let next = AtomicI32::new(dice.roll(5) as i32);
        let mut source = MeshDataConnectivity::default();
        for _ in 0..6 {
            let known = dice.roll(4) as i32;
            let hash = if dice.chance() { MeshDataConnectivity::get_new_hash(&next) } else { known };
            source.notify_new_cap_face(hash, face(dice));
        }
        let mut between = source.get_deep_copy();
        for _ in 0..6 {
            let (from, to) = (face(dice), face(dice));
            between.notify_new_clipped_face(&source, from, to);
        }
        let mut last = MeshDataConnectivity::default();
        for _ in 0..6 {
            let (from, to) = (face(dice), face(dice));
            last.notify_remapped_face(&between, from, to);
        }
        for one in [&source, &between, &last] {
            tell_the_faces(one, told);
        }
        let (one, other) = (face(dice), face(dice));
        told.say(format_args!("{} {} {}", yes(one == other), one.get_hash_code(), next.into_inner()));
    });
}
